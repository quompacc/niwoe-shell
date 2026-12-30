//! Folders from IMAP `LIST` responses: role, display name, which to skip.

use crate::desk::LEVEL;
use async_imap::imap_proto::NameAttribute;

/// Longest folder path kept; anything longer is skipped.
const MAX_PATH_LEN: usize = 1000;
/// Longest display name, in characters.
const MAX_NAME_LEN: usize = 200;
/// Most folders kept per account.
pub const MOST: usize = 2000;

/// What a folder is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Role {
    Inbox,
    Drafts,
    Sent,
    Archive,
    Trash,
    Spam,
    /// Every message once more (Gmail's "All Mail").
    All,
    /// Every flagged message once more.
    Flagged,
}

/// The roles as the database keeps them.
const WORDS: [(Role, &str); 8] = [
    (Role::Inbox, "inbox"),
    (Role::Drafts, "drafts"),
    (Role::Sent, "sent"),
    (Role::Archive, "archive"),
    (Role::Trash, "trash"),
    (Role::Spam, "spam"),
    (Role::All, "all"),
    (Role::Flagged, "flagged"),
];

impl Role {
    pub fn word(self) -> &'static str {
        let own = WORDS.iter().find(|(role, _)| *role == self);
        own.map_or("", |(_, word)| word)
    }

    pub fn named(word: &str) -> Option<Role> {
        let own = WORDS.iter().find(|(_, w)| *w == word);
        own.map(|(role, _)| *role)
    }
}

