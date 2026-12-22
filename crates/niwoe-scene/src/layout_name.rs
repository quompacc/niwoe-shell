//! The keyboard layout's name in German. xkb names layouts in English
//! ("German (no dead keys)"); the lock screen and the login speak German.
//! Unknown names stay as xkb gives them.

/// Whole names and name parts, English to German.
const NAMES: [(&str, &str); 18] = [
    ("English (US)", "Englisch (USA)"),
    ("English (UK)", "Englisch (GB)"),
    ("German", "Deutsch"),
    ("English", "Englisch"),
    ("French", "Französisch"),
    ("Italian", "Italienisch"),
    ("Spanish", "Spanisch"),
    ("Dutch", "Niederländisch"),
    ("Polish", "Polnisch"),
    ("Russian", "Russisch"),
    ("Turkish", "Türkisch"),
    ("no dead keys", "ohne Akzenttasten"),
    ("dead acute", "Akut als Akzenttaste"),
    ("Switzerland", "Schweiz"),
    ("Austria", "Österreich"),
    ("Belgium", "Belgien"),
    ("US", "USA"),
    ("UK", "GB"),
];

fn lookup(name: &str) -> Option<&'static str> {
    NAMES.iter().find(|(en, _)| *en == name).map(|(_, de)| *de)
}

/// `xkb` ("German (no dead keys)") in the current language ("Deutsch
/// (ohne Akzenttasten)").
pub fn localized(xkb: &str) -> String {
    if niwoe_i18n::current() == niwoe_i18n::Language::English {
        return xkb.to_owned();
    }
    if let Some(whole) = lookup(xkb) {
        return whole.to_owned();
    }
    match xkb.split_once(" (") {
        Some((base, rest)) if rest.ends_with(')') => {
            let variant = &rest[..rest.len() - 1];
            format!(
                "{} ({})",
                lookup(base).unwrap_or(base),
                lookup(variant).unwrap_or(variant)
            )
        }
        _ => xkb.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::localized;

    #[test]
    fn names_turn_german_and_unknown_ones_stay() {
        assert_eq!(localized("German"), "Deutsch");
        assert_eq!(
            localized("German (no dead keys)"),
            "Deutsch (ohne Akzenttasten)"
        );
        assert_eq!(localized("German (Switzerland)"), "Deutsch (Schweiz)");
        assert_eq!(localized("English (US)"), "Englisch (USA)");
        assert_eq!(localized("German (Neo 2)"), "Deutsch (Neo 2)");
        assert_eq!(localized("Klingon"), "Klingon");
        assert_eq!(localized(""), "");
    }
}
