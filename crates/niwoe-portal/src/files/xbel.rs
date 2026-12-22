//! "Zuletzt verwendet": `~/.local/share/recently-used.xbel`, the file GTK
//! keeps (Desktop Bookmark Specification). Read without an XML crate: the
//! `<bookmark href=… modified=… visited=…>` tags are all the dialog needs.
//! Writing changes only what it must: a known file gets new times in its
//! tag, a new one a `<bookmark>` block before `</xbel>`; everything else
//! stays byte for byte. Written to a new file and renamed over the old.

use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

/// Recent files shown at most.
pub const SHOWN: usize = 100;

/// `$XDG_DATA_HOME/recently-used.xbel` or `~/.local/share/…`.
pub fn file() -> Option<PathBuf> {
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))?;
    Some(data.join("recently-used.xbel"))
}

/// One bookmark: its URI and its latest time (ISO 8601, sorts as text).
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub href: String,
    pub stamp: String,
}

/// Seconds since the epoch of a stamp like `2026-12-21T14:44:50.86Z`
/// (UTC, as GTK writes them).
pub fn seconds(stamp: &str) -> Option<i64> {
    let num = |a: usize, b: usize| stamp.get(a..b)?.parse::<i64>().ok();
    let (y, m, d) = (num(0, 4)?, num(5, 7)?, num(8, 10)?);
    let (hh, mm, ss) = (num(11, 13)?, num(14, 16)?, num(17, 19)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    // Days from the civil date (Howard Hinnant's algorithm).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + hh * 3600 + mm * 60 + ss)
}

/// The bookmarks of `text`, newest first.
pub fn parse(text: &str) -> Vec<Item> {
    let mut items: Vec<Item> = tags(text)
        .filter_map(|(_, tag)| {
            let href = attr(tag, "href")?;
            let stamp = ["visited", "modified", "added"]
                .iter()
                .filter_map(|k| attr(tag, k))
                .max()
                .unwrap_or_default();
            Some(Item { href, stamp })
        })
        .collect();
    items.sort_by(|a, b| b.stamp.cmp(&a.stamp));
    items
}

/// The `<bookmark …>` opening tags of `text` with their byte offsets.
fn tags(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut from = 0;
    std::iter::from_fn(move || {
        let start = from + text.get(from..)?.find("<bookmark ")?;
        let end = start + text[start..].find('>')?;
        from = end + 1;
        Some((start, &text[start..=end]))
    })
}

/// The unescaped value of attribute `name` in `tag`.
fn attr(tag: &str, name: &str) -> Option<String> {
    let mut rest = tag;
    loop {
        let at = rest.find(name)?;
        let before = rest[..at].chars().last();
        let after = &rest[at + name.len()..];
        let after_trim = after.trim_start();
        if before.is_some_and(char::is_whitespace) && after_trim.starts_with('=') {
            let value = after_trim[1..].trim_start();
            let quote = value.chars().next().filter(|q| *q == '"' || *q == '\'')?;
            let end = value[1..].find(quote)?;
            return Some(unescape(&value[1..1 + end]));
        }
        rest = after;
    }
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// `text` (the file, or `None` when there is none) with `href` noted as
/// used `now` by `app` (a name and how to start it with a URI).
pub fn add(text: Option<&str>, href: &str, mime: &str, app: &str, exec: &str, now: &str) -> String {
    let text = text.unwrap_or(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<xbel version=\"1.0\"\n      \
         xmlns:bookmark=\"http://www.freedesktop.org/standards/desktop-bookmarks\"\n      \
         xmlns:mime=\"http://www.freedesktop.org/standards/shared-mime-info\"\n>\n</xbel>\n",
    );
    if let Some((start, tag)) =
        tags(text).find(|(_, tag)| attr(tag, "href").as_deref() == Some(href))
    {
        let mut tag = tag.to_owned();
        for key in ["modified", "visited"] {
            tag = set_attr(&tag, key, now);
        }
        let mut out = String::with_capacity(text.len() + 64);
        out.push_str(&text[..start]);
        out.push_str(&tag);
        out.push_str(&text[start + tag_len(text, start)..]);
        return out;
    }
    let block = format!(
        "  <bookmark href=\"{href}\" added=\"{now}\" modified=\"{now}\" visited=\"{now}\">\n    \
         <info>\n      <metadata owner=\"http://freedesktop.org\">\n        \
         <mime:mime-type type=\"{mime}\"/>\n        <bookmark:applications>\n          \
         <bookmark:application name=\"{app}\" exec=\"{exec}\" modified=\"{now}\" count=\"1\"/>\n        \
         </bookmark:applications>\n      </metadata>\n    </info>\n  </bookmark>\n",
        href = escape(href),
        mime = escape(mime),
        app = escape(app),
        exec = escape(exec),
    );
    match text.rfind("</xbel>") {
        Some(end) => format!("{}{block}{}", &text[..end], &text[end..]),
        // Not a file we understand: start a new one rather than break it.
        None => add(None, href, mime, app, exec, now),
    }
}

fn tag_len(text: &str, start: usize) -> usize {
    text[start..].find('>').map_or(0, |e| e + 1)
}

/// `tag` with attribute `key` set to `value` (added when missing).
fn set_attr(tag: &str, key: &str, value: &str) -> String {
    let needle = format!(" {key}=\"");
    if let Some(at) = tag.find(&needle) {
        let from = at + needle.len();
        if let Some(len) = tag[from..].find('"') {
            return format!("{}{value}{}", &tag[..from], &tag[from + len..]);
        }
    }
    let end = tag.len() - 1;
    format!("{} {key}=\"{value}\"{}", &tag[..end], &tag[end..])
}

/// Note `paths` (URI and type) as used now by the program `app` (its app
/// id; empty for none), in the file at `file`.
pub fn note(file: &Path, paths: &[(String, String)], app: &str) -> std::io::Result<()> {
    let now = now_iso();
    // The app id is no command; the file is opened the usual way.
    let exec = "'xdg-open %u'";
    let app = if app.is_empty() {
        "xdg-desktop-portal-niwoe"
    } else {
        app
    };
    let mut text = match std::fs::read_to_string(file) {
        Ok(text) => Some(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        // Unreadable is not empty: the list is left as it is.
        Err(e) => return Err(e),
    };
    for (href, mime) in paths {
        text = Some(add(text.as_deref(), href, mime, app, exec, &now));
    }
    let Some(text) = text else { return Ok(()) };
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = file.with_extension("xbel.niwoe-neu");
    // The list tells what the user worked on; only they may read it.
    let _ = std::fs::remove_file(&tmp);
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)?
        .write_all(text.as_bytes())?;
    std::fs::rename(&tmp, file)
}

/// Now in UTC as GTK writes it: `2026-12-21T14:44:50.861423Z`.
fn now_iso() -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let t: libc::time_t = now.as_secs() as libc::time_t;
    // SAFETY: `tm` is plain data that gmtime_r fills.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    // SAFETY: both pointers are valid for the call.
    unsafe { libc::gmtime_r(&t, &mut tm) };
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:06}Z",
        tm.tm_year + 1900,
        tm.tm_mon + 1,
        tm.tm_mday,
        tm.tm_hour,
        tm.tm_min,
        tm.tm_sec,
        now.subsec_micros()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const GTK: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<xbel version="1.0"
      xmlns:bookmark="http://www.freedesktop.org/standards/desktop-bookmarks"
      xmlns:mime="http://www.freedesktop.org/standards/shared-mime-info"
>
  <bookmark href="file:///home/ed/a%20b.png" added="2026-12-21T14:44:50.861423Z" modified="2026-12-21T14:44:50.861424Z" visited="2026-12-21T14:44:50.861423Z">
    <info>
      <metadata owner="http://freedesktop.org">
        <mime:mime-type type="image/png"/>
        <bookmark:applications>
          <bookmark:application name="loupe" exec="&apos;loupe %u&apos;" modified="2026-12-21T14:44:50.861424Z" count="1"/>
        </bookmark:applications>
      </metadata>
    </info>
  </bookmark>
  <bookmark href="file:///home/ed/x&amp;y.pdf" added="2026-12-21T18:05:15Z" modified="2026-12-21T18:05:15Z" visited="2026-12-21T18:06:00Z">
  </bookmark>
</xbel>
"#;

    #[test]
    fn bookmarks_come_newest_first() {
        let items = parse(GTK);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].href, "file:///home/ed/x&y.pdf");
        assert_eq!(items[0].stamp, "2026-12-21T18:06:00Z");
        assert_eq!(items[1].href, "file:///home/ed/a%20b.png");
        assert!(parse("kaputt <bookmark href=").is_empty());
    }

    #[test]
    fn a_known_file_gets_new_times_and_the_rest_stays() {
        let now = "2026-12-22T08:00:00.000000Z";
        let out = add(
            Some(GTK),
            "file:///home/ed/a%20b.png",
            "image/png",
            "x",
            "'x %u'",
            now,
        );
        assert_eq!(out.len(), GTK.len());
        assert_eq!(parse(&out)[0].href, "file:///home/ed/a%20b.png");
        assert!(out.contains("exec=\"&apos;loupe %u&apos;\""));
        let new = add(
            Some(&out),
            "file:///home/ed/neu.txt",
            "text/plain",
            "featherpad",
            "'featherpad %u'",
            now,
        );
        assert!(new.starts_with(&out[..out.rfind("</xbel>").unwrap()]));
        assert_eq!(parse(&new).len(), 3);
        assert!(new.ends_with("</xbel>\n"));
    }

    #[test]
    fn stamps_become_seconds() {
        assert_eq!(seconds("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(seconds("2026-12-21T14:44:50.861423Z"), Some(1_797_864_290));
        assert_eq!(seconds("2000-02-29T12:00:00Z"), Some(951_825_600));
        assert_eq!(seconds("kaputt"), None);
    }

    #[test]
    fn a_missing_file_is_started() {
        let out = add(None, "file:///a", "text/plain", "app", "'app %u'", "T");
        assert_eq!(
            parse(&out),
            [Item {
                href: "file:///a".into(),
                stamp: "T".into()
            }]
        );
        assert!(now_iso().ends_with('Z'));
    }
}
