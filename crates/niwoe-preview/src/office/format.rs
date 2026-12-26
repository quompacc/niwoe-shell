//! Numbers as a table shows them: Excel keeps bare values and a pattern
//! for each ("#,##0.00 €", "dd.mm.yyyy"). What is asked for in the
//! patterns of everyday tables is done, the rest shows the bare value.

use niwoe_i18n::{current, t, Language};

const DAY: f64 = 86_400.0;
/// Decimals shown, at most.
const DIGITS: usize = 15;

/// The number of a point: "3", "c", "iii".
pub fn counted(n: u32, kind: &str) -> String {
    let letters = |first: u8| {
        // After z come aa, bb and so on.
        let i = n.saturating_sub(1);
        let times = (i / 26 + 1).min(20) as usize;
        char::from(first + (i % 26) as u8).to_string().repeat(times)
    };
    match kind {
        "lowerLetter" | "a" => letters(b'a'),
        "upperLetter" | "A" => letters(b'A'),
        "lowerRoman" | "i" => roman(n).to_lowercase(),
        "upperRoman" | "I" => roman(n),
        "decimalZero" => format!("{n:02}"),
        "none" | "" => String::new(),
        _ => n.to_string(),
    }
}

fn roman(mut n: u32) -> String {
    if n == 0 || n > 4999 {
        return n.to_string();
    }
    let mut out = String::new();
    for (value, sign) in [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ] {
        while n >= value {
            out.push_str(sign);
            n -= value;
        }
    }
    out
}

