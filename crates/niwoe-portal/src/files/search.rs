//! The search by name (board 03, the user's choice: names only, no index):
//! the matching and the second line of a hit. The walk itself runs on the
//! file worker.

use niwoe_i18n::t;
use std::path::Path;

/// The bytes of `name` where `query` (already lower case) is found,
/// without regard to case.
pub fn find(name: &str, query: &str) -> Option<(u32, u32)> {
    if query.is_empty() {
        return None;
    }
    name.char_indices()
        .find_map(|(start, _)| match_at(&name[start..], query).map(|len| (start, start + len)))
        .map(|(a, b)| (a as u32, b as u32))
}

/// How many bytes of `name`'s start match `query` (lower case).
fn match_at(name: &str, query: &str) -> Option<usize> {
    let mut wanted = query.chars().peekable();
    for (off, c) in name.char_indices() {
        for lc in c.to_lowercase() {
            if wanted.next() != Some(lc) {
                return None;
            }
        }
        if wanted.peek().is_none() {
            return Some(off + c.len_utf8());
        }
    }
    None
}

/// The folder `dir` for the second line: "Dokumente › Haushalt" below
/// the home folder, t!("Home folder") for it, else the path.
pub fn place(dir: &Path, home: &Path) -> String {
    if dir == home {
        return t!("Home folder").into();
    }
    let (first, rest) = match (dir.strip_prefix(home), super::shares::root(dir)) {
        (Ok(rest), _) => (None, rest),
        (_, Some((name, root))) => (Some(name), dir.strip_prefix(root).unwrap_or(root)),
        _ => return dir.to_string_lossy().into_owned(),
    };
    first
        .into_iter()
        .chain(
            rest.components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned()),
        )
        .collect::<Vec<_>>()
        .join(" › ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hits_ignore_case_and_mark_the_bytes() {
        assert_eq!(find("Notizen Umzug.txt", "notiz"), Some((0, 5)));
        assert_eq!(find("Einkaufsnotiz.md", "notiz"), Some((8, 13)));
        assert_eq!(find("ÄRGER.txt", "ärger"), Some((0, 6)));
        assert_eq!(find("Bericht", "x"), None);
        assert_eq!(find("Bericht", ""), None);
    }

    #[test]
    fn the_place_reads_from_home() {
        let home = Path::new("/home/ed");
        assert_eq!(place(home, home), "Persönlicher Ordner");
        assert_eq!(
            place(Path::new("/home/ed/Dokumente/Haushalt"), home),
            "Dokumente › Haushalt"
        );
        assert_eq!(place(Path::new("/usr/share"), home), "/usr/share");
        let share = Path::new("/run/user/1000/gvfs/smb-share:server=nas,share=ablage");
        assert_eq!(place(share, home), "ablage (nas)");
        assert_eq!(
            place(&share.join("Backups/pc"), home),
            "ablage (nas) › Backups › pc"
        );
    }
}
