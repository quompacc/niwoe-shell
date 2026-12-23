//! What flatpak prints: its progress, a program's sizes and what it may
//! access, and lists. The shell runs flatpak; this only reads.

use crate::extra::clean;
use niwoe_i18n::t;

/// How far a run is, from what flatpak writes to a terminal: the line
/// "Installing 2/7…" and the percentage it reports to the terminal's
/// title bar (`ESC ] 9 ; 4 ; 1 ; <percent> ESC \`).
#[derive(Debug, Default)]
pub struct Progress {
    /// The end of the last chunk, in case it was cut inside a mark.
    rest: String,
    step: u32,
    steps: u32,
    percent: u32,
}

const TITLE: &str = "\u{1b}]9;4;1;";

impl Progress {
    /// Reads on; the share done of the whole run (0 to 1) if it changed.
    pub fn feed(&mut self, chunk: &str) -> Option<f64> {
        let before = (self.step, self.steps, self.percent);
        let text = std::mem::take(&mut self.rest) + chunk;
        for (at, _) in text.match_indices(['I', 'U', '\u{1b}']) {
            let here = &text[at..];
            if let Some(percent) = here
                .strip_prefix(TITLE)
                .and_then(|r| number(r, ['\u{1b}', '\u{7}']))
            {
                self.percent = percent.min(100);
            }
            let word = ["Installing ", "Updating ", "Uninstalling "]
                .iter()
                .find_map(|w| here.strip_prefix(w));
            if let Some((step, rest)) = word.and_then(|r| r.split_once('/')) {
                let steps = rest.split(|c: char| !c.is_ascii_digit()).next();
                if let (Ok(step), Some(Ok(steps))) = (step.parse(), steps.map(str::parse)) {
                    if (step, steps) != (self.step, self.steps) {
                        (self.step, self.steps, self.percent) = (step, steps, 0);
                    }
                }
            }
        }
        // Long enough for either mark, short enough to be read twice.
        let mut from = text.len().saturating_sub(24);
        while !text.is_char_boundary(from) {
            from += 1;
        }
        self.rest = text[from..].to_string();
        ((self.step, self.steps, self.percent) != before).then(|| self.fraction())
    }

    fn fraction(&self) -> f64 {
        if self.steps == 0 || self.step == 0 {
            return 0.0;
        }
        let done = f64::from(self.step - 1) + f64::from(self.percent) / 100.0;
        (done / f64::from(self.steps)).clamp(0.0, 1.0)
    }
}

fn number(text: &str, end: [char; 2]) -> Option<u32> {
    let (digits, _) = text.split_once(end)?;
    digits.parse().ok()
}

/// "9.8 MB" (also with a no-break space), as flatpak and GLib write sizes.
pub fn parse_size(text: &str) -> Option<u64> {
    let text = text.trim();
    let split = text.find(|c: char| !c.is_ascii_digit() && c != '.')?;
    let (number, unit) = text.split_at(split);
    let scale = match unit.trim() {
        "byte" | "bytes" => 1.0,
        "kB" => 1e3,
        "MB" => 1e6,
        "GB" => 1e9,
        "TB" => 1e12,
        _ => return None,
    };
    Some((number.parse::<f64>().ok()? * scale) as u64)
}

/// The value of "   Key: value" in `flatpak remote-info`.
pub fn info_value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines().find_map(|line| {
        let (k, v) = line.split_once(':')?;
        (k.trim() == key).then_some(v.trim())
    })
}

/// One thing a program may do outside its sandbox.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Permission {
    pub label: String,
    /// It reaches so far that the sandbox protects little.
    pub far: bool,
}

/// What a program may access, from its metadata, the farthest first.
/// Drawing on the screen and the graphics card are not listed: every
/// program with a window has them.
pub fn permissions(metadata: &str) -> Vec<Permission> {
    let mut out: Vec<Permission> = Vec::new();
    let mut add = |far: bool, label: String| {
        if !out.iter().any(|p| p.label == label) {
            out.push(Permission { label, far });
        }
    };
    let mut group = "";
    for line in metadata.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            group = name;
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if group == "Session Bus Policy" || group == "System Bus Policy" {
            if key == "org.freedesktop.Flatpak" && matches!(value, "talk" | "own") {
                add(true, t!("Run programs outside its sandbox").into());
            }
            continue;
        }
        if group != "Context" {
            continue;
        }
        for item in value
            .split(';')
            .filter(|v| !v.is_empty() && !v.starts_with('!'))
        {
            match (key, item) {
                ("shared", "network") => add(false, t!("Internet and network").into()),
                ("sockets", "pulseaudio") => add(false, t!("Sound and microphone").into()),
                ("sockets", "cups") => add(false, t!("Printers").into()),
                ("sockets", "x11") => {
                    // Named, but not "far": most programs ask for it, and
                    // the desktop's own windows are Wayland's.
                    add(
                        false,
                        t!("Keyboard and windows of other X11 programs").into(),
                    );
                }
                ("sockets", "session-bus" | "system-bus") => {
                    add(true, t!("Control other programs and services").into());
                }
                ("devices", "all") => add(true, t!("All devices, including the camera").into()),
                ("devices", "input") => add(false, t!("Game controllers and input devices").into()),
                ("devices", "usb") => add(false, t!("USB devices").into()),
                ("filesystems", path) => {
                    if let Some((far, label)) = files(path) {
                        add(far, label);
                    }
                }
                _ => {}
            }
        }
    }
    out.sort_by_key(|p| !p.far);
    out
}

