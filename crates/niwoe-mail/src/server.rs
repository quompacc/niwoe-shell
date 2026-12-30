//! Where an account's mail is fetched and handed over.

use serde::{Deserialize, Serialize};

use crate::address::{host, Address};

/// There is no way without encryption, not even by hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Security {
    /// From the first byte on.
    Tls,
    /// The connection must be encrypted before anything is said.
    StartTls,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Server {
    pub host: String,
    pub port: u16,
    pub security: Security,
    /// The name to log in with.
    pub user: String,
}

/// How the provider lets a program in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Login {
    Password,
    /// Only by the provider's page in the browser (OAuth2).
    Browser,
}

/// Everything an account needs but its password.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Setup {
    /// What the provider calls itself.
    pub name: String,
    pub login: Login,
    pub imap: Server,
    pub smtp: Server,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Imap,
    Smtp,
}

/// What of a server written by hand is wrong.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wrong {
    Host,
    Port,
    User,
}

impl Kind {
    /// The usual port.
    pub fn port(self, security: Security) -> u16 {
        match (self, security) {
            (Kind::Imap, Security::Tls) => 993,
            (Kind::Imap, Security::StartTls) => 143,
            (Kind::Smtp, Security::Tls) => 465,
            (Kind::Smtp, Security::StartTls) => 587,
        }
    }
}

impl Server {
    /// A server as someone types or pastes it. An empty port is the usual
    /// one, an empty user the whole address.
    pub fn by_hand(
        kind: Kind,
        (name, port, user): (&str, &str, &str),
        security: Security,
        address: &Address,
    ) -> Result<Server, Wrong> {
        let name = name.trim().trim_end_matches('.').to_lowercase();
        let port = match port.trim() {
            "" => kind.port(security),
            port => port.parse().ok().filter(|p| *p > 0).ok_or(Wrong::Port)?,
        };
        let user = match user.trim() {
            "" => address.whole(),
            user => user.to_owned(),
        };
        if !host(&name) {
            return Err(Wrong::Host);
        }
        if user.chars().any(char::is_control) {
            return Err(Wrong::User);
        }
        Ok(Server {
            host: name,
            port,
            security,
            user,
        })
    }
}

/// Fill in what a list or a provider leaves open for the address.
pub(crate) fn filled(pattern: &str, address: &Address) -> Option<String> {
    let text = pattern
        .trim()
        .replace("%EMAILADDRESS%", &address.whole())
        .replace("%EMAILLOCALPART%", &address.name)
        .replace("%EMAILDOMAIN%", &address.domain);
    let known =
        !pattern.contains('%') || text.matches('%').count() == address.whole().matches('%').count();
    (known && !text.is_empty() && !text.chars().any(char::is_control)).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn erika() -> Address {
        Address::parse("erika@verein.example").unwrap()
    }

    #[test]
    fn only_the_host_must_be_given_by_hand() {
        let tls = Security::Tls;
        let s = Server::by_hand(Kind::Imap, (" Mail.Verein.example ", "", ""), tls, &erika());
        let s = s.unwrap();
        assert_eq!((s.host.as_str(), s.port), ("mail.verein.example", 993));
        assert_eq!(s.user, "erika@verein.example");
        let own = ("mail.verein.example", "2525", "u4711");
        let s = Server::by_hand(Kind::Smtp, own, Security::StartTls, &erika()).unwrap();
        assert_eq!((s.port, s.user.as_str()), (2525, "u4711"));
    }

    #[test]
    fn what_cannot_be_is_named() {
        let of = |host, port, user| {
            Server::by_hand(Kind::Imap, (host, port, user), Security::Tls, &erika()).unwrap_err()
        };
        assert_eq!(of("https://mail.example", "", ""), Wrong::Host);
        assert_eq!(of("", "", ""), Wrong::Host);
        for port in ["0", "70000", "x"] {
            assert_eq!(of("mail.verein.example", port, ""), Wrong::Port);
        }
        assert_eq!(of("mail.verein.example", "", "a\r\nb"), Wrong::User);
    }
}
