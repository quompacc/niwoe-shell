//! What a provider says itself about its servers: Thunderbird's
//! `config-v1.1.xml`, which many keep. It comes from outside, so whatever
//! is not plainly right is left out, and never is anything unencrypted.

use roxmltree::{Document, Node};

use crate::address::{host, Address};
use crate::server::{filled, Kind, Login, Security, Server, Setup};

/// More is no list of servers.
pub const LONGEST: usize = 256 * 1024;

/// Where to ask, in this order. Only encrypted, and without the address:
/// who keeps the page need not know who asks.
pub fn places(domain: &str) -> [String; 2] {
    [
        format!("https://autoconfig.{domain}/mail/config-v1.1.xml"),
        format!("https://{domain}/.well-known/autoconfig/mail/config-v1.1.xml"),
    ]
}

/// Read such a file for `address`.
pub fn read(text: &str, address: &Address) -> Option<Setup> {
    if text.len() > LONGEST {
        return None;
    }
    // Document types are refused by default: no entities that grow.
    let document = Document::parse(text).ok()?;
    let provider = document
        .descendants()
        .find(|n| n.has_tag_name("emailProvider"))?;
    let (imap, by_imap) = best(provider, "incomingServer", Kind::Imap, address)?;
    let (smtp, by_smtp) = best(provider, "outgoingServer", Kind::Smtp, address)?;
    let named = text_of(provider, "displayShortName").or(text_of(provider, "displayName"));
    let name = named.and_then(|name| filled(name, address));
    let name = name.filter(|name| name.chars().count() <= 60);
    Some(Setup {
        name: name.unwrap_or_else(|| address.domain.clone()),
        login: match (by_imap, by_smtp) {
            (Login::Password, Login::Password) => Login::Password,
            _ => Login::Browser,
        },
        imap,
        smtp,
    })
}

fn text_of<'a>(node: Node<'a, '_>, tag: &str) -> Option<&'a str> {
    let child = node.children().find(|n| n.has_tag_name(tag))?;
    child.text().map(str::trim).filter(|text| !text.is_empty())
}

/// The best server of a kind: encrypted from the first byte, then one that
/// takes a password.
fn best(provider: Node, tag: &str, kind: Kind, address: &Address) -> Option<(Server, Login)> {
    let wanted = match kind {
        Kind::Imap => "imap",
        Kind::Smtp => "smtp",
    };
    provider
        .children()
        .filter(|n| n.has_tag_name(tag) && n.attribute("type") == Some(wanted))
        .filter_map(|n| server(n, address))
        .min_by_key(|(server, login)| (server.security != Security::Tls, *login != Login::Password))
}

fn server(node: Node, address: &Address) -> Option<(Server, Login)> {
    let ways = node.children().filter(|n| n.has_tag_name("authentication"));
    let ways: Vec<&str> = ways.filter_map(|n| n.text()).map(str::trim).collect();
    let password = ["password-cleartext", "password-encrypted", "plain"];
    let login = if ways.iter().any(|way| password.contains(way)) {
        Login::Password
    } else if ways.contains(&"OAuth2") {
        Login::Browser
    } else {
        return None;
    };
    let name = filled(text_of(node, "hostname")?, address)?.to_lowercase();
    let server = Server {
        host: host(&name).then_some(name)?,
        port: text_of(node, "port")?.parse().ok().filter(|p| *p > 0)?,
        security: match text_of(node, "socketType")? {
            "SSL" => Security::Tls,
            "STARTTLS" => Security::StartTls,
            _ => return None,
        },
        user: filled(
            text_of(node, "username").unwrap_or("%EMAILADDRESS%"),
            address,
        )?,
    };
    Some((server, login))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(incoming: &str) -> String {
        format!(
            "<?xml version=\"1.0\"?><clientConfig version=\"1.1\"><emailProvider id=\"v\">\
             <domain>verein.example</domain><displayName>Verein</displayName>{incoming}\
             <outgoingServer type=\"smtp\"><hostname>smtp.%EMAILDOMAIN%</hostname><port>465</port>\
             <socketType>SSL</socketType><username>%EMAILLOCALPART%</username>\
             <authentication>password-cleartext</authentication></outgoingServer>\
             </emailProvider></clientConfig>"
        )
    }

    fn incoming(kind: &str, host: &str, socket: &str, way: &str) -> String {
        format!(
            "<incomingServer type=\"{kind}\"><hostname>{host}</hostname><port>993</port>\
             <socketType>{socket}</socketType><username>%EMAILADDRESS%</username>\
             <authentication>{way}</authentication></incomingServer>"
        )
    }

    fn setup(incoming: &str) -> Option<Setup> {
        read(
            &file(incoming),
            &Address::parse("erika@verein.example").unwrap(),
        )
    }

    const CLEAR: &str = "password-cleartext";

    #[test]
    fn the_best_server_is_taken_and_the_address_filled_in() {
        let all = [
            incoming("pop3", "pop.verein.example", "SSL", CLEAR),
            incoming("imap", "b.verein.example", "STARTTLS", CLEAR),
            incoming("imap", "a.verein.example", "SSL", CLEAR),
        ];
        let s = setup(&all.concat()).unwrap();
        assert_eq!((s.name.as_str(), s.login), ("Verein", Login::Password));
        assert_eq!(s.imap.host, "a.verein.example");
        assert_eq!(s.imap.user, "erika@verein.example");
        assert_eq!(
            (s.smtp.host.as_str(), s.smtp.user.as_str()),
            ("smtp.verein.example", "erika")
        );
    }

    #[test]
    fn nothing_unencrypted_or_crooked_is_taken() {
        for bad in [
            incoming("imap", "a.verein.example", "plain", CLEAR),
            incoming("pop3", "a.verein.example", "SSL", CLEAR),
            incoming("imap", "a.verein.example/x", "SSL", CLEAR),
            incoming("imap", "127.0.0.1", "SSL", CLEAR),
            incoming("imap", "%UNKNOWN%.verein.example", "SSL", CLEAR),
            incoming("imap", "a.verein.example", "SSL", "NTLM"),
        ] {
            assert_eq!(setup(&bad), None, "{bad}");
        }
        let browser = incoming("imap", "a.verein.example", "SSL", "OAuth2");
        assert_eq!(setup(&browser).unwrap().login, Login::Browser);
    }

    #[test]
    fn a_file_with_a_document_type_or_too_long_is_refused() {
        let good = file(&incoming("imap", "a.verein.example", "SSL", CLEAR));
        let erika = Address::parse("erika@verein.example").unwrap();
        assert!(read(&good, &erika).is_some());
        let typed = good.replacen("?>", "?><!DOCTYPE x [<!ENTITY a \"b\">]>", 1);
        assert_eq!(read(&typed, &erika), None);
        let long = format!("{good}{}", " ".repeat(LONGEST));
        assert_eq!(read(&long, &erika), None);
    }

    #[test]
    fn the_provider_is_asked_encrypted_and_not_told_who_asks() {
        for place in places("verein.example") {
            assert!(place.starts_with("https://") && !place.contains('@'));
        }
    }
}