fn files(item: &str) -> Option<(bool, String)> {
    let (path, mode) = match item.rsplit_once(':') {
        Some((path, mode @ ("ro" | "rw" | "create"))) => (path, mode),
        _ => (item, "rw"),
    };
    let read_only = mode == "ro";
    let (far, what) = match path {
        "host" => (
            true,
            t!("All files, in your folder and in the system").to_string(),
        ),
        "home" | "~" => (true, t!("All files in your personal folder").to_string()),
        "host-os" | "host-etc" | "host-root" => (false, t!("Files of the system").to_string()),
        // Its own places and sockets say nothing to a person.
        _ if path.starts_with("xdg-run")
            || path.starts_with("xdg-config")
            || path.starts_with("xdg-data")
            || path.starts_with("xdg-cache")
            || path.starts_with("~/.") =>
        {
            return None;
        }
        _ => {
            let (base, sub) = path.split_once('/').unwrap_or((path, ""));
            let base = match base {
                "xdg-desktop" => t!("Desktop folder"),
                "xdg-documents" => t!("Documents folder"),
                "xdg-download" => t!("Downloads folder"),
                "xdg-music" => t!("Music folder"),
                "xdg-pictures" => t!("Pictures folder"),
                "xdg-videos" => t!("Videos folder"),
                "xdg-public-share" | "xdg-templates" => return None,
                _ => return Some((false, t!("Files in {path}", path = clean(path, 60)))),
            };
            let sub = clean(sub, 40);
            let slash = if sub.is_empty() { "" } else { "/" };
            (false, format!("{base}{slash}{sub}"))
        }
    };
    Some((
        far && !read_only,
        if read_only {
            t!("{what} (read only)", what = what)
        } else {
            what
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_counts_all_steps_together() {
        let mut p = Progress::default();
        assert_eq!(p.feed("Looking for matches…\r\n"), None);
        assert_eq!(
            p.feed("\rInstalling 1/4… \u{1b}[2m 0%  0 bytes/s"),
            Some(0.0)
        );
        assert_eq!(p.feed("\u{1b}]9;4;1;50\u{1b}\\"), Some(0.125));
        // Cut in the middle of the mark.
        assert_eq!(p.feed("\u{1b}]9;4;"), None);
        assert_eq!(p.feed("1;100\u{1b}\\"), Some(0.25));
        assert_eq!(
            p.feed("\rInstalling 2/4…"),
            Some(0.25),
            "the next one starts at 0"
        );
        assert_eq!(
            p.feed("\rInstalling 4/4…\u{1b}]9;4;1;100\u{1b}\\"),
            Some(1.0)
        );
        assert_eq!(p.feed("Installing x/0 Installing 0/0"), Some(0.0));
    }

    #[test]
    fn sizes_and_info() {
        assert_eq!(parse_size("9.8\u{a0}MB"), Some(9_800_000));
        assert_eq!(parse_size("1.1 GB"), Some(1_100_000_000));
        assert_eq!(parse_size("512 bytes"), Some(512));
        assert_eq!(parse_size("much"), None);
        let info = "  ID: org.x.Y\n Download Size: 9.8 MB\n  Runtime: a/b/c\n";
        assert_eq!(info_value(info, "Download Size"), Some("9.8 MB"));
        assert_eq!(info_value(info, "Sdk"), None);
    }

    #[test]
    fn permissions_name_what_matters_the_farthest_first() {
        let list = |m: &str| -> Vec<(String, bool)> {
            permissions(m)
                .into_iter()
                .map(|p| (p.label, p.far))
                .collect()
        };
        let own = |l: &[(&str, bool)]| -> Vec<(String, bool)> {
            l.iter().map(|(a, b)| (a.to_string(), *b)).collect()
        };
        niwoe_i18n::with_language(niwoe_i18n::Language::English, || {
            assert_eq!(
                list("[Application]\nname=x\n[Context]\nshared=network;ipc;\nsockets=wayland;fallback-x11;pulseaudio;\ndevices=dri;\nfilesystems=xdg-music:ro;xdg-run/pipewire-0;home;!host;\n"),
                own(&[
                    ("All files in your personal folder", true),
                    ("Internet and network", false),
                    ("Sound and microphone", false),
                    ("Music folder (read only)", false),
                ])
            );
            assert_eq!(
                list("[Context]\nfilesystems=host:ro;/media;xdg-download/x\n[Session Bus Policy]\norg.freedesktop.Flatpak=talk\norg.x=own\n"),
                own(&[
                    ("Run programs outside its sandbox", true),
                    ("All files, in your folder and in the system (read only)", false),
                    ("Files in /media", false),
                    ("Downloads folder/x", false),
                ])
            );
            assert!(list("[Context]\nsockets=wayland;\n").is_empty());
        });
    }
}