/// The patterns a file only names by number.
pub fn built_in(id: u32) -> &'static str {
    match id {
        1 => "0",
        2 => "0.00",
        3 => "#,##0",
        4 => "#,##0.00",
        5 | 6 => "#,##0 €",
        7 | 8 => "#,##0.00 €",
        9 => "0%",
        10 => "0.00%",
        11 | 48 => "0.00E+00",
        14 => "date",
        15 => "d. mmm yy",
        16 => "d. mmm",
        17 => "mmm yy",
        18 => "h:mm AM/PM",
        19 => "h:mm:ss AM/PM",
        20 => "h:mm",
        21 => "h:mm:ss",
        22 => "date h:mm",
        37 | 38 => "#,##0",
        39 | 40 => "#,##0.00",
        41 | 42 => "#,##0",
        43 => "#,##0.00",
        44 => "#,##0.00 €",
        45 | 47 => "mm:ss",
        46 => "[h]:mm:ss",
        49 => "@",
        _ => "General",
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Piece {
    Said(String),
    /// Digits of a number, with its point and commas.
    Digits(String),
    Percent,
    /// A run of one letter of a date.
    Time(char, usize),
    /// Hours, minutes or seconds that go on after a day.
    Whole(char),
    Noon,
    Day,
}

/// The parts of a pattern, for values above, below and at nought.
fn sections(code: &str) -> Vec<Vec<Piece>> {
    let mut out = vec![Vec::new()];
    let mut rest = code;
    if let Some(more) = rest.strip_prefix("date") {
        out[0].push(Piece::Day);
        rest = more;
    }
    let mut chars = rest.chars().peekable();
    let say = |out: &mut Vec<Vec<Piece>>, text: &str| {
        if let Some(own) = out.last_mut() {
            match own.last_mut() {
                Some(Piece::Said(said)) => said.push_str(text),
                _ => own.push(Piece::Said(text.to_owned())),
            }
        }
    };
    while let Some(c) = chars.next() {
        let mut put = |piece| out.last_mut().map(|own: &mut Vec<Piece>| own.push(piece));
        match c {
            ';' => out.push(Vec::new()),
            '"' => {
                let said: String = chars.by_ref().take_while(|c| *c != '"').collect();
                say(&mut out, &said);
            }
            '\\' => {
                if let Some(c) = chars.next() {
                    say(&mut out, c.encode_utf8(&mut [0; 4]));
                }
            }
            // Room as wide as the next letter, and one that fills the cell.
            '_' => drop(chars.next()),
            '*' => drop(chars.next()),
            '[' => {
                let inner: String = chars.by_ref().take_while(|c| *c != ']').collect();
                let low = inner.to_ascii_lowercase();
                match low.chars().next() {
                    Some('$') => {
                        let sign = inner[1..].split('-').next().unwrap_or("");
                        say(&mut out, sign);
                    }
                    Some(c @ ('h' | 'm' | 's')) if low.chars().all(|x| x == c) => {
                        put(Piece::Whole(c));
                    }
                    _ => {}
                }
            }
            '%' => drop(put(Piece::Percent)),
            '0' | '#' | '?' => {
                let mut digits = String::from(c);
                while let Some(c) = chars.next_if(|c| "0#?.,".contains(*c)) {
                    digits.push(c);
                }
                if let Some(e) = chars.next_if(|c| matches!(c, 'E' | 'e')) {
                    digits.push(e);
                    while let Some(c) = chars.next_if(|c| "+-0#?".contains(*c)) {
                        digits.push(c);
                    }
                }
                put(Piece::Digits(digits));
            }
            'A' | 'a' if is_noon(&chars) => {
                let long = chars.peek() == Some(&'M') || chars.peek() == Some(&'m');
                for _ in 0..if long { 4 } else { 2 } {
                    chars.next();
                }
                put(Piece::Noon);
            }
            'y' | 'Y' | 'm' | 'M' | 'd' | 'D' | 'h' | 'H' | 's' | 'S' | 'j' | 'J' | 't' | 'T' => {
                let own = c.to_ascii_lowercase();
                let mut n = 1;
                while chars.next_if(|c| c.to_ascii_lowercase() == own).is_some() {
                    n += 1;
                }
                let own = match own {
                    'j' => 'y',
                    't' => 'd',
                    c => c,
                };
                put(Piece::Time(own, n));
            }
            c => say(&mut out, c.encode_utf8(&mut [0; 4])),
        }
    }
    out
}

/// After an A: "M/PM" or "/P".
fn is_noon(rest: &std::iter::Peekable<std::str::Chars>) -> bool {
    let next: String = rest.clone().take(4).collect();
    let next = next.to_ascii_lowercase();
    next == "m/pm" || next.starts_with("/p")
}

/// `value` in the pattern `code`. `late`: days are counted from 1904 on.
pub fn shown(value: f64, code: &str, late: bool) -> String {
    let code = code.trim();
    if code.is_empty() || code == "@" || code.to_ascii_lowercase().contains("general") {
        return general(value);
    }
    let sections = sections(code);
    let (which, own) = match sections.len() {
        2.. if value < 0.0 && !sections[1].is_empty() => (1, value.abs()),
        3.. if value == 0.0 => (2, value),
        _ => (0, value),
    };
    let pieces = &sections[which];
    let dated = |p: &Piece| {
        matches!(
            p,
            Piece::Time(..) | Piece::Whole(_) | Piece::Day | Piece::Noon
        )
    };
    if pieces.iter().any(dated) {
        return time(value, pieces, late).unwrap_or_else(|| general(value));
    }
    number(own, pieces)
}

/// A value without a pattern: as many digits as it needs, ten at most.
pub fn general(value: f64) -> String {
    if !value.is_finite() {
        return value.to_string();
    }
    let size = value.abs();
    if size != 0.0 && !(1e-9..1e15).contains(&size) {
        return point(&format!("{value:.5e}"));
    }
    let before = if size >= 1.0 {
        size.log10().floor() as usize + 1
    } else {
        1
    };
    let text = format!("{value:.*}", 10usize.saturating_sub(before));
    let text = match text.contains('.') {
        true => text.trim_end_matches('0').trim_end_matches('.'),
        false => &text,
    };
    match text {
        "-0" => "0".into(),
        text => point(text),
    }
}

/// The point as the language writes it.
fn point(text: &str) -> String {
    match current() {
        Language::German => text.replace('.', ","),
        Language::English => text.to_owned(),
    }
}

fn number(value: f64, pieces: &[Piece]) -> String {
    let percents = pieces.iter().filter(|p| **p == Piece::Percent).count();
    let value = value * 100f64.powi(percents.min(3) as i32);
    let mut out = String::new();
    let mut done = false;
    for piece in pieces {
        match piece {
            Piece::Said(said) => out.push_str(said),
            Piece::Percent => out.push('%'),
            // Digits in several parts are a fraction or a phone number.
            Piece::Digits(_) if done => {}
            Piece::Digits(digits) => {
                done = true;
                let split = pieces.iter().filter(|p| matches!(p, Piece::Digits(_)));
                if split.count() > 1 {
                    return general(value);
                }
                out.push_str(&digits_of(value, digits));
            }
            _ => {}
        }
    }
    if value < 0.0 && !out.starts_with('-') && done {
        out.insert(0, '-');
    }
    out.trim().to_owned()
}

/// Without its sign.
fn digits_of(value: f64, pattern: &str) -> String {
    let mut value = value.abs();
    if let Some((digits, _)) = pattern.split_once(['E', 'e']) {
        let places = digits.split_once('.').map_or(0, |d| d.1.len()).min(DIGITS);
        return point(&format!("{value:.places$e}")).replace('e', "E");
    }
    let (whole, part) = pattern.split_once('.').unwrap_or((pattern, ""));
    // Commas at the end: in thousands, in millions.
    let ends = pattern.len() - pattern.trim_end_matches(',').len();
    value /= 1000f64.powi(ends.min(6) as i32);
    let grouped = whole.trim_end_matches(',').contains(',');
    let least = whole.matches('0').count();
    let places = part.matches(['0', '#', '?']).count().min(DIGITS);
    let sure = part.rfind(['0', '?']).map_or(0, |i| {
        part[..=i].matches(['0', '#', '?']).count().min(DIGITS)
    });
    let text = format!("{value:.places$}");
    let (digits, mut rest) = text.split_once('.').unwrap_or((&text, ""));
    while rest.len() > sure && rest.ends_with('0') {
        rest = &rest[..rest.len() - 1];
    }
    let digits = match digits {
        "0" if least == 0 && !rest.is_empty() => "",
        digits => digits,
    };
    let digits = format!("{digits:0>least$}");
    let (group, sign) = match current() {
        Language::German => ('.', ','),
        Language::English => (',', '.'),
    };
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if grouped && i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(group);
        }
        out.push(c);
    }
    if !rest.is_empty() {
        out.push(sign);
        out.push_str(rest);
    }
    out
}

