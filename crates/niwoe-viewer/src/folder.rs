//! The pictures to step through: those of the folder, or the files named
//! on the command line when they are more than one.

use std::cmp::Ordering;
use std::os::unix::ffi::OsStringExt;
use std::path::{Path, PathBuf};

/// Formats the viewer opens, by the ending of the name.
const ENDINGS: [&str; 15] = [
    "png", "apng", "jpg", "jpeg", "jpe", "jfif", "webp", "svg", "gif", "bmp", "tif", "tiff",
    "heic", "heif", "avif",
];
const ENDING_JXL: &str = "jxl";

fn is_picture(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        let e = e.to_ascii_lowercase();
        e == ENDING_JXL || ENDINGS.contains(&e.as_str())
    })
}

/// A path or `file://` address from the command line.
pub fn argument(arg: std::ffi::OsString) -> PathBuf {
    let bytes = arg.into_vec();
    let Some(rest) = bytes.strip_prefix(b"file://") else {
        return PathBuf::from(std::ffi::OsString::from_vec(bytes));
    };
    let mut out = Vec::with_capacity(rest.len());
    let mut i = 0;
    while i < rest.len() {
        let hex = |b: Option<&u8>| b.and_then(|b| char::from(*b).to_digit(16));
        match (rest[i], hex(rest.get(i + 1)), hex(rest.get(i + 2))) {
            (b'%', Some(a), Some(b)) => {
                out.push((a * 16 + b) as u8);
                i += 3;
            }
            (byte, ..) => {
                out.push(byte);
                i += 1;
            }
        }
    }
    PathBuf::from(std::ffi::OsString::from_vec(out))
}

/// The pictures to step through from `path`, and which one is first: the
/// file itself, or the newest one of a folder.
pub fn from(path: &Path) -> (Vec<PathBuf>, usize) {
    if path.is_dir() {
        let files = inside(path);
        let taken = |f: &PathBuf| std::fs::metadata(f).and_then(|m| m.modified()).ok();
        let newest = (0..files.len()).max_by_key(|i| taken(&files[*i]));
        return (files, newest.unwrap_or(0));
    }
    let files = beside(path);
    let open = path.file_name();
    let at = files.iter().position(|f| f.file_name() == open);
    (files, at.unwrap_or(0))
}

/// The user's folder for pictures (`user-dirs.dirs`), else the home folder.
pub fn pictures() -> PathBuf {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| "/".into());
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .unwrap_or_else(|| home.join(".config"));
    let text = std::fs::read_to_string(config.join("user-dirs.dirs")).unwrap_or_default();
    pictures_in(&text, &home)
        .filter(|dir| dir.is_dir())
        .unwrap_or(home)
}

fn pictures_in(text: &str, home: &Path) -> Option<PathBuf> {
    let value = text
        .lines()
        .find_map(|l| l.trim().strip_prefix("XDG_PICTURES_DIR="))?
        .trim_matches('"');
    match value.strip_prefix("$HOME/") {
        Some(rest) => Some(home.join(rest)),
        None => value.starts_with('/').then(|| PathBuf::from(value)),
    }
}

/// The pictures beside `path`. It is always among them, whatever its name
/// ends with.
fn beside(path: &Path) -> Vec<PathBuf> {
    let dir = match path.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir,
        _ => Path::new("."),
    };
    let mut files = inside(dir);
    if !files.iter().any(|f| f.file_name() == path.file_name()) {
        files.push(path.to_path_buf());
        sort(&mut files);
    }
    files
}

/// The pictures in `dir`, in the order people count: 2 before 10.
fn inside(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| {
            !entry.file_name().as_encoded_bytes().starts_with(b".")
                && entry.file_type().is_ok_and(|t| !t.is_dir())
        })
        .map(|entry| dir.join(entry.file_name()))
        .filter(|file| is_picture(file))
        .collect();
    sort(&mut files);
    files
}

fn sort(files: &mut [PathBuf]) {
    files.sort_by(|a, b| order(&name(a), &name(b)));
}

pub fn name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Names compared without case, runs of digits as numbers.
fn order(a: &str, b: &str) -> Ordering {
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    loop {
        let (Some(&c), Some(&d)) = (x.peek(), y.peek()) else {
            return x
                .peek()
                .is_some()
                .cmp(&y.peek().is_some())
                .then_with(|| a.cmp(b));
        };
        let found = if c.is_ascii_digit() && d.is_ascii_digit() {
            let number = |from: &mut std::iter::Peekable<std::str::Chars>| {
                let mut digits = String::new();
                while let Some(c) = from.next_if(char::is_ascii_digit) {
                    if !(digits.is_empty() && c == '0') {
                        digits.push(c);
                    }
                }
                digits
            };
            let (m, n) = (number(&mut x), number(&mut y));
            m.len().cmp(&n.len()).then(m.cmp(&n))
        } else {
            x.next();
            y.next();
            c.to_lowercase().cmp(d.to_lowercase())
        };
        if found != Ordering::Equal {
            return found;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_count_like_people_do() {
        let mut names = [
            "Bild 10.png",
            "bild 2.png",
            "Bild 1.png",
            "Bild 02b.png",
            "a.png",
        ];
        names.sort_by(|a, b| order(a, b));
        assert_eq!(
            names,
            [
                "a.png",
                "Bild 1.png",
                "bild 2.png",
                "Bild 02b.png",
                "Bild 10.png"
            ]
        );
    }

    #[test]
    fn the_folder_for_pictures_is_the_users() {
        let home = Path::new("/home/a");
        let text = "# x\nXDG_MUSIC_DIR=\"$HOME/Musik\"\nXDG_PICTURES_DIR=\"$HOME/Bilder\"\n";
        assert_eq!(pictures_in(text, home), Some("/home/a/Bilder".into()));
        let fixed = "XDG_PICTURES_DIR=\"/daten/fotos\"";
        assert_eq!(pictures_in(fixed, home), Some("/daten/fotos".into()));
        assert_eq!(pictures_in("", home), None);
    }

    #[test]
    fn addresses_and_paths_name_the_same_file() {
        assert_eq!(
            argument("file:///home/a/Gr%C3%BCn%20100%.png".into()),
            PathBuf::from("/home/a/Grün 100%.png")
        );
        assert_eq!(argument("a b%20.png".into()), PathBuf::from("a b%20.png"));
    }

    #[test]
    fn the_folder_lists_pictures_and_the_named_file() {
        let dir = std::env::temp_dir().join(format!("niwoe-viewer-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("ordner.png")).unwrap();
        for file in ["b.JPG", "a.png", ".c.png", "text.txt", "ohne"] {
            std::fs::write(dir.join(file), "").unwrap();
        }
        let names: Vec<_> = beside(&dir.join("ohne")).iter().map(|f| name(f)).collect();
        assert_eq!(names, ["a.png", "b.JPG", "ohne"]);
        assert_eq!(from(&dir.join("b.JPG")).1, 1);
        assert_eq!(from(&dir).0.len(), 2);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
