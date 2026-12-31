//! Who is in an address book: reads a contact (vCard, RFC 6350).

use calcard::vcard::{
    VCard, VCardEntry, VCardKind, VCardParameterName, VCardParameterValue, VCardProperty,
    VCardType, VCardValue,
};
use calcard::{Entry, Parser};

use crate::clean::{clean_lines, clean_text};

/// The longest one line may be, and a note.
const LINE: usize = 300;
const NOTE: usize = 20_000;
/// The year Apple writes where nobody gave one.
const NO_YEAR: u16 = 1604;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Contact {
    pub id: i64,
    pub book: i64,
    /// Empty if there is nothing at all to call it by.
    pub name: String,
    pub company: String,
    pub role: String,
    /// The year only where it is known.
    pub birthday: Option<(Option<u16>, u8, u8)>,
    pub ways: Vec<Way>,
    pub note: String,
}

/// A way to reach somebody.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Way {
    pub by: By,
    pub label: Label,
    /// An address has several lines.
    pub value: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum By {
    Mail,
    Phone,
    Address,
    Web,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Label {
    None,
    Home,
    Work,
    Mobile,
    Fax,
    /// As the user called it.
    Own(String),
}

impl Contact {
    pub fn mails(&self) -> impl Iterator<Item = &str> {
        let mails = self.ways.iter().filter(|w| w.by == By::Mail);
        mails.map(|w| w.value.as_str())
    }

    /// Whether every word of `query` stands somewhere in it.
    pub fn has(&self, query: &str) -> bool {
        let mut all = format!("{} {} {}", self.name, self.company, self.role);
        for way in &self.ways {
            all.push(' ');
            all.push_str(&way.value);
            if way.by == By::Phone {
                all.push(' ');
                all.extend(way.value.chars().filter(char::is_ascii_digit));
            }
        }
        let all = niwoe_i18n::plain(&all);
        let words = niwoe_i18n::plain(query);
        words.split_whitespace().all(|w| all.contains(w))
    }
}

pub fn in_order(all: &mut [Contact]) {
    all.sort_by_cached_key(|c| (c.name.is_empty(), niwoe_i18n::plain(&c.name), c.id));
}

/// Without pictures and sounds, which nobody here looks at.
pub fn slim(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut skips = false;
    for line in raw.split_inclusive('\n') {
        if !line.starts_with([' ', '\t']) {
            let name = line.split([':', ';']).next().unwrap_or_default();
            let name = name.rsplit('.').next().unwrap_or_default().trim();
            let heavy = ["PHOTO", "LOGO", "SOUND", "KEY"];
            skips = heavy.iter().any(|h| name.eq_ignore_ascii_case(h));
        }
        if !skips {
            out.push_str(line);
        }
    }
    out
}

/// `None` for a group, and for what is no contact.
pub fn read((id, book): (i64, i64), raw: &str) -> Option<Contact> {
    let Entry::VCard(card) = Parser::new(raw).entry() else {
        return None;
    };
    let own = |name: &str| card.entries.iter().find(|e| is(e, name));
    let group = |v: &VCardValue| match v {
        VCardValue::Kind(kind) => *kind == VCardKind::Group,
        other => other
            .as_text()
            .is_some_and(|t| t.eq_ignore_ascii_case("group")),
    };
    let kinds = [
        card.property(&VCardProperty::Kind),
        own("X-ADDRESSBOOKSERVER-KIND"),
    ];
    if kinds
        .into_iter()
        .flatten()
        .any(|e| e.values.iter().any(group))
    {
        return None;
    }
    let line = |property| {
        let entry = card.property(&property);
        entry.map_or(String::new(), |e| parts(e).join(" · "))
    };
    let mut ways: Vec<Way> = card.entries.iter().filter_map(|e| way(&card, e)).collect();
    ways.sort_by_key(|w| w.by);
    let company = line(VCardProperty::Org);
    let names = [
        line(VCardProperty::Fn),
        card.property(&VCardProperty::N).map_or(String::new(), full),
        line(VCardProperty::Nickname),
        company.clone(),
    ];
    let name = names.into_iter().find(|n| !n.is_empty());
    let name = name.or_else(|| ways.first().map(|w| w.value.replace('\n', ", ")));
    let note = card.property(&VCardProperty::Note);
    let note = note.map_or(String::new(), |e| {
        let all: Vec<_> = e.values.iter().filter_map(VCardValue::as_text).collect();
        clean_lines(&all.join(","), NOTE).trim().to_owned()
    });
    Some(Contact {
        id,
        book,
        name: name.unwrap_or_default(),
        company,
        role: line(VCardProperty::Title),
        birthday: card.property(&VCardProperty::Bday).and_then(birthday),
        ways,
        note,
    })
}

fn is(entry: &VCardEntry, name: &str) -> bool {
    matches!(&entry.name, VCardProperty::Other(n) if n.eq_ignore_ascii_case(name))
}

/// Everything in it that says something, piece by piece.
fn pieces(entry: &VCardEntry) -> Vec<Vec<String>> {
    let clean = |s: &str| clean_text(s, LINE).trim().to_owned();
    let values = entry.values.iter().map(|v| match v {
        VCardValue::Component(all) => all.iter().map(|s| clean(s)).collect(),
        other => vec![other.as_text().map(clean).unwrap_or_default()],
    });
    values.collect()
}

fn parts(entry: &VCardEntry) -> Vec<String> {
    let all = pieces(entry).into_iter().flatten();
    all.filter(|s| !s.is_empty()).collect()
}

/// "Dr. Anna Maria Muster": the family name comes first in the file.
fn full(entry: &VCardEntry) -> String {
    let all = pieces(entry);
    let at = |i: usize| all.get(i).map(|p| p.join(" ")).unwrap_or_default();
    let words = [at(3), at(1), at(2), at(0), at(4)];
    let words = words.iter().map(|w| w.trim()).filter(|w| !w.is_empty());
    words.collect::<Vec<_>>().join(" ")
}

/// Street, then code and town, then the country, each on a line.
fn address(entry: &VCardEntry) -> String {
    let all = pieces(entry);
    let at = |i: usize| all.get(i).map(|p| p.join(", ")).unwrap_or_default();
    let town = format!("{} {}", at(5), at(3));
    let lines = [at(0), at(1), at(2), town, at(4), at(6)];
    // Many write the street over several lines.
    let lines = lines.iter().map(|l| l.trim()).filter(|l| !l.is_empty());
    lines.collect::<Vec<_>>().join("\n")
}

fn way(card: &VCard, entry: &VCardEntry) -> Option<Way> {
    let first = || parts(entry).into_iter().next().unwrap_or_default();
    let (by, value) = match entry.name {
        VCardProperty::Email => (By::Mail, first()),
        VCardProperty::Tel => {
            let said = first();
            let number = said.strip_prefix("tel:").unwrap_or(&said);
            (By::Phone, number.to_owned())
        }
        VCardProperty::Adr => (By::Address, address(entry)),
        VCardProperty::Url => (By::Web, first()),
        _ => return None,
    };
    let label = label(card, entry);
    (!value.is_empty()).then_some(Way { by, label, value })
}

fn label(card: &VCard, entry: &VCardEntry) -> Label {
    // Apple keeps a name of one's own in a line beside it.
    let beside = entry.group.as_ref().and_then(|group| {
        let mut all = card.entries.iter();
        all.find(|e| e.group.as_ref() == Some(group) && is(e, "X-ABLabel"))
    });
    let own = beside.and_then(|e| parts(e).into_iter().next());
    // "_$!<HomePage>!$_" is one of its own words.
    if let Some(own) = own.filter(|o| !o.starts_with("_$!<")) {
        return Label::Own(own);
    }
    let types = entry.parameters(&VCardParameterName::Type);
    let types: Vec<&VCardType> = types
        .filter_map(|t| match t {
            VCardParameterValue::Type(kind) => Some(kind),
            _ => None,
        })
        .collect();
    let all = [
        (VCardType::Fax, Label::Fax),
        (VCardType::Cell, Label::Mobile),
        (VCardType::Work, Label::Work),
        (VCardType::Home, Label::Home),
    ];
    let known = all.into_iter().find(|(kind, _)| types.contains(&kind));
    known.map_or(Label::None, |k| k.1)
}

fn birthday(entry: &VCardEntry) -> Option<(Option<u16>, u8, u8)> {
    let (year, month, day) = match entry.values.first()? {
        VCardValue::PartialDateTime(at) => (at.year, at.month?, at.day?),
        other => {
            let digits: String = other.as_text()?.chars().filter(|c| *c != '-').collect();
            let two = |at: usize| digits.get(at..at + 2)?.parse().ok();
            match digits.len() {
                4 => (None, two(0)?, two(2)?),
                _ => (digits.get(..4)?.parse().ok(), two(4)?, two(6)?),
            }
        }
    };
    let good = (1..=12).contains(&month) && (1..=31).contains(&day);
    good.then_some((year.filter(|y| *y != NO_YEAR), month, day))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(lines: &str) -> Option<Contact> {
        let raw = format!("BEGIN:VCARD\nVERSION:3.0\n{lines}\nEND:VCARD\n");
        read((1, 2), &raw.replace('\n', "\r\n"))
    }

    #[test]
    fn a_contact_as_icloud_writes_it() {
        let all = card(
            "N:Beispiel;Mara;;Dr.;\nFN:Dr. Mara Beispiel\nORG:Bootshaus e.V.;Vorstand\nTITLE:Kassenwartin\n\
             EMAIL;type=INTERNET;type=HOME;type=pref:mara@verein.example\n\
             item1.EMAIL;type=INTERNET:kasse@verein.example\nitem1.X-ABLabel:Kasse\n\
             TEL;type=CELL;type=VOICE:+49 170 0000000\nTEL;type=WORK;type=FAX:030 000\n\
             item2.ADR;type=HOME:;;Uferweg 3\\nHinterhaus;Musterstadt;;12345;Deutschland\n\
             item3.URL:https://verein.example/\nitem3.X-ABLabel:_$!<HomePage>!$_\n\
             BDAY;X-APPLE-OMIT-YEAR=1604:1604-05-09\nNOTE:Erste Zeile\\nzweite\\, mit Komma",
        );
        let all = all.unwrap();
        assert_eq!(all.name, "Dr. Mara Beispiel");
        assert_eq!(all.company, "Bootshaus e.V. · Vorstand");
        assert_eq!(all.birthday, Some((None, 5, 9)));
        assert_eq!(all.note, "Erste Zeile\nzweite, mit Komma");
        let ways: Vec<_> = all
            .ways
            .iter()
            .map(|w| (w.by, &w.label, &*w.value))
            .collect();
        assert_eq!(
            ways,
            [
                (By::Mail, &Label::Home, "mara@verein.example"),
                (
                    By::Mail,
                    &Label::Own("Kasse".into()),
                    "kasse@verein.example"
                ),
                (By::Phone, &Label::Mobile, "+49 170 0000000"),
                (By::Phone, &Label::Fax, "030 000"),
                (
                    By::Address,
                    &Label::Home,
                    "Uferweg 3 Hinterhaus\n12345 Musterstadt\nDeutschland"
                ),
                (By::Web, &Label::None, "https://verein.example/"),
            ]
        );
        assert!(all.has("bootshaus MARA") && all.has("0170 ".trim_start_matches('0')));
        assert!(!all.has("mara otto"));
    }

    #[test]
    fn a_name_is_found_somewhere_and_a_group_is_nobody() {
        assert_eq!(card("N:Muster;Max;;;").unwrap().name, "Max Muster");
        assert_eq!(card("FN:\nORG:Hafenamt").unwrap().name, "Hafenamt");
        assert_eq!(card("EMAIL:a@b.example").unwrap().name, "a@b.example");
        assert_eq!(card("NOTE:x").unwrap().name, "");
        assert_eq!(card("FN:Alle\nX-ADDRESSBOOKSERVER-KIND:group"), None);
        assert_eq!(read((1, 1), "Unsinn"), None);
        assert_eq!(
            card("FN:A\nBDAY:19900114").unwrap().birthday,
            Some((Some(1990), 1, 14))
        );
        assert_eq!(card("FN:A\nBDAY:1990-13-40").unwrap().birthday, None);
    }

    #[test]
    fn pictures_do_not_stay() {
        let raw = "FN:A\r\nPHOTO;ENCODING=b:AAAA\r\n BBBB\r\n CCCC\r\nitem1.LOGO:x\r\nNOTE:PHOTO: ja\r\n weiter\r\n";
        assert_eq!(slim(raw), "FN:A\r\nNOTE:PHOTO: ja\r\n weiter\r\n");
    }
}
