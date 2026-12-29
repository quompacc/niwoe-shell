//! What of a database is shown where: the rows at the left, the lines of an
//! entry. Without any drawing.

use std::collections::HashSet;

use niwoe_i18n::t;
use niwoe_vault::change::bin;
use niwoe_vault::due::{due, Due};
use niwoe_vault::{fields, otp, Database, Entry, EntryId, EntryRef, GroupId, GroupRef};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    All,
    /// Passwords that should be changed.
    Due,
    /// The encryption should be renewed.
    Renew,
    Group(GroupId),
    Entry(EntryId),
    Trash(GroupId),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub item: Item,
    pub depth: usize,
    pub name: Box<str>,
    pub count: Option<usize>,
    /// Of a folder: what is in it shows.
    pub open: bool,
}

/// The folders whose content does not show at first: those KeePass has
/// closed, and the recycle bin.
pub fn closed(db: &Database) -> HashSet<GroupId> {
    let bin = bin(db);
    db.iter_all_groups()
        .filter(|g| !g.is_expanded || Some(g.id()) == bin)
        .map(|g| g.id())
        .collect()
}

pub fn title(entry: &Entry) -> &str {
    let title = entry.get(fields::TITLE).filter(|t| !t.trim().is_empty());
    title.unwrap_or(t!("Without a name"))
}

pub fn renew() -> Row {
    Row {
        item: Item::Renew,
        depth: 0,
        name: t!("Renew encryption").into(),
        count: None,
        open: false,
    }
}

/// Entries in the order of their names, those in the bin left out.
pub fn all(db: &Database) -> Vec<EntryId> {
    let mut out = Vec::new();
    collect(&db.root(), bin(db), &mut out);
    by_name(db, out)
}

/// The entries in a folder and the folders of it, in the order of names.
pub fn inside(db: &Database, id: GroupId) -> Vec<EntryId> {
    let mut out = Vec::new();
    if let Some(group) = db.group(id) {
        // The bin shows only for itself.
        collect(&group, bin(db).filter(|bin| *bin != id), &mut out);
    }
    by_name(db, out)
}

fn by_name(db: &Database, mut out: Vec<EntryId>) -> Vec<EntryId> {
    out.sort_by_key(|id| db.entry(*id).map(|e| title(&e).to_lowercase()));
    out
}

fn collect(group: &GroupRef<'_>, bin: Option<GroupId>, out: &mut Vec<EntryId>) {
    if Some(group.id()) == bin {
        return;
    }
    out.extend(group.entries().map(|e| e.id()));
    for g in group.groups() {
        collect(&g, bin, out);
    }
}

pub fn all_due(db: &Database) -> Vec<EntryId> {
    let mut all = all(db);
    all.retain(|id| db.entry(*id).is_some_and(|e| due(&e).is_some()));
    all
}

fn matches(entry: &Entry, text: &str) -> bool {
    let named = [fields::TITLE, fields::USERNAME, fields::URL];
    let mut named = named.into_iter().filter_map(|f| entry.get(f));
    let has = |s: &str| s.to_lowercase().contains(text);
    named.any(has) || entry.tags.iter().any(|t| has(t))
}

/// The rows at the left. With a `search` only entries that have it, in
/// their folders, all of them open.
pub fn rows(db: &Database, closed: &HashSet<GroupId>, search: &str) -> Vec<Row> {
    let search = search.trim().to_lowercase();
    let bin = bin(db);
    let mut out = Vec::new();
    let row = |item, name: &str, count| Row {
        item,
        depth: 0,
        name: name.into(),
        count: Some(count),
        open: false,
    };
    if search.is_empty() {
        out.push(row(Item::All, t!("All entries"), all(db).len()));
        let due = all_due(db).len();
        if due > 0 {
            out.push(row(Item::Due, t!("Change password"), due));
        }
    }
    let walk = Walk {
        closed,
        search: &search,
        bin,
    };
    walk.inside(&db.root(), 0, &mut out);
    let bin = bin.filter(|_| search.is_empty());
    if let Some(bin) = bin.and_then(|id| db.group(id)) {
        let mut inside = Vec::new();
        collect(&bin, None, &mut inside);
        let open = !closed.contains(&bin.id());
        out.push(Row {
            open,
            ..row(Item::Trash(bin.id()), t!("Trash"), inside.len())
        });
        if open {
            walk.inside(&bin, 1, &mut out);
        }
    }
    out
}

