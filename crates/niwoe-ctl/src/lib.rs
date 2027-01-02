//! Commands for the running shell, sent over `$XDG_RUNTIME_DIR/niwoe/shell.sock`.
//!
//! niri key bindings start `niwoe-ctl`, which sends one line per connection,
//! such as `volume +5`, and reads one line back: `ok` or `error <text>`.

use niwoe_i18n::{mark, t, tr};
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::Duration;

pub mod backlight;
pub mod screenshot;

/// Longest command line the shell reads.
pub const MAX_LINE: usize = 128;

/// The help text in the current language.
pub fn usage() -> &'static str {
    match niwoe_i18n::current() {
        niwoe_i18n::Language::German => USAGE_DE,
        niwoe_i18n::Language::English => USAGE_EN,
    }
}

const USAGE_DE: &str = "\
Aufruf: niwoe-ctl BEFEHL

  hub toggle               Hub öffnen oder schließen
  search toggle            Suche in der Bildschirmmitte öffnen oder schließen
  clipboard toggle         Verlauf der Zwischenablage öffnen oder schließen
  quick-settings toggle    Schnelleinstellungen öffnen oder schließen
  settings open            Einstellungen öffnen
  notifications toggle     Benachrichtigungen öffnen oder schließen
  volume +N | -N | mute    Lautstärke in Prozentpunkten ändern, Ton aus/an
  brightness +N | -N       Helligkeit des eingebauten Bildschirms ändern
  lock                     Bildschirm sperren
  window minimize          Aktives Fenster minimieren
  launch terminal | browser | files
                           Standardprogramm starten
  wallpaper reload         Hintergrundbild neu aus den Einstellungen lesen
  store open               Store öffnen
  store search WÖRTER      Store öffnen und nach WÖRTER suchen
  store program PAKET      Store mit dem Programm PAKET öffnen
  screenshot [area | screen | window]
                           Bildschirmfoto-Werkzeug öffnen (Bereich, Bildschirm,
                           Fenster); beendet eine laufende Aufnahme";