/// Year, month and day of a day counted from 1970 on.
fn civil(days: i64) -> (i32, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year as i32, month, day)
}

fn months() -> [&'static str; 12] {
    [
        t!("January"),
        t!("February"),
        t!("March"),
        t!("April"),
        t!("May"),
        t!("June"),
        t!("July"),
        t!("August"),
        t!("September"),
        t!("October"),
        t!("November"),
        t!("December"),
    ]
}

/// From Monday on.
fn weekdays() -> [&'static str; 7] {
    [
        t!("Monday"),
        t!("Tuesday"),
        t!("Wednesday"),
        t!("Thursday"),
        t!("Friday"),
        t!("Saturday"),
        t!("Sunday"),
    ]
}

fn short(name: &str, letters: usize) -> String {
    name.chars().take(letters).collect()
}

fn time(value: f64, pieces: &[Piece], late: bool) -> Option<String> {
    if !(0.0..3_000_000.0).contains(&value) {
        return None;
    }
    let seconds = (value * DAY).round();
    let (day, of_day) = ((seconds / DAY).floor(), seconds % DAY);
    // Excel believes in a 29 February 1900.
    let day = match late {
        true => day as i64 - 24_107,
        false if day < 60.0 => day as i64 - 25_568,
        false => day as i64 - 25_569,
    };
    let (year, month, date) = civil(day);
    let (hour, minute) = ((of_day / 3600.0) as u32, (of_day / 60.0) as u32 % 60);
    let second = of_day as u32 % 60;
    let noon = pieces.contains(&Piece::Noon);
    let mut out = String::new();
    let two = |n: u32, letters: usize| match letters {
        1 => n.to_string(),
        _ => format!("{n:02}"),
    };
    for (i, piece) in pieces.iter().enumerate() {
        let clock = |p: &&Piece| matches!(p, Piece::Time(..) | Piece::Whole(_));
        let before = pieces[..i].iter().rfind(clock);
        let after = pieces[i + 1..].iter().find(clock);
        let text = match piece {
            Piece::Said(said) => said.clone(),
            Piece::Day => niwoe_i18n::date(year, month, date),
            Piece::Noon => if hour < 12 { "AM" } else { "PM" }.into(),
            Piece::Time('y', n) if *n > 2 => format!("{year:04}"),
            Piece::Time('y', _) => format!("{:02}", year.rem_euclid(100)),
            Piece::Time('m', n)
                if *n < 3
                    && (matches!(before, Some(Piece::Time('h', _) | Piece::Whole('h')))
                        || matches!(after, Some(Piece::Time('s', _) | Piece::Whole('s')))) =>
            {
                two(minute, *n)
            }
            Piece::Time('m', n @ 1..=2) => two(month, *n),
            Piece::Time('m', 3) => short(months()[month as usize - 1], 3),
            Piece::Time('m', 5) => short(months()[month as usize - 1], 1),
            Piece::Time('m', _) => months()[month as usize - 1].into(),
            Piece::Time('d', n @ 1..=2) => two(date, *n),
            Piece::Time('d', n) => {
                let name = weekdays()[(day + 3).rem_euclid(7) as usize];
                match n {
                    3 => short(name, if current() == Language::German { 2 } else { 3 }),
                    _ => name.into(),
                }
            }
            Piece::Time('h', n) if noon => two((hour + 11) % 12 + 1, *n),
            Piece::Time('h', n) => two(hour, *n),
            Piece::Time('s', n) => two(second, *n),
            Piece::Whole('h') => ((seconds / 3600.0) as u64).to_string(),
            Piece::Whole('m') => ((seconds / 60.0) as u64).to_string(),
            Piece::Whole(_) => (seconds as u64).to_string(),
            // Parts of a second.
            Piece::Digits(_) | Piece::Percent | Piece::Time(..) => String::new(),
        };
        out.push_str(&text);
    }
    Some(out.trim().to_owned())
}