struct Walk<'a> {
    closed: &'a HashSet<GroupId>,
    search: &'a str,
    bin: Option<GroupId>,
}

impl Walk<'_> {
    /// The folders in `group`, then its entries, each by name. How many
    /// entries that are, with those of folders.
    fn inside(&self, group: &GroupRef<'_>, depth: usize, out: &mut Vec<Row>) -> usize {
        let mut count = 0;
        let mut groups: Vec<_> = group.groups().collect();
        groups.retain(|g| Some(g.id()) != self.bin);
        groups.sort_by_key(|g| g.name.to_lowercase());
        for g in groups {
            let at = out.len();
            let open = !self.search.is_empty() || !self.closed.contains(&g.id());
            out.push(Row {
                item: Item::Group(g.id()),
                depth,
                name: g.name.as_str().into(),
                count: None,
                open,
            });
            let inside = self.inside(&g, depth + 1, out);
            if !open {
                out.truncate(at + 1);
            }
            if inside == 0 && !self.search.is_empty() {
                out.truncate(at);
                continue;
            }
            out[at].count = Some(inside);
            count += inside;
        }
        let mut entries: Vec<_> = group.entries().collect();
        entries.retain(|e| self.search.is_empty() || matches(e, self.search));
        entries.sort_by_key(|e| title(e).to_lowercase());
        count += entries.len();
        out.extend(entries.iter().map(|e| Row {
            item: Item::Entry(e.id()),
            depth,
            name: title(e).into(),
            count: None,
            open: false,
        }));
        count
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Plain,
    /// Shown as dots until asked for.
    Secret,
    /// A one-time code.
    Code,
    Link,
}

/// A line of an entry. The value stays in the database: `field` is its
/// name there.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub field: Box<str>,
    pub name: Box<str>,
    pub kind: Kind,
}

/// The lines of an entry: what it is for, and what else is stored in it.
pub fn lines(entry: &EntryRef<'_>) -> [Vec<Line>; 2] {
    let line = |field: &str, name: &str, kind| Line {
        field: field.into(),
        name: name.into(),
        kind,
    };
    let filled = |field: &str| entry.get(field).is_some_and(|v| !v.is_empty());
    let code = otp::code(entry, 0).is_some();
    let mut first = Vec::new();
    if filled(fields::USERNAME) {
        first.push(line(fields::USERNAME, t!("Username"), Kind::Plain));
    }
    if filled(fields::PASSWORD) {
        first.push(line(fields::PASSWORD, t!("Password"), Kind::Secret));
    }
    if code {
        first.push(line(fields::OTP, t!("One-time code"), Kind::Code));
    }
    if filled(fields::URL) {
        first.push(line(fields::URL, t!("Website"), Kind::Link));
    }
    let known = [
        fields::TITLE,
        fields::USERNAME,
        fields::PASSWORD,
        fields::URL,
        fields::NOTES,
    ];
    let mut more: Vec<Line> = entry
        .fields
        .iter()
        .filter(|(name, value)| !value.is_empty() && !known.contains(&name.as_str()))
        .filter(|(name, _)| !(code && name.as_str() == fields::OTP))
        .map(|(name, value)| {
            // A code that cannot be read is still a secret.
            let secret = value.is_protected() || name.as_str() == fields::OTP;
            let kind = if secret { Kind::Secret } else { Kind::Plain };
            line(name, name, kind)
        })
        .collect();
    more.sort_by_key(|l| l.name.to_lowercase());
    [first, more]
}