const USAGE_EN: &str = "\
Usage: niwoe-ctl COMMAND

  hub toggle               open or close the Hub
  search toggle            open or close the search in the middle of the screen
  clipboard toggle         open or close the clipboard history
  quick-settings toggle    open or close the quick settings
  settings open            open the settings
  notifications toggle     open or close the notifications
  volume +N | -N | mute    change the volume by percent, sound off/on
  brightness +N | -N       change how bright the built-in screen is
  lock                     lock the screen
  window minimize          minimize the active window
  launch terminal | browser | files
                           start the default app
  wallpaper reload         read the wallpaper from the settings again
  store open               open the store
  store search WORDS       open the store and search for WORDS
  store program PACKAGE    open the store with the app PACKAGE
  screenshot [area | screen | window]
                           open the screenshot tool (area, screen, window);
                           ends a running recording";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    HubToggle,
    /// The search in the middle of the screen.
    SearchToggle,
    ClipboardToggle,
    QuickSettingsToggle,
    SettingsOpen,
    NotificationsToggle,
    Volume(VolumeChange),
    /// `niwoe-ctl` set the built-in screen to so many percent; show it.
    BrightnessIs(u8),
    Lock,
    WindowMinimize,
    Launch(LaunchTarget),
    Screenshot(screenshot::Start),
    /// Another program set a wallpaper in config.toml.
    WallpaperReload,
    StoreOpen,
    /// The store with a search (the file dialog's "Im Store
    /// weitersuchen") or with one program.
    StoreSearch(String),
    StoreProgram(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VolumeChange {
    Up(u8),
    Down(u8),
    Mute,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchTarget {
    Terminal,
    Browser,
    Files,
}

impl Command {
    /// Parse the words after `niwoe-ctl`, or one received line.
    pub fn parse<'a>(words: impl IntoIterator<Item = &'a str>) -> Result<Self, String> {
        let words: Vec<&str> = words.into_iter().collect();
        let command = match words.as_slice() {
            ["hub", "toggle"] => Self::HubToggle,
            ["search", "toggle"] => Self::SearchToggle,
            ["clipboard", "toggle"] => Self::ClipboardToggle,
            ["quick-settings", "toggle"] => Self::QuickSettingsToggle,
            ["settings", "open"] => Self::SettingsOpen,
            ["notifications", "toggle"] => Self::NotificationsToggle,
            ["volume", "mute"] => Self::Volume(VolumeChange::Mute),
            ["volume", step] => Self::Volume(parse_step(step)?),
            ["brightness", "is", percent] => Self::BrightnessIs(parse_percent(percent)?),
            ["lock"] => Self::Lock,
            ["window", "minimize"] => Self::WindowMinimize,
            ["launch", "terminal"] => Self::Launch(LaunchTarget::Terminal),
            ["launch", "browser"] => Self::Launch(LaunchTarget::Browser),
            ["launch", "files"] => Self::Launch(LaunchTarget::Files),
            ["wallpaper", "reload"] => Self::WallpaperReload,
            ["store", "open"] => Self::StoreOpen,
            ["store", "program", package] if valid_package(package) => {
                Self::StoreProgram((*package).to_owned())
            }
            ["store", "search", query @ ..] if !query.is_empty() => {
                Self::StoreSearch(query.join(" "))
            }
            ["screenshot"] => Self::Screenshot(screenshot::Start::Area),
            ["screenshot", what] => {
                Self::Screenshot(screenshot::Start::parse(what).ok_or_else(|| {
                    t!(
                        "Screenshot: area, screen or window, not “{word}”",
                        word = what
                    )
                })?)
            }
            _ => return Err(t!("Unknown command: {command}", command = words.join(" "))),
        };
        Ok(command)
    }

    /// The line sent to the shell, without the newline.
    pub fn line(&self) -> String {
        match self {
            Self::HubToggle => "hub toggle".into(),
            Self::SearchToggle => "search toggle".into(),
            Self::ClipboardToggle => "clipboard toggle".into(),
            Self::QuickSettingsToggle => "quick-settings toggle".into(),
            Self::SettingsOpen => "settings open".into(),
            Self::NotificationsToggle => "notifications toggle".into(),
            Self::Volume(VolumeChange::Up(n)) => format!("volume +{n}"),
            Self::Volume(VolumeChange::Down(n)) => format!("volume -{n}"),
            Self::Volume(VolumeChange::Mute) => "volume mute".into(),
            Self::BrightnessIs(percent) => format!("brightness is {percent}"),
            Self::Lock => "lock".into(),
            Self::WindowMinimize => "window minimize".into(),
            Self::Launch(LaunchTarget::Terminal) => "launch terminal".into(),
            Self::Launch(LaunchTarget::Browser) => "launch browser".into(),
            Self::Launch(LaunchTarget::Files) => "launch files".into(),
            Self::Screenshot(what) => format!("screenshot {}", what.word()),
            Self::WallpaperReload => "wallpaper reload".into(),
            Self::StoreOpen => "store open".into(),
            Self::StoreSearch(query) => format!("store search {query}"),
            Self::StoreProgram(package) => format!("store program {package}"),
        }
    }
}

/// A package name as pacman writes them: letters, digits and `@-_.+`.
fn valid_package(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 96
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "@-_.+".contains(c))
}

fn parse_step(step: &str) -> Result<VolumeChange, String> {
    match signed(step) {
        Some((true, amount)) => Ok(VolumeChange::Up(amount)),
        Some((false, amount)) => Ok(VolumeChange::Down(amount)),
        None => Err(t!("Volume takes +N, -N or mute, not “{word}”", word = step)),
    }
}

/// `+5` or `-5`, from 1 to 100; whether it goes up, and by how much.
fn signed(step: &str) -> Option<(bool, u8)> {
    let (up, digits) = match step.split_at_checked(1)? {
        ("+", digits) => (true, digits),
        ("-", digits) => (false, digits),
        _ => return None,
    };
    let amount = digits.parse().ok()?;
    (1..=100).contains(&amount).then_some((up, amount))
}

fn parse_percent(word: &str) -> Result<u8, String> {
    let percent = word.parse().ok().filter(|percent| *percent <= 100);
    percent.ok_or_else(|| t!("Unknown command: {command}", command = word))
}

/// The change `niwoe-ctl brightness +10` asks for. It is done by
/// `niwoe-ctl` itself, see [`backlight`]; `None` for any other command.
pub fn brightness_step(words: &[String]) -> Option<Result<backlight::Step, String>> {
    let [command, step] = words else {
        return None;
    };
    (command == "brightness").then(|| match signed(step) {
        Some((true, by)) => Ok(backlight::Step::Up(by)),
        Some((false, by)) => Ok(backlight::Step::Down(by)),
        None => Err(t!("Brightness takes +N or -N, not “{word}”", word = step)),
    })
}

/// How the error of [`send`] starts when no shell listens.
pub const NOT_REACHABLE: &str = mark!("Shell not reachable");

/// `$XDG_RUNTIME_DIR/niwoe/shell.sock`; `None` without an absolute runtime dir.
pub fn socket_path() -> Option<PathBuf> {
    let runtime = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?);
    runtime
        .is_absolute()
        .then(|| runtime.join("niwoe").join("shell.sock"))
}

