//! A mail address, as far as finding its servers needs it.

/// `name@domain`, the domain in lower case.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Address {
    pub name: String,
    pub domain: String,
}

impl Address {
    pub fn parse(text: &str) -> Option<Address> {
        let (name, domain) = text.trim().rsplit_once('@')?;
        let plain = |c: char| !c.is_whitespace() && !c.is_control() && !"<>\",;:()[]\\".contains(c);
        let named =
            !name.is_empty() && name.len() <= 64 && name.chars().all(|c| plain(c) && c != '@');
        let domain = domain.to_lowercase();
        (named && host(&domain)).then(|| Address {
            name: name.to_owned(),
            domain,
        })
    }

    pub fn whole(&self) -> String {
        format!("{}@{}", self.name, self.domain)
    }
}

/// Whether `name` can be the name of a server: labels of letters, digits
/// and hyphens with a dot between them, no bare number at the end.
pub fn host(name: &str) -> bool {
    let labels: Vec<&str> = name.split('.').collect();
    let label = |l: &&str| {
        (1..=63).contains(&l.len())
            && !l.starts_with('-')
            && !l.ends_with('-')
            && l.chars().all(|c| c.is_alphanumeric() || c == '-')
    };
    let end = labels.last().copied().unwrap_or_default();
    name.len() <= 253
        && labels.len() > 1
        && labels.iter().all(label)
        && !end.chars().all(|c| c.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_taken_as_people_write_it() {
        let a = Address::parse("  Erika.Muster+shop@GMX.de ").unwrap();
        assert_eq!(a.whole(), "Erika.Muster+shop@gmx.de");
        assert!(Address::parse("erika@müller.example").is_some());
    }

    #[test]
    fn what_is_no_address_is_refused() {
        for bad in [
            "",
            "erika",
            "@gmx.de",
            "erika@",
            "erika@localhost",
            "erika@-a.de",
            "erika@a..de",
            "erika@10.0.0.1",
            "a b@gmx.de",
            "a@b@gmx.de",
            "a@gmx.de\r\nRCPT TO:<x@y.z>",
            "a@gmx.de/x",
        ] {
            assert_eq!(Address::parse(bad), None, "{bad:?}");
        }
    }
}
