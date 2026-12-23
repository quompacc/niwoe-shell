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
        let (key, value) = (key.trim(), value.trim());
        if group == "Session Bus Policy" || group == "System Bus Policy" {
            if matches!(value, "talk" | "own") {
                // Each of the two starts any program for whoever asks.
                if ["org.freedesktop.Flatpak", "org.freedesktop.systemd1"]
                    .iter()
                    .any(|name| bus_name(key, name))
                {
                    add(true, t!("Run programs outside its sandbox").into());
                }
                if bus_name(key, "org.freedesktop.secrets") {
                    add(false, t!("Passwords saved by programs").into());
                }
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
                ("sockets", "ssh-auth") => {
                    add(true, t!("Sign in elsewhere with your SSH keys").into())
                }
                ("sockets", "gpg-agent") => add(true, t!("Your GPG keys").into()),
                ("devices", "all") => add(true, t!("All devices, including the camera").into()),
                ("devices", "input") => add(false, t!("Game controllers and input devices").into()),
                ("devices", "usb") => add(false, t!("USB devices").into()),
                ("filesystems", path) => {
                    if let Some((far, label)) = files(path) {
                        add(far, label);
                    }
                }
                ("shared", "ipc")
                | ("sockets", "wayland" | "fallback-x11" | "inherit-wayland-socket")
                | ("devices", "dri" | "shm") => {}
                // Not known here: better said raw than kept quiet.
                ("shared" | "sockets" | "devices", _) => {
                    add(false, t!("Other access: {name}", name = clean(item, 40)));
                }
                _ => {}
            }
        }
    }
    out.sort_by_key(|p| !p.far);
    out
}

/// Whether a bus rule (`org.x.Y`, `org.x.*`, `*`) covers `name`.
fn bus_name(rule: &str, name: &str) -> bool {
    match rule.strip_suffix('*') {
        Some("") => true,
        Some(prefix) => format!("{name}.").starts_with(prefix),
        None => rule == name,
    }
}

/// A path in the personal folder that starts with a dot: settings, data and
/// keys of other programs. None for what a program only reads to look right.
fn hidden(path: &str, read_only: bool) -> Option<(bool, String)> {
    const LOOK: [&str; 5] = [
        "~/.config/kdeglobals",
        "~/.config/gtk-3.0",
        "~/.config/gtk-4.0",
        "~/.config/fontconfig",
        "~/.icons",
    ];
    // Whoever writes there runs in the next session, outside the sandbox, or
    // gives itself more access.
    const STARTS: [&str; 6] = [
        "~/.config/autostart",
        "~/.config/environment.d",
        "~/.config/niri",
        "~/.config/niwoe",
        "~/.local/share/applications",
        "~/.local/share/flatpak",
    ];
    let below = |folder: &str| {
        path.strip_prefix(folder)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    };
    if read_only && LOOK.into_iter().any(below) {
        return None;
    }
    let own_corner = ["~/.config/", "~/.local/share/", "~/.cache", "~/.var/app/"]
        .iter()
        .any(|folder| path.strip_prefix(folder).is_some_and(|rest| rest != "/"));
    let keys = below("~/.ssh") || below("~/.gnupg");
    let far = keys || (!read_only && (!own_corner || STARTS.into_iter().any(below)));
    Some((far, t!("Files in {path}", path = clean(path, 60))))
}

fn files(item: &str) -> Option<(bool, String)> {
    let (path, mode) = match item.rsplit_once(':') {
        Some((path, mode @ ("ro" | "rw" | "create"))) => (path, mode),
        _ => (item, "rw"),
    };
    let read_only = mode == "ro";
    let path = path.trim_end_matches('/');
    let mark = |what: String| {
        if read_only {
            t!("{what} (read only)", what = what)
        } else {
            what
        }
    };
    for (short, folder) in [
        ("xdg-config", "~/.config"),
        ("xdg-data", "~/.local/share"),
        ("xdg-cache", "~/.cache"),
        ("~/.", "~/."),
    ] {
        if let Some(rest) = path.strip_prefix(short) {
            let found = hidden(&format!("{folder}{rest}"), read_only);
            return found.map(|(far, what)| (far, mark(what)));
        }
    }
    let (far, what) = match path {
        "host" => (
            true,
            t!("All files, in your folder and in the system").to_string(),
        ),
        "home" | "~" => (true, t!("All files in your personal folder").to_string()),
        "" | "host-root" => (true, t!("Files of the system").to_string()),
        "host-os" | "host-etc" => (false, t!("Files of the system").to_string()),
        // Sound, mounted places and a chat program's status: every second
        // program names them, and they say nothing to a person.
        _ if [
            "pipewire-0",
            "gvfs",
            "gvfsd",
            "speech-dispatcher",
            "discord-ipc-0",
        ]
        .iter()
        .any(|socket| path.strip_prefix("xdg-run/") == Some(socket)) =>
        {
            return None;
        }
        "xdg-run" => (true, t!("Control other programs and services").to_string()),
        _ => {
            let (base, sub) = path.split_once('/').unwrap_or((path, ""));
            let base = match base {
                "xdg-desktop" => t!("Desktop folder"),
                "xdg-documents" => t!("Documents folder"),
                "xdg-download" => t!("Downloads folder"),
                "xdg-music" => t!("Music folder"),
                "xdg-pictures" => t!("Pictures folder"),
                "xdg-videos" => t!("Videos folder"),
                _ => return Some((false, t!("Files in {path}", path = clean(path, 60)))),
            };
            let sub = clean(sub, 40);
            let slash = if sub.is_empty() { "" } else { "/" };
            (false, format!("{base}{slash}{sub}"))
        }
    };
    Some((far && !read_only, mark(what)))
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
            assert!(
                list("[Context]\nfilesystems=xdg-config/kdeglobals:ro;xdg-run/gvfs\n").is_empty()
            );
            // Nothing of this may pass as "only its own data".
            for (far, access) in [
                (true, "[Context]\nfilesystems=xdg-config\n"),
                (true, "[Context]\nfilesystems=xdg-config/\n"),
                (true, "[Context]\nfilesystems = xdg-data:create ;\n"),
                (true, "[Context]\nfilesystems=xdg-config/niri\n"),
                (true, "[Context]\nfilesystems=~/.config/autostart/x\n"),
                (
                    true,
                    "[Context]\nfilesystems=xdg-data/flatpak/overrides:create\n",
                ),
                (true, "[Context]\nfilesystems=~/.ssh:ro\n"),
                (true, "[Context]\nfilesystems=~/.bashrc\n"),
                (true, "[Context]\nfilesystems=/\n"),
                (true, "[Context]\nfilesystems=host-root\n"),
                (false, "[Context]\nfilesystems=xdg-config/kdeglobals\n"),
                (false, "[Context]\nfilesystems=~/.mozilla:ro\n"),
                (false, "[Context]\nfilesystems=xdg-run/podman\n"),
                (true, "[Context]\nsockets=ssh-auth\n"),
                (false, "[Context]\ndevices=kvm\n"),
                (true, "[Session Bus Policy]\norg.freedesktop.*=talk\n"),
                (
                    true,
                    "[Session Bus Policy]\norg.freedesktop.Flatpak.*=talk\n",
                ),
                (
                    false,
                    "[Session Bus Policy]\norg.freedesktop.secrets=talk\n",
                ),
            ] {
                let found = list(access);
                assert!(!found.is_empty(), "{access}");
                assert_eq!(found[0].1, far, "{access}: {found:?}");
            }
        });
    }
}