/// Send one command and wait briefly for the shell's answer.
pub fn send(command: &Command) -> Result<(), String> {
    let path = socket_path().ok_or(t!("XDG_RUNTIME_DIR is not set"))?;
    let mut stream = UnixStream::connect(&path)
        .map_err(|e| format!("{} ({}): {e}", tr(NOT_REACHABLE), path.display()))?;
    let timeout = Some(Duration::from_secs(2));
    stream
        .set_read_timeout(timeout)
        .map_err(|e| e.to_string())?;
    stream
        .set_write_timeout(timeout)
        .map_err(|e| e.to_string())?;
    stream
        .write_all(format!("{}\n", command.line()).as_bytes())
        .map_err(|e| e.to_string())?;
    let mut reply = String::new();
    stream
        .take(MAX_LINE as u64)
        .read_to_string(&mut reply)
        .map_err(|e| t!("No answer from the shell: {error}", error = e))?;
    parse_reply(&reply)
}

/// The shell's answer line: `ok` or `error <text>`.
pub fn parse_reply(reply: &str) -> Result<(), String> {
    match reply.trim_end() {
        "ok" => Ok(()),
        other => Err(other
            .strip_prefix("error ")
            .unwrap_or(t!("Unexpected answer from the shell"))
            .to_string()),
    }
}

/// The answer line for a result, with the newline.
pub fn reply_line(result: &Result<(), String>) -> String {
    match result {
        Ok(()) => "ok\n".into(),
        Err(error) => format!("error {}\n", error.replace('\n', " ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn store_lines_carry_a_query_or_a_package() {
        let search = Command::parse("store search Programme für PDF".split(' ')).unwrap();
        assert_eq!(search, Command::StoreSearch("Programme für PDF".into()));
        assert_eq!(Command::parse(search.line().split(' ')), Ok(search));
        let program = Command::parse(["store", "program", "xarchiver"]).unwrap();
        assert_eq!(program.line(), "store program xarchiver");
        assert!(Command::parse(["store", "program", "a;b"]).is_err());
        assert!(Command::parse(["store", "search"]).is_err());
    }

    #[test]
    fn every_command_survives_its_own_line() {
        let all = [
            Command::HubToggle,
            Command::ClipboardToggle,
            Command::QuickSettingsToggle,
            Command::SettingsOpen,
            Command::NotificationsToggle,
            Command::Volume(VolumeChange::Up(5)),
            Command::Volume(VolumeChange::Down(100)),
            Command::Volume(VolumeChange::Mute),
            Command::BrightnessIs(45),
            Command::Lock,
            Command::WallpaperReload,
            Command::Launch(LaunchTarget::Terminal),
            Command::Launch(LaunchTarget::Browser),
            Command::Launch(LaunchTarget::Files),
            Command::Screenshot(screenshot::Start::Area),
            Command::Screenshot(screenshot::Start::Screen),
            Command::Screenshot(screenshot::Start::Window),
        ];
        for command in all {
            assert_eq!(
                Command::parse(command.line().split_whitespace()),
                Ok(command)
            );
        }
    }

    #[test]
    fn bad_input_is_rejected() {
        for line in [
            "",
            "hub",
            "hub open now",
            "volume 5",
            "volume +0",
            "volume +101",
            "volume -x",
            "volume +5 extra",
            "brightness +10",
            "brightness is 101",
            "launch editor",
            "screenshot region",
            "screenshot area now",
        ] {
            assert!(Command::parse(line.split_whitespace()).is_err(), "{line}");
        }
    }

    #[test]
    fn brightness_goes_up_and_down_by_percent() {
        use backlight::Step;
        let asked = |line: &str| {
            let words: Vec<String> = line.split(' ').map(str::to_owned).collect();
            brightness_step(&words)
        };
        assert_eq!(asked("brightness +10"), Some(Ok(Step::Up(10))));
        assert_eq!(asked("brightness -5"), Some(Ok(Step::Down(5))));
        assert!(asked("brightness 50").is_some_and(|step| step.is_err()));
        assert!(asked("brightness -0").is_some_and(|step| step.is_err()));
        assert_eq!(asked("volume +5"), None);
        assert_eq!(asked("brightness is 50"), None);
    }

    #[test]
    fn replies_round_trip() {
        assert_eq!(parse_reply(&reply_line(&Ok(()))), Ok(()));
        let error = Err("Kein\nAudioausgang".to_string());
        assert_eq!(
            parse_reply(&reply_line(&error)),
            Err("Kein Audioausgang".into())
        );
        assert!(parse_reply("").is_err());
    }
}
