//! Where the calendars and address books of an account are. The domain names the server
//! itself (SRV, RFC 6764); such an answer is not signed, so only a server
//! of the same owner counts, and the user sees it before the password goes
//! there.

use url::Url;

use super::Kind;
use crate::accounts::Account;
use crate::dns;

/// Providers that let programs into the calendar only by the browser.
const BROWSER: [&str; 1] = ["imap.gmail.com"];

/// Known by the server of the mail: with a domain of one's own there the
/// domain names none. Asked on 2026-12-31; all want name and password.
const KNOWN: [(&str, &str, &str); 6] = [
    (
        "imap.mail.me.com",
        "https://caldav.icloud.com/",
        "https://contacts.icloud.com/",
    ),
    (
        "imap.gmx.net",
        "https://caldav.gmx.net/",
        "https://carddav.gmx.net/CardDavProxy/carddav/",
    ),
    (
        "imap.web.de",
        "https://caldav.web.de/",
        "https://carddav.web.de/CardDavProxy/carddav/",
    ),
    (
        "imap.mailbox.org",
        "https://dav.mailbox.org/",
        "https://dav.mailbox.org/",
    ),
    (
        "posteo.de",
        "https://posteo.de:8443/",
        "https://posteo.de:8843/",
    ),
    (
        "mail.infomaniak.com",
        "https://sync.infomaniak.com/",
        "https://sync.infomaniak.com/",
    ),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    At(Url),
    /// Only with the login in the browser, which there is not yet.
    Browser,
    Nowhere,
}

/// Waits for the name server: for a thread.
pub fn find(account: &Account, kind: Kind) -> Place {
    known(&account.imap.host, kind).unwrap_or_else(|| {
        let domain = account.address.rsplit('@').next().unwrap_or_default();
        let owner = owner(&account.imap.host);
        let ask = [Some(domain), owner.as_deref()];
        let named = ask.into_iter().flatten().find_map(|domain| {
            let (host, port) = dns::calendar_server(domain, kind)?;
            let mine = [Some(domain), owner.as_deref()];
            named(&host, port, mine.into_iter().flatten())
        });
        named.map_or(Place::Nowhere, Place::At)
    })
}

fn known(imap: &str, kind: Kind) -> Option<Place> {
    if BROWSER.contains(&imap) {
        return Some(Place::Browser);
    }
    let (_, dates, people) = KNOWN.iter().find(|k| k.0 == imap)?;
    let at = match kind {
        Kind::Dates => dates,
        Kind::People => people,
    };
    Url::parse(at).ok().map(Place::At)
}

/// The server, if it belongs to one of `owners`.
fn named<'a>(host: &str, port: u16, owners: impl Iterator<Item = &'a str>) -> Option<Url> {
    let whose = owner(host)?;
    let mut owners = owners.filter_map(owner);
    owners.any(|o| o == whose).then_some(())?;
    Url::parse(&format!("https://{host}:{port}/")).ok()
}

/// The part of a name somebody registered: "example.org".
fn owner(host: &str) -> Option<String> {
    psl::domain_str(host).map(str::to_lowercase)
}

/// Whether the password may go to `to` when `from` leads there: encrypted,
/// and to the same owner.
pub(super) fn may_lead(from: &Url, to: &Url) -> bool {
    let (Some(a), Some(b)) = (from.host_str(), to.host_str()) else {
        return false;
    };
    let plain = to.username().is_empty() && to.password().is_none();
    let same = a == b || owner(a).is_some_and(|a| Some(a) == owner(b));
    to.scheme() == "https" && plain && same
}

/// Whether a contact may name `to` as its picture and the password goes
/// along. Who writes into a shared address book chooses the address, so the
/// same owner is not enough: some give their customers names of their own.
pub(super) fn is_home(from: &Url, to: &Url) -> bool {
    let port = |url: &Url| url.port_or_known_default();
    let same = from.host_str() == to.host_str() && port(from) == port(to);
    let apple = |url: &Url| url.host_str().and_then(owner).as_deref() == Some("icloud.com");
    may_lead(from, to) && (same || apple(from) && apple(to) && port(to) == Some(443))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_does_not_lead_the_password_to_a_neighbour() {
        let url = |s: &str| Url::parse(s).unwrap();
        let from = url("https://dav.example.org/book/");
        assert!(is_home(&from, &url("https://dav.example.org/p.jpg")));
        assert!(!is_home(&from, &url("https://guest.example.org/p.jpg")));
        assert!(!is_home(&from, &url("https://dav.example.org:8443/p.jpg")));
        let from = url("https://p12-contacts.icloud.com/");
        assert!(is_home(&from, &url("https://gateway.icloud.com/p")));
    }

    #[test]
    fn a_server_of_somebody_else_is_none() {
        let of = |host| named(host, 443, ["verein.example.org", "gmx.net"].into_iter());
        assert_eq!(
            of("dav.example.org").unwrap().as_str(),
            "https://dav.example.org/"
        );
        assert!(of("caldav.gmx.net").is_some());
        assert!(of("example.org.evil.example").is_none());
        assert!(of("evil.com").is_none());
        // Two who have only the ending in common.
        assert!(named("a.co.uk", 443, ["b.co.uk"].into_iter()).is_none());
    }

    #[test]
    fn a_password_stays_with_its_owner_and_encrypted() {
        let url = |s: &str| Url::parse(s).unwrap();
        let from = url("https://caldav.icloud.com/");
        assert!(may_lead(
            &from,
            &url("https://p42-caldav.icloud.com:443/1/calendars/")
        ));
        for bad in [
            "http://caldav.icloud.com/",
            "https://icloud.com.evil.example/",
            "https://evil.com/",
            "https://x:y@caldav.icloud.com/",
        ] {
            assert!(!may_lead(&from, &url(bad)), "{bad}");
        }
    }

    #[test]
    fn known_ones_are_found_without_a_question() {
        for kind in [Kind::Dates, Kind::People] {
            assert_eq!(known("imap.gmail.com", kind), Some(Place::Browser));
            assert_eq!(known("imap.verein.example", kind), None);
            let at = |k: &(&str, &str, &str)| matches!(known(k.0, kind), Some(Place::At(_)));
            assert!(KNOWN.iter().all(at));
        }
    }
}
