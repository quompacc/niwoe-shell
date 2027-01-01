//! Puts right what other programs made of a number or a company.

/// A German mobile number with its zero: 0151 to 0179.
pub fn mobile(number: &str) -> bool {
    let digits = plain(number);
    let begins = ["015", "016", "017"].iter().any(|b| digits.starts_with(b));
    begins && (11..=12).contains(&digits.len())
}

/// Digits only, and a German country code as the zero it stands for.
fn plain(number: &str) -> String {
    let digits: String = number.chars().filter(char::is_ascii_digit).collect();
    let abroad = number.trim_start().starts_with('+');
    match digits.strip_prefix("49") {
        Some(rest) if abroad => format!("0{}", rest.trim_start_matches('0')),
        _ => digits,
    }
}

/// Some programs cut every number the American way, "017-012-34567". Nobody
/// writes that by hand, so it goes; any other way of writing stays.
pub fn number(said: &str) -> String {
    let said = said.trim();
    let bare = said.strip_prefix('+').unwrap_or(said);
    let uncut = !bare.is_empty() && bare.bytes().all(|b| b.is_ascii_digit());
    if !uncut && !american(said) {
        return said.to_owned();
    }
    let digits = plain(said);
    if mobile(said) {
        let (net, rest) = digits.split_at(4);
        return match said.starts_with('+') {
            true => format!("+49 {} {rest}", &net[1..]),
            false => format!("{net} {rest}"),
        };
    }
    match uncut {
        true => said.to_owned(),
        false => digits,
    }
}

/// Three digits, three digits, the rest; the first is a zero, which no
/// American number has. Four German towns do have three digits.
fn american(said: &str) -> bool {
    let simple = said.replace(['(', ')'], "").replace(' ', "-");
    let parts: Vec<&str> = simple.split('-').filter(|p| !p.is_empty()).collect();
    let [town, middle, rest] = parts[..] else {
        return false;
    };
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    let real = ["030", "040", "069", "089"].contains(&town);
    let cut = town.len() == 3 && middle.len() == 3 && rest.len() > 1;
    cut && town.starts_with('0') && !real && [town, middle, rest].into_iter().all(digits)
}

/// Each part once: "Bau ,Bau" is "Bau".
pub fn once(said: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in said.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        if !parts.iter().any(|p| p.eq_ignore_ascii_case(part)) {
            parts.push(part);
        }
    }
    parts.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_cut_the_american_way_is_put_right() {
        for (said, good) in [
            ("017-000-00000", "0170 0000000"),
            ("(017) 000-00000", "0170 0000000"),
            ("099-000-00", "09900000"),
            ("01700000000", "0170 0000000"),
            ("+491700000000", "+49 170 0000000"),
        ] {
            assert_eq!(number(said), good);
        }
    }

    #[test]
    fn what_somebody_wrote_stays() {
        for said in [
            "+49 170 0000000",
            "0170/0000000",
            "030-000-0000",
            "09900-00000",
            "0990 000-00",
            "555-000-0000",
            "+1 555-000-0000",
            "+15550000000",
            "0100000000",
            "112",
            "",
        ] {
            assert_eq!(number(said), said);
        }
    }

    #[test]
    fn a_company_is_named_once() {
        assert_eq!(once("Bauhof ,Bauhof"), "Bauhof");
        assert_eq!(once("Tuch, Leine & Co"), "Tuch, Leine & Co");
        assert_eq!(once(""), "");
    }
}