/// What to tell of an entry whose password should be changed.
pub fn due_text(due: Due) -> String {
    match due {
        Due::Expired => t!("Has expired").into(),
        Due::Expires(0) => t!("Expires today").into(),
        Due::Expires(1) => t!("Expires tomorrow").into(),
        Due::Expires(days) => t!("Expires in {days} days", days = days),
        Due::Old(days) => t!("Unchanged for {months} months", months = days / 30),
    }
}

/// The address to open for what is stored as a website: only pages of the
/// web, never a file or a command.
pub fn web(address: &str) -> Option<String> {
    let address = address.trim();
    let odd = |c: char| c.is_whitespace() || c.is_control();
    if address.is_empty() || address.contains(odd) || address.starts_with('-') {
        return None;
    }
    match address.split_once("://") {
        Some((kind, rest)) => {
            let web = ["http", "https"]
                .iter()
                .any(|k| kind.eq_ignore_ascii_case(k));
            (web && !rest.is_empty()).then(|| address.to_owned())
        }
        // "javascript:…" and the like have no name of a server before ":".
        None => {
            let server = address.split(['/', ':']).next()?;
            let named = server.contains('.') || server == "localhost";
            named.then(|| format!("https://{address}"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::sample;

    fn names(rows: &[Row]) -> Vec<(usize, &str, Option<usize>)> {
        rows.iter().map(|r| (r.depth, &*r.name, r.count)).collect()
    }

    #[test]
    fn folders_come_first_and_the_bin_last_and_closed() {
        niwoe_i18n::with_language(niwoe_i18n::Language::German, || {
            let db = sample();
            let rows = rows(&db, &closed(&db), "");
            let expected = [
                (0, "Alle Einträge", Some(4)),
                (0, "Passwort ändern", Some(2)),
                (0, "Finanzen", Some(1)),
                (1, "Musterbank", None),
                (0, "Privat", Some(2)),
                (1, "Apple iCloud", None),
                (1, "Google", None),
                (0, "Zuhause", Some(1)),
                (1, "Router", None),
                (0, "Papierkorb", Some(1)),
            ];
            assert_eq!(names(&rows), expected);
        });
    }

    #[test]
    fn searching_opens_folders_and_leaves_out_the_bin() {
        let db = sample();
        let mut closed = closed(&db);
        closed.extend(db.iter_all_groups().map(|g| g.id()));
        let found = rows(&db, &closed, " GOO");
        assert_eq!(names(&found), [(0, "Privat", Some(1)), (1, "Google", None)]);
        assert!(rows(&db, &closed, "alt").is_empty());
        assert!(rows(&db, &closed, "vT9#").is_empty(), "never in passwords");
    }

    #[test]
    fn an_entry_shows_its_login_and_then_what_else_is_in_it() {
        let db = sample();
        let google = all(&db)
            .into_iter()
            .filter_map(|id| db.entry(id))
            .find(|e| title(e) == "Google");
        let [first, more] = lines(&google.unwrap());
        let kinds: Vec<Kind> = first.iter().map(|l| l.kind).collect();
        assert_eq!(kinds, [Kind::Plain, Kind::Secret, Kind::Code, Kind::Link]);
        let more: Vec<_> = more.iter().map(|l| (&*l.name, l.kind)).collect();
        assert_eq!(
            more,
            [
                ("Kalender am Handy", Kind::Secret),
                ("Kundennummer", Kind::Plain),
                ("Thunderbird", Kind::Secret),
            ]
        );
    }

    #[test]
    fn only_pages_of_the_web_are_opened() {
        assert_eq!(
            web("https://a.example/x"),
            Some("https://a.example/x".into())
        );
        assert_eq!(web(" a.example "), Some("https://a.example".into()));
        assert_eq!(web("192.168.1.1:80"), Some("https://192.168.1.1:80".into()));
        for odd in [
            "",
            "file:///etc/passwd",
            "cmd://firefox",
            "javascript:alert(1)",
            "--help.html",
            "a.example b",
            "https://",
        ] {
            assert_eq!(web(odd), None, "{odd}");
        }
    }
}
