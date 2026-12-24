//! What the login is told at start: the command line, a few environment
//! variables and the system-wide NIWOE configuration.
//!
//! The login shows the system's look, not a user's: the mode
//! (`[general] theme`) and the wallpaper (`[wallpaper]`) come from
//! `/etc/niwoe/config.toml`; without it the dark mode and the theme's own
//! picture. A user's `~/.config/niwoe` is never read here.

use std::path::{Path, PathBuf};

use niwoe_config::WallpaperMode;

/// The system-wide configuration file.
pub const SYSTEM_CONFIG: &str = "/etc/niwoe/config.toml";

/// The session greetd starts after a successful login.
pub const DEFAULT_SESSION: &str = "niwoe-session";

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    /// Development and screenshots: no greetd, no real login, no power
    /// actions.
    pub preview: bool,
    /// The move from the boot picture to the login.
    pub transition: bool,
    /// The session command as argv.
    pub session: Vec<String>,
    pub config: PathBuf,
}

/// What the command line asked for, or why it is wrong.
#[derive(Debug, Clone, PartialEq)]
pub enum Parsed {
    Run(Settings),
    /// Write niri's base colour for the next login (`niri_look`) and end.
    NiriLook(Settings),
    Help,
    Wrong(String),
}

pub const USAGE: &str = "\
niwoe-greeter: the NIWOE login for greetd

  niwoe-greeter [--preview] [--no-transition] [--session COMMAND]
  niwoe-greeter --niri-look

  --preview         without greetd, for development: nobody is logged in,
                    nothing is restarted or switched off; Esc ends it
  --no-transition   show the login at once, without the move from the boot
                    picture (also NIWOE_GREETER_TRANSITION=0)
  --session CMD     the session started after the login (also
                    NIWOE_GREETER_SESSION; default: niwoe-session)
  --niri-look       write the base colour of the login's niri (look.kdl
                    beside last-user) and end; run before niri starts

greetd's socket comes from GREETD_SOCK. The look comes from
/etc/niwoe/config.toml (NIWOE_GREETER_CONFIG for another file).";

/// Read the arguments (without the program name) and the environment
/// through `env`.
pub fn parse(
    args: impl IntoIterator<Item = String>,
    env: impl Fn(&str) -> Option<String>,
) -> Parsed {
    let mut settings = Settings {
        preview: false,
        transition: env("NIWOE_GREETER_TRANSITION").is_none_or(|v| v.trim() != "0"),
        session: split(&env("NIWOE_GREETER_SESSION").unwrap_or_default()),
        config: env("NIWOE_GREETER_CONFIG")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| PathBuf::from(SYSTEM_CONFIG)),
    };
    let mut args = args.into_iter();
    let mut niri_look = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--preview" => settings.preview = true,
            "--niri-look" => niri_look = true,
            "--no-transition" => settings.transition = false,
            "--session" => match args.next() {
                Some(cmd) if !split(&cmd).is_empty() => settings.session = split(&cmd),
                _ => return Parsed::Wrong("--session needs a command".into()),
            },
            "-h" | "--help" => return Parsed::Help,
            other => return Parsed::Wrong(format!("unknown argument {other:?}")),
        }
    }
    if settings.session.is_empty() {
        settings.session = vec![DEFAULT_SESSION.to_string()];
    }
    if niri_look {
        return Parsed::NiriLook(settings);
    }
    Parsed::Run(settings)
}

/// A command line split at blanks; greetd takes argv.
fn split(cmd: &str) -> Vec<String> {
    cmd.split_whitespace().map(str::to_string).collect()
}

/// The system's look: mode (theme name) and wallpaper.
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    pub theme: String,
    pub wallpaper: Option<String>,
    pub mode: WallpaperMode,
    /// Square corners: the system's layout is a compact one.
    pub square: bool,
}

impl Look {
    pub fn load(path: &Path) -> Look {
        let mut config = niwoe_config::NiwoeConfig::default();
        if let Err(error) = config.reload_from_path(path) {
            tracing::warn!(?path, %error, "system config unreadable; using defaults");
            config = niwoe_config::NiwoeConfig::default();
        }
        let theme = config.general.theme.trim();
        let wallpaper = config.wallpaper.unwrap_or_default();
        Look {
            theme: if theme.is_empty() { "dark" } else { theme }.to_string(),
            wallpaper: Some(wallpaper.path).filter(|p| !p.trim().is_empty()),
            mode: wallpaper.mode,
            square: config.general.layout.is_compact(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn run(list: &[&str], env: &[(&str, &str)]) -> Parsed {
        let env: Vec<(String, String)> = env
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        parse(args(list), |key| {
            env.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone())
        })
    }

    #[test]
    fn defaults_start_niwoe_session_with_the_transition() {
        let Parsed::Run(s) = run(&[], &[]) else {
            panic!()
        };
        assert!(!s.preview && s.transition);
        assert_eq!(s.session, ["niwoe-session"]);
        assert_eq!(s.config, PathBuf::from(SYSTEM_CONFIG));
    }

    #[test]
    fn arguments_and_environment_change_them() {
        let Parsed::Run(s) = run(
            &["--preview", "--session", "dbus-run-session niri --session"],
            &[
                ("NIWOE_GREETER_TRANSITION", "0"),
                ("NIWOE_GREETER_CONFIG", "rel"),
            ],
        ) else {
            panic!()
        };
        assert!(s.preview && !s.transition);
        assert_eq!(s.session, ["dbus-run-session", "niri", "--session"]);
        // A relative path is not trusted.
        assert_eq!(s.config, PathBuf::from(SYSTEM_CONFIG));
        assert_eq!(run(&["--help"], &[]), Parsed::Help);
        assert!(matches!(run(&["--niri-look"], &[]), Parsed::NiriLook(_)));
        assert!(matches!(run(&["--session"], &[]), Parsed::Wrong(_)));
        assert!(matches!(run(&["--bogus"], &[]), Parsed::Wrong(_)));
    }

    #[test]
    fn a_missing_system_config_means_the_dark_default() {
        let look = Look::load(Path::new("/nonexistent/niwoe/config.toml"));
        assert_eq!(look.theme, "dark");
        assert_eq!(look.wallpaper, None);
        assert!(!look.square);
    }

    #[test]
    fn the_system_config_sets_mode_and_picture() {
        let path =
            std::env::temp_dir().join(format!("niwoe-greeter-look-{}.toml", std::process::id()));
        std::fs::write(
            &path,
            "[general]\ntheme = \"light\"\nlayout = \"compact\"\n[wallpaper]\npath = \"/usr/share/wallpapers/niwoe/a.png\"\nmode = \"fill\"\n",
        )
        .unwrap();
        let look = Look::load(&path);
        let _ = std::fs::remove_file(&path);
        assert_eq!(look.theme, "light");
        assert!(look.square);
        assert_eq!(
            look.wallpaper.as_deref(),
            Some("/usr/share/wallpapers/niwoe/a.png")
        );
    }
}