/// A value a file of LibreOffice keeps without its text.
pub fn bare(value: &str) -> String {
    match value.parse::<f64>() {
        Ok(value) => general(value),
        Err(_) => value.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_look_as_their_pattern_wants() {
        let all = [
            (1234.5, "General", "1234,5"),
            (0.1 + 0.2, "", "0,3"),
            (-0.0, "General", "0"),
            (12345678901234.0, "General", "12345678901234"),
            (1234.5, "#,##0.00", "1.234,50"),
            (-1234.5, "#,##0.00\\ \"€\"", "-1.234,50 €"),
            (1234567.0, "#,##0", "1.234.567"),
            (12.0, "#,##0", "12"),
            (0.195, "0.0%", "19,5%"),
            (7.0, "000", "007"),
            (0.5, "#.##", ",5"),
            (0.5, "0.##", "0,5"),
            (3.0, "0.00#", "3,00"),
            (-5.0, "0.00;[Red](0.00)", "(5,00)"),
            (0.0, "0;-0;\"–\"", "–"),
            (1234567.0, "#,##0.0,,\" Mio\"", "1,2 Mio"),
            (12.5, "_-* #,##0.00\\ [$€-407]_-;\\-* #,##0.00", "12,50 €"),
            (12345.0, "0.00E+00", "1,23E4"),
            (0.75, "# ?/?", "0,75"),
        ];
        for (value, code, text) in all {
            assert_eq!(shown(value, code, false), text, "{value} {code}");
        }
        niwoe_i18n::with_language(Language::English, || {
            assert_eq!(shown(1234.5, "#,##0.00", false), "1,234.50");
        });
    }

    #[test]
    fn days_and_times_are_counted_as_excel_does() {
        let all = [
            (46382.0, "dd.mm.yyyy", "26.12.2026"),
            (46382.0, "date", "26.12.2026"),
            (46382.0, "dddd, d. mmmm yyyy", "Samstag, 26. Dezember 2026"),
            (46382.0, "[$-407]TT.MM.JJ", "26.12.26"),
            (1.0, "yyyy-mm-dd", "1900-01-01"),
            (61.0, "yyyy-mm-dd", "1900-03-01"),
            (0.75, "h:mm", "18:00"),
            (0.75, "h:mm AM/PM", "6:00 PM"),
            (1.5, "[h]:mm:ss", "36:00:00"),
            (46382.5104166667, "date h:mm", "26.12.2026 12:15"),
            (0.0104166667, "mm:ss", "15:00"),
        ];
        for (value, code, text) in all {
            assert_eq!(shown(value, code, false), text, "{value} {code}");
        }
        assert_eq!(shown(44920.0, "dd.mm.yyyy", true), "26.12.2026");
        assert_eq!(shown(-1.0, "dd.mm.yyyy", false), "-1");
    }

    #[test]
    fn points_are_numbered_with_letters_and_roman_numbers() {
        assert_eq!(counted(28, "lowerLetter"), "bb");
        assert_eq!(counted(3, "upperLetter"), "C");
        assert_eq!(counted(1994, "upperRoman"), "MCMXCIV");
        assert_eq!(counted(4, "lowerRoman"), "iv");
        assert_eq!(counted(4, "decimal"), "4");
        // Whatever a file asks for ends.
        for n in [0, u32::MAX] {
            for kind in ["lowerLetter", "upperRoman", "x"] {
                assert!(counted(n, kind).len() < 30);
            }
        }
        for code in ["[", "\"", "\\", "_", "*", "[$", "0E", ";;;;", "A", "%%%%%%"] {
            shown(-3.7, code, false);
            shown(3.7, code, false);
        }
    }
}
