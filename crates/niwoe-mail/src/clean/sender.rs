//! The sender line: real address always visible, tricks flagged.

use url::Host;

use super::link::{assess_host, label_suspicious, registrable};
use super::text::{clean_text, is_hidden};

/// Longest display name shown, in characters.
const MAX_NAME_CHARS: usize = 128;
/// Longest address shown, in characters.
const MAX_ADDRESS_CHARS: usize = 320;

/// Sender shown in the UI.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sender {
    pub name: String,
    pub address: String,
    pub warnings: Vec<SenderWarning>,
    /// `local@ascii-domain`, local part in lower case: for comparisons and
    /// trust decisions. `None` unless there is exactly one valid From
    /// address.
    pub canonical: Option<String>,
    /// The ASCII (punycode) domain of that address, lower case; `None`
    /// under the same condition.
    pub domain: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SenderWarning {
    /// Display name contains an e-mail address different from the real one.
    NameShowsOtherAddress,
    /// Reply-To goes to a different registrable domain than From.
    ReplyToElsewhere,
    /// More than one From address/header, or an unparsable From.
    Ambiguous,
    /// Domain is a likely homograph; address shown in punycode.
    LookalikeDomain,
}

/// `from` holds every (name, address) pair found in all From headers;
/// `reply_to` likewise.
pub fn sender(from: &[(Option<String>, String)], reply_to: &[(Option<String>, String)]) -> Sender {
    let mut warnings = Vec::new();
    let mut warn = |w: SenderWarning| {
        if !warnings.contains(&w) {
            warnings.push(w);
        }
    };
    if from.len() != 1 {
        warn(SenderWarning::Ambiguous);
    }
    let Some((name, raw_address)) = from.first() else {
        return Sender {
            name: String::new(),
            address: String::new(),
            warnings,
            canonical: None,
            domain: None,
        };
    };
    let address = Address::parse(raw_address);
    if !address.valid {
        warn(SenderWarning::Ambiguous);
    }
    if address.lookalike {
        warn(SenderWarning::LookalikeDomain);
    }
    let name = clean_text(name.as_deref().unwrap_or_default(), MAX_NAME_CHARS);
    if addresses_in(&name)
        .iter()
        .any(|shown| Some(shown) != address.canonical.as_ref())
    {
        warn(SenderWarning::NameShowsOtherAddress);
    }
    let from_domain = address.domain.as_deref().map(registrable);
    for (_, raw) in reply_to {
        let other = Address::parse(raw);
        let other_domain = other.domain.as_deref().map(registrable);
        if !other.valid || other_domain.is_none() || other_domain != from_domain {
            warn(SenderWarning::ReplyToElsewhere);
        }
    }
    let single = from.len() == 1 && address.valid;
    Sender {
        name,
        address: address.shown,
        warnings,
        canonical: address.canonical.filter(|_| single),
        domain: address.domain.filter(|_| single),
    }
}

struct Address {
    /// For display: cleaned, domain in display form.
    shown: String,
    /// `local@ascii-domain`, local part in lower case, for comparisons.
    canonical: Option<String>,
    /// ASCII domain.
    domain: Option<String>,
    /// Exactly one `@`, no hidden characters or whitespace, valid domain.
    valid: bool,
    lookalike: bool,
}

impl Address {
    fn parse(raw: &str) -> Self {
        let trimmed = raw.trim();
        let clean = clean_text(trimmed, MAX_ADDRESS_CHARS);
        let tampered = trimmed.chars().any(|c| is_hidden(c) || c.is_whitespace())
            || clean.chars().count() >= MAX_ADDRESS_CHARS;
        let split = clean.split_once('@').filter(|(local, domain)| {
            !local.is_empty() && !domain.is_empty() && !domain.contains('@')
        });
        let parsed = split.and_then(|(local, domain)| match Host::parse(domain).ok()? {
            Host::Domain(ascii) => Some((local, ascii)),
            _ => None,
        });
        match parsed {
            Some((local, ascii)) if !tampered => {
                let (display, domain_lookalike) = assess_host(&ascii);
                let local_lookalike = !local.is_ascii() && label_suspicious(local, true);
                Address {
                    shown: format!("{local}@{display}"),
                    canonical: Some(format!("{}@{ascii}", local.to_lowercase())),
                    domain: Some(ascii),
                    valid: true,
                    lookalike: domain_lookalike || local_lookalike,
                }
            }
            _ => Address {
                shown: clean,
                canonical: None,
                domain: None,
                valid: false,
                lookalike: false,
            },
        }
    }
}

/// Things in a display name that look like e-mail addresses, canonical.
fn addresses_in(name: &str) -> Vec<String> {
    name.split(|c: char| {
        c.is_whitespace()
            || matches!(
                c,
                '<' | '>' | '(' | ')' | '[' | ']' | '"' | '\'' | ',' | ';' | ':'
            )
    })
    .filter_map(|token| {
        let token = token.trim_matches('.');
        let (local, domain) = token.rsplit_once('@')?;
        if local.is_empty() || !domain.contains('.') {
            return None;
        }
        match Host::parse(domain).ok()? {
            Host::Domain(ascii) => Some(format!("{}@{ascii}", local.to_lowercase())),
            _ => None,
        }
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(name: &str, address: &str) -> Vec<(Option<String>, String)> {
        vec![(Some(name.to_owned()), address.to_owned())]
    }

    #[test]
    fn plain_sender() {
        let s = sender(&one("Anna Muster", "Anna@Example.COM"), &[]);
        assert_eq!(s.name, "Anna Muster");
        assert_eq!(s.address, "Anna@example.com");
        assert!(s.warnings.is_empty());
        // The same address in the name is fine.
        let s = sender(&one("anna@example.com", "Anna@example.com"), &[]);
        assert!(s.warnings.is_empty());
    }

    #[test]
    fn reply_to_same_registrable_domain() {
        let s = sender(
            &one("A", "a@news.example.com"),
            &one("B", "b@support.example.com"),
        );
        assert!(s.warnings.is_empty());
        let s = sender(&one("A", "a@example.com"), &one("B", "b@example.net"));
        assert_eq!(s.warnings, vec![SenderWarning::ReplyToElsewhere]);
    }

    #[test]
    fn canonical_form_only_for_one_valid_address() {
        let s = sender(&one("Anna", "Anna.M@Bücher.Example"), &[]);
        assert_eq!(s.canonical.as_deref(), Some("anna.m@xn--bcher-kva.example"));
        assert_eq!(s.domain.as_deref(), Some("xn--bcher-kva.example"));
        let mut two = one("A", "a@example.com");
        two.extend(one("B", "b@example.net"));
        let s = sender(&two, &[]);
        assert_eq!((s.canonical, s.domain), (None, None));
        let s = sender(&one("A", "not an address"), &[]);
        assert_eq!((s.canonical, s.domain), (None, None));
        let s = sender(&[], &[]);
        assert_eq!((s.canonical, s.domain), (None, None));
    }
}