/// What servers that do not say it themselves call these folders.
const USUAL: [(Role, &[&str]); 5] = [
    (
        Role::Sent,
        &[
            "sent",
            "sent items",
            "sent messages",
            "sent mail",
            "gesendet",
            "gesendete objekte",
            "gesendete elemente",
        ],
    ),
    (Role::Drafts, &["drafts", "draft", "entwürfe", "entwurf"]),
    (
        Role::Trash,
        &[
            "trash",
            "deleted",
            "deleted items",
            "deleted messages",
            "papierkorb",
            "gelöscht",
            "gelöschte objekte",
            "gelöschte elemente",
        ],
    ),
    (
        Role::Spam,
        &[
            "spam",
            "junk",
            "junk e-mail",
            "junk mail",
            "bulk mail",
            "spamverdacht",
            "unerwünscht",
        ],
    ),
    (Role::Archive, &["archive", "archives", "archiv"]),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folder {
    /// The mailbox name exactly as the server sent it (modified UTF-7), for
    /// later IMAP commands.
    pub path: String,
    /// Decoded, without control or invisible characters, for display only;
    /// [`LEVEL`] stands between its levels.
    pub name: String,
    pub role: Option<Role>,
}

impl Folder {
    /// It only shows messages of other folders once more.
    pub fn repeats(&self) -> bool {
        matches!(self.role, Some(Role::All | Role::Flagged))
    }
}

/// Builds a folder from one `LIST` answer, or `None` if it cannot be used:
/// not selectable, non-existent or unreasonably long.
pub fn folder(
    path: &str,
    delimiter: Option<&str>,
    attributes: &[NameAttribute<'_>],
) -> Option<Folder> {
    let flag = |name: &str| {
        attributes
            .iter()
            .any(|a| matches!(a, NameAttribute::Extension(ext) if ext.eq_ignore_ascii_case(name)))
    };
    let not_selectable = attributes
        .iter()
        .any(|a| matches!(a, NameAttribute::NoSelect))
        || flag("\\Noselect")
        || flag("\\NonExistent");
    if not_selectable || path.is_empty() || path.len() > MAX_PATH_LEN {
        return None;
    }
    let role = role(path, attributes);
    Some(Folder {
        path: path.to_owned(),
        name: display_name(path, delimiter),
        role,
    })
}

fn strip_hidden(text: &str) -> String {
    let hidden = |c: char| {
        c.is_control()
            || matches!(c, '\u{061C}' | '\u{200B}' | '\u{200E}'..='\u{200F}' | '\u{2028}'..='\u{202E}'
                | '\u{2060}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}')
    };
    text.chars().filter(|c| !hidden(*c)).collect()
}

/// RFC 6154 special use; `INBOX` is the inbox by definition (RFC 3501).
fn role(path: &str, attributes: &[NameAttribute<'_>]) -> Option<Role> {
    if path.eq_ignore_ascii_case("INBOX") {
        return Some(Role::Inbox);
    }
    attributes.iter().find_map(|a| match a {
        NameAttribute::Sent => Some(Role::Sent),
        NameAttribute::Drafts => Some(Role::Drafts),
        NameAttribute::Trash => Some(Role::Trash),
        NameAttribute::Junk => Some(Role::Spam),
        NameAttribute::Archive => Some(Role::Archive),
        NameAttribute::All => Some(Role::All),
        NameAttribute::Flagged => Some(Role::Flagged),
        // Gmail's older XLIST spelling.
        NameAttribute::Extension(ext) if ext.eq_ignore_ascii_case("\\Inbox") => Some(Role::Inbox),
        _ => None,
    })
}

/// Give the roles no folder claims to those with a usual name. Only the last
/// part counts: many servers keep all folders below the inbox.
pub fn by_name(folders: &mut [Folder]) {
    for (role, names) in USUAL {
        if folders.iter().any(|f| f.role == Some(role)) {
            continue;
        }
        let usual = |f: &Folder| {
            let last = f.name.rsplit(LEVEL).next().unwrap_or_default();
            names.contains(&last.to_lowercase().as_str())
        };
        let mut free = folders.iter_mut().filter(|f| f.role.is_none());
        if let Some(found) = free.find(|f| usual(f)) {
            found.role = Some(role);
        }
    }
}

/// A role belongs to one folder only; later folders claiming it keep their
/// place but lose the role.
pub fn one_each(folders: &mut [Folder]) {
    let mut seen = Vec::new();
    for folder in folders {
        if let Some(role) = folder.role {
            if seen.contains(&role) {
                folder.role = None;
            } else {
                seen.push(role);
            }
        }
    }
}

/// The folder name for display: modified UTF-7 decoded (or the raw path if
/// it is not valid), control and invisible characters removed, length
/// limited.
pub fn display_name(path: &str, delimiter: Option<&str>) -> String {
    let level = |part: &str| {
        let decoded = decode_modified_utf7(part).unwrap_or_else(|| part.to_owned());
        strip_hidden(&decoded)
    };
    let levels: Vec<String> = match delimiter.filter(|d| !d.is_empty()) {
        Some(d) => path.split(d).map(level).collect(),
        None => vec![level(path)],
    };
    let name = levels.join(&LEVEL.to_string());
    name.chars().take(MAX_NAME_LEN).collect()
}

/// Decodes IMAP's modified UTF-7 (RFC 3501, section 5.1.3). `None` for
/// malformed input.
pub fn decode_modified_utf7(raw: &str) -> Option<String> {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(c) = rest.chars().next() {
        if c == '&' {
            let end = rest.find('-')?;
            let encoded = &rest[1..end];
            if encoded.is_empty() {
                out.push('&');
            } else {
                out.push_str(&decode_utf16_base64(encoded)?);
            }
            rest = &rest[end + 1..];
        } else if (' '..='~').contains(&c) {
            out.push(c);
            rest = &rest[1..];
        } else {
            // Only printable ASCII may appear unencoded.
            return None;
        }
    }
    Some(out)
}

/// Modified base64 (`,` instead of `/`, no padding) of UTF-16BE.
fn decode_utf16_base64(encoded: &str) -> Option<String> {
    let mut units = Vec::with_capacity(encoded.len() * 6 / 16);
    let mut bits: u32 = 0;
    let mut count = 0;
    for byte in encoded.bytes() {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b',' => 63,
            _ => return None,
        };
        bits = (bits << 6) | u32::from(value);
        count += 6;
        if count >= 16 {
            count -= 16;
            units.push(((bits >> count) & 0xffff) as u16);
        }
    }
    // At most five padding bits are left over, and they must be zero.
    if count >= 6 || bits & ((1 << count) - 1) != 0 || units.is_empty() {
        return None;
    }
    String::from_utf16(&units).ok()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::borrow::Cow;

    fn ext(name: &'static str) -> NameAttribute<'static> {
        NameAttribute::Extension(Cow::Borrowed(name))
    }

    #[test]
    fn roles_from_special_use_attributes() {
        let cases = [
            ("INBOX", vec![], Some(Role::Inbox)),
            ("inbox", vec![NameAttribute::Marked], Some(Role::Inbox)),
            (
                "[Gmail]/Gesendet",
                vec![NameAttribute::Sent],
                Some(Role::Sent),
            ),
            ("Drafts", vec![NameAttribute::Drafts], Some(Role::Drafts)),
            (
                "Deleted Messages",
                vec![NameAttribute::Trash],
                Some(Role::Trash),
            ),
            ("Junk", vec![NameAttribute::Junk], Some(Role::Spam)),
            ("Archive", vec![NameAttribute::Archive], Some(Role::Archive)),
            (
                "[Gmail]/Markiert",
                vec![NameAttribute::Flagged],
                Some(Role::Flagged),
            ),
            (
                "Alles",
                vec![ext("\\HasNoChildren"), NameAttribute::All],
                Some(Role::All),
            ),
            ("Posteingang", vec![ext("\\Inbox")], Some(Role::Inbox)),
            ("Belege", vec![ext("\\HasNoChildren")], None),
            ("[Gmail]/Wichtig", vec![ext("\\Important")], None),
        ];
        for (path, attributes, expected) in cases {
            let folder = folder(path, None, &attributes).unwrap();
            assert_eq!(folder.role, expected, "{path}");
            assert_eq!(folder.path, path);
        }
    }

    #[test]
    fn unusable_folders_are_skipped() {
        assert!(folder("[Gmail]", None, &[NameAttribute::NoSelect]).is_none());
        assert!(folder("Weg", None, &[ext("\\NonExistent")]).is_none());
        assert!(folder("Weg", None, &[ext("\\NOSELECT")]).is_none());
        assert!(folder("", None, &[]).is_none());
        assert!(folder(&"a".repeat(1001), None, &[]).is_none());
        // \Noinferiors only forbids children.
        assert!(folder("Notes", None, &[NameAttribute::NoInferiors]).is_some());
    }

    #[test]
    fn a_role_is_kept_by_the_first_folder_only() {
        let mut folders = vec![
            folder("Sent", None, &[NameAttribute::Sent]).unwrap(),
            folder("Sent Items", None, &[NameAttribute::Sent]).unwrap(),
        ];
        one_each(&mut folders);
        assert_eq!(folders[0].role, Some(Role::Sent));
        assert_eq!(folders[1].role, None);
    }

    #[test]
    fn servers_that_say_nothing_are_understood_by_name() {
        let names = [
            "INBOX",
            "INBOX.Sent",
            "INBOX.Entw&APw-rfe",
            "Trash",
            "INBOX.Belege",
            "Spam",
        ];
        let mut folders: Vec<_> = names
            .iter()
            .map(|n| folder(n, Some("."), &[]).unwrap())
            .collect();
        by_name(&mut folders);
        let roles: Vec<_> = folders.iter().map(|f| f.role).collect();
        let expected = [
            Some(Role::Inbox),
            Some(Role::Sent),
            Some(Role::Drafts),
            Some(Role::Trash),
            None,
            Some(Role::Spam),
        ];
        assert_eq!(roles, expected);

        // What the server says goes first.
        let mut said = vec![
            folder("Sent", None, &[]).unwrap(),
            folder("Raus", None, &[NameAttribute::Sent]).unwrap(),
        ];
        by_name(&mut said);
        assert_eq!((said[0].role, said[1].role), (None, Some(Role::Sent)));
        for (role, word) in WORDS {
            assert_eq!((role.word(), Role::named(word)), (word, Some(role)));
        }
    }

    #[test]
    fn modified_utf7_decodes() {
        let cases = [
            ("INBOX", "INBOX"),
            ("Entw&APw-rfe", "Entwürfe"),
            ("[Gmail]/Gel&APY-scht", "[Gmail]/Gelöscht"),
            ("&ZeVnLIqe-", "日本語"),
            ("Tom &- Jerry", "Tom & Jerry"),
            ("&AMQ-rger/&AMQ-", "Ärger/Ä"),
            ("Smile &2D3eAA-", "Smile 😀"),
            ("", ""),
        ];
        for (raw, expected) in cases {
            assert_eq!(
                decode_modified_utf7(raw).as_deref(),
                Some(expected),
                "{raw}"
            );
        }
    }

    #[test]
    fn malformed_modified_utf7_is_rejected() {
        for raw in [
            "Entw&APw",  // shift not closed
            "&APw/-",    // '/' is not in the modified alphabet
            "&AP-",      // too short for one UTF-16 unit
            "&APx-",     // non-zero padding bits
            "&2D0-",     // lone high surrogate
            "&2D3eAA",   // not closed
            "&-&",       // second shift not closed
            "Entwürfe",  // raw non-ASCII
            "tab\there", // control character
        ] {
            assert_eq!(decode_modified_utf7(raw), None, "{raw:?}");
        }
    }

    #[test]
    fn display_names_are_sanitised() {
        assert_eq!(display_name("Entw&APw-rfe", None), "Entwürfe");
        // Malformed: shown as sent, minus control characters.
        assert_eq!(display_name("Entw&APw", None), "Entw&APw");
        assert_eq!(display_name("bad\r\nname", None), "badname");
        // Encoded control and bidi characters are removed after decoding:
        // U+0007, U+202E.
        assert_eq!(display_name("a&AAc-b&IC4-c", None), "abc");
        assert_eq!(display_name(&"x".repeat(500), None).chars().count(), 200);
    }
}
