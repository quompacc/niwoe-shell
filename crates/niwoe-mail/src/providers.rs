//! The providers this program knows: an extract of Thunderbird's database
//! (MPL-2.0, `tools/mail/providers.py`) and a few of our own.

use crate::address::Address;
use crate::server::{filled, Login, Security, Server, Setup};

const LISTS: [&str; 2] = [include_str!("../own.tsv"), include_str!("../providers.tsv")];

/// The servers of `address`, if its provider is known.
pub fn known(address: &Address) -> Option<Setup> {
    of_domain(&address.domain, address)
}

/// The same by the server that takes the mail of the domain (its MX): an
/// address on a domain of one's own, kept by a known provider.
pub fn known_by_mx(mx: &str, address: &Address) -> Option<Setup> {
    let mx = mx.trim_end_matches('.').to_lowercase();
    // mx01.mail.icloud.com, mail.icloud.com, icloud.com
    let parts = mx.match_indices('.').map(|(at, _)| &mx[at + 1..]);
    std::iter::once(mx.as_str())
        .chain(parts)
        .filter(|domain| domain.contains('.'))
        .find_map(|domain| of_domain(domain, address))
}

fn of_domain(domain: &str, address: &Address) -> Option<Setup> {
    rows()
        .find(|row| row.domains().any(|d| d == domain))?
        .setup(address)
}

/// What many stumble over at a provider.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hurdle {
    /// It takes a password made for programs only.
    AppPassword,
    /// IMAP has to be switched on at its page first.
    SwitchOn,
    /// Mail has a password of its own.
    OwnPassword,
}

pub fn hurdle(setup: &Setup) -> Option<Hurdle> {
    let at = |ends: &[&str]| ends.iter().any(|e| setup.imap.host.ends_with(e));
    if at(&[
        "gmail.com",
        "mail.me.com",
        "yahoo.com",
        "aol.com",
        "fastmail.com",
    ]) {
        Some(Hurdle::AppPassword)
    } else if at(&["gmx.net", "gmx.com", "web.de"]) {
        Some(Hurdle::SwitchOn)
    } else if at(&["t-online.de"]) {
        Some(Hurdle::OwnPassword)
    } else {
        None
    }
}

struct Row<'a>([&'a str; 7]);

fn rows() -> impl Iterator<Item = Row<'static>> {
    let lines = LISTS.iter().flat_map(|list| list.lines());
    lines
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| {
            let columns: Vec<&str> = line.split('\t').collect();
            columns.try_into().ok().map(Row)
        })
}

impl<'a> Row<'a> {
    fn domains(&self) -> impl Iterator<Item = &'a str> {
        self.0[6].split(' ')
    }

    fn setup(&self, address: &Address) -> Option<Setup> {
        let [name, login, imap, imap_user, smtp, smtp_user, _] = self.0;
        Some(Setup {
            name: name.to_owned(),
            login: match login {
                "browser" => Login::Browser,
                _ => Login::Password,
            },
            imap: server(imap, imap_user, address)?,
            smtp: server(smtp, smtp_user, address)?,
        })
    }
}

fn server(place: &str, user: &str, address: &Address) -> Option<Server> {
    let mut parts = place.split(':');
    let host = filled(parts.next()?, address)?;
    Some(Server {
        host: crate::address::host(&host).then_some(host)?,
        port: parts.next()?.parse().ok()?,
        security: match parts.next()? {
            "tls" => Security::Tls,
            "starttls" => Security::StartTls,
            _ => return None,
        },
        user: filled(user, address)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup(address: &str) -> Option<Setup> {
        known(&Address::parse(address).unwrap())
    }

    #[test]
    fn every_row_of_the_lists_can_be_used() {
        let lines = LISTS.iter().flat_map(|l| l.lines());
        let lines = lines.filter(|l| !l.starts_with('#')).count();
        assert_eq!(rows().count(), lines);
        assert!(lines > 100);
        for row in rows() {
            for domain in row.domains() {
                let address = Address::parse(&format!("erika@{domain}"));
                let address = address.unwrap_or_else(|| panic!("{domain}"));
                assert!(row.setup(&address).is_some(), "{} {domain}", row.0[0]);
            }
        }
    }

    #[test]
    fn the_common_providers_are_known() {
        for (address, imap, smtp) in [
            ("a@gmx.de", "imap.gmx.net", "mail.gmx.net"),
            ("a@web.de", "imap.web.de", "smtp.web.de"),
            ("a@gmail.com", "imap.gmail.com", "smtp.gmail.com"),
            ("a@icloud.com", "imap.mail.me.com", "smtp.mail.me.com"),
            ("a@ik.me", "mail.infomaniak.com", "mail.infomaniak.com"),
            (
                "a@t-online.de",
                "secureimap.t-online.de",
                "securesmtp.t-online.de",
            ),
        ] {
            let s = setup(address).unwrap_or_else(|| panic!("{address}"));
            assert_eq!((s.imap.host.as_str(), s.smtp.host.as_str()), (imap, smtp));
            assert_eq!(s.login, Login::Password);
        }
        assert_eq!(setup("a@outlook.com").unwrap().login, Login::Browser);
        assert_eq!(setup("erika@web.de").unwrap().imap.user, "erika");
        assert_eq!(setup("a@verein.example"), None);
    }

    #[test]
    fn a_domain_of_ones_own_is_known_by_who_takes_its_mail() {
        let own = Address::parse("ich@verein.example").unwrap();
        let s = known_by_mx("mx01.mail.icloud.com.", &own).unwrap();
        assert_eq!(s.imap.host, "imap.mail.me.com");
        assert_eq!(s.smtp.user, "ich@verein.example");
        assert_eq!(known_by_mx("mx.verein.example", &own), None);
        // The end of a name is no provider.
        assert_eq!(known_by_mx("notgmx.de", &own), None);
    }
}
