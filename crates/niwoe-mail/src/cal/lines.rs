//! The text of an appointment, line by line. What is changed is changed in
//! its own line: everything else another program wrote stays as it is, also
//! what nobody here knows.

use std::ops::Range;

/// The most bytes of a line (RFC 5545, 3.1).
const MOST: usize = 75;

/// The lines, put together where they were broken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lines(Vec<String>);

/// "DTSTART" of "DTSTART;TZID=Europe/Berlin:20270114T093000".
fn name(line: &str) -> &str {
    let end = line.find([':', ';']).unwrap_or(line.len());
    &line[..end]
}

/// What stands behind the colon; one within quotes is none.
pub fn value(line: &str) -> &str {
    let mut quoted = false;
    let end = line.char_indices().find(|(_, c)| {
        quoted ^= *c == '"';
        *c == ':' && !quoted
    });
    end.map_or("", |(i, _)| &line[i + 1..])
}

/// A text as it stands behind the colon.
pub fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' | ';' | ',' => out.extend(['\\', c]),
            '\n' => out.push_str("\\n"),
            c if c.is_control() && c != '\t' => {}
            c => out.push(c),
        }
    }
    out
}

pub fn unescaped(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some('n' | 'N') => out.push('\n'),
                Some(other) => out.push(other),
                None => {}
            },
            c => out.push(c),
        }
    }
    out
}

impl Lines {
    pub fn read(raw: &str) -> Lines {
        let mut all: Vec<String> = Vec::new();
        for line in raw.split('\n') {
            let line = line.strip_suffix('\r').unwrap_or(line);
            match (line.strip_prefix([' ', '\t']), all.last_mut()) {
                (Some(rest), Some(last)) => last.push_str(rest),
                _ if line.is_empty() => {}
                _ => all.push(line.to_owned()),
            }
        }
        Lines(all)
    }

    /// As it is sent: broken again, never within a letter.
    pub fn written(&self) -> String {
        let mut out = String::new();
        for line in &self.0 {
            let mut room = MOST;
            for c in line.chars() {
                if c.len_utf8() > room {
                    out.push_str("\r\n ");
                    room = MOST - 1;
                }
                out.push(c);
                room -= c.len_utf8();
            }
            out.push_str("\r\n");
        }
        out
    }

    /// Where the parts called `kind` are, from BEGIN to END.
    pub fn parts(&self, kind: &str) -> Vec<Range<usize>> {
        let is = |line: &str, edge: &str| {
            name(line).eq_ignore_ascii_case(edge) && value(line).trim().eq_ignore_ascii_case(kind)
        };
        let (mut all, mut begin) = (Vec::new(), None);
        for (i, line) in self.0.iter().enumerate() {
            if is(line, "BEGIN") {
                begin = begin.or(Some(i));
            } else if is(line, "END") {
                all.extend(begin.take().map(|from| from..i + 1));
            }
        }
        all
    }

    /// The lines of a part itself, not those of what is in it: a reminder
    /// has a description of its own.
    fn own(&self, part: &Range<usize>) -> Vec<usize> {
        let mut deep = 0;
        let mut own = Vec::new();
        for i in part.clone().skip(1) {
            let what = name(&self.0[i]);
            if what.eq_ignore_ascii_case("BEGIN") {
                deep += 1;
            } else if what.eq_ignore_ascii_case("END") {
                deep -= 1;
            } else if deep == 0 {
                own.push(i);
            }
        }
        own
    }

    /// The first line of a part with this name.
    pub fn get(&self, part: &Range<usize>, what: &str) -> Option<&str> {
        let own = self.own(part).into_iter().map(|i| self.0[i].as_str());
        let mut own = own.filter(|line| name(line).eq_ignore_ascii_case(what));
        own.next()
    }

    pub fn has(&self, part: &Range<usize>, what: &str) -> bool {
        self.get(part, what).is_some()
    }

    /// Takes every line with one of these names out of the `n`th part called
    /// `kind`, and puts `new` in the place of the first.
    pub fn set(&mut self, (kind, n): (&str, usize), names: &[&str], new: Vec<String>) {
        let Some(part) = self.parts(kind).get(n).cloned() else {
            return;
        };
        let named = |i: &usize| {
            let line = name(&self.0[*i]);
            names.iter().any(|n| line.eq_ignore_ascii_case(n))
        };
        let gone: Vec<usize> = self.own(&part).into_iter().filter(named).collect();
        let at = gone.first().copied().unwrap_or(part.start + 1);
        for i in gone.into_iter().rev() {
            self.0.remove(i);
        }
        self.0.splice(at..at, new);
    }

    /// Takes the `n`th part called `kind` away.
    pub fn drop_part(&mut self, kind: &str, n: usize) {
        if let Some(part) = self.parts(kind).get(n).cloned() {
            self.0.drain(part);
        }
    }

    /// Puts a whole part before the first one called `kind`.
    pub fn put_before(&mut self, kind: &str, new: Vec<String>) {
        if let Some(part) = self.parts(kind).first() {
            let at = part.start;
            self.0.splice(at..at, new);
        }
    }
}

impl From<Vec<String>> for Lines {
    fn from(all: Vec<String>) -> Lines {
        Lines(all)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RAW: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:a\r\n\
        SUMMARY;LANGUAGE=de:Zahn\r\n arzt\r\nX-ODD;P=\"a:b\":c\r\nBEGIN:VALARM\r\n\
        DESCRIPTION:Erinnerung\r\nEND:VALARM\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

    #[test]
    fn a_line_is_changed_and_the_others_stay() {
        let mut lines = Lines::read(RAW);
        let part = lines.parts("VEVENT")[0].clone();
        assert_eq!(value(lines.get(&part, "SUMMARY").unwrap()), "Zahnarzt");
        assert_eq!(value(lines.get(&part, "x-odd").unwrap()), "c");
        // That of the reminder is not the appointment's.
        assert!(!lines.has(&part, "DESCRIPTION"));
        lines.set(("VEVENT", 0), &["SUMMARY"], vec!["SUMMARY:Neu".into()]);
        lines.set(
            ("VEVENT", 0),
            &["DESCRIPTION"],
            vec!["DESCRIPTION:x".into()],
        );
        let now = lines.written();
        assert!(now.contains("\r\nSUMMARY:Neu\r\nX-ODD;P=\"a:b\":c\r\nBEGIN:VALARM\r\n"));
        assert!(now.contains("\r\nDESCRIPTION:x\r\n"));
        assert!(now.contains("DESCRIPTION:Erinnerung\r\nEND:VALARM"));
        lines.set(("VEVENT", 0), &["DESCRIPTION"], Vec::new());
        assert_eq!(lines.written().matches("DESCRIPTION").count(), 1);
    }

    #[test]
    fn long_lines_are_broken_between_letters_and_come_back_whole() {
        let long = format!("SUMMARY:{}", "äöü€🎉 ".repeat(40));
        let lines = Lines(vec![long]);
        let out = lines.written();
        assert!(out.split("\r\n").all(|l| l.len() <= MOST));
        assert_eq!(Lines::read(&out), lines);
        // The database keeps them with other ends.
        assert_eq!(Lines::read(&out.replace("\r\n", "\n")), lines);
    }

    #[test]
    fn no_text_can_be_a_line_of_its_own() {
        let bad = "a;b,c\\d\r\nEND:VEVENT\nx";
        let good = escaped(bad);
        assert_eq!(good, "a\\;b\\,c\\\\d\\nEND:VEVENT\\nx");
        assert_eq!(unescaped(&good), bad.replace('\r', ""));
    }
}
