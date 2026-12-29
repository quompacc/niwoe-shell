//! The key bindings niri runs with, as the Hub shows them: a German title,
//! the keys as caps in German, and a group. Read from niri's configuration
//! (`niwoe_niri::binds`) when the page or the Hub opens and again after
//! niri reloads it; nothing is polled. Display only: NIWOE never writes
//! bindings.
use niwoe_i18n::{mark, t, tr};
use niwoe_niri::binds::{Bind, ReadError, Title};

mod own;

/// One binding as shown.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Shortcut {
    pub title: String,
    /// The caps, in German, modifiers first.
    pub keys: Vec<String>,
    pub group: Group,
    /// The key in a stable form; the Hub's results point at it.
    pub id: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Group {
    HubAndBar,
    Windows,
    Workspaces,
    Programs,
    System,
}

impl Group {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Group::HubAndBar => t!("Hub and panel"),
            Group::Windows => t!("Windows"),
            Group::Workspaces => t!("Workspaces"),
            Group::Programs => t!("Apps"),
            Group::System => t!("System"),
        }
    }
}

/// What the page has to show.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) enum ShortcutList {
    /// Not read yet, or being read.
    #[default]
    Unread,
    Ready(Vec<Shortcut>),
    /// The configuration could not be read; a short German reason.
    Failed(String),
}

impl ShortcutList {
    pub(crate) fn shown(&self) -> &[Shortcut] {
        match self {
            ShortcutList::Ready(list) => list,
            _ => &[],
        }
    }
}

/// Ask NIWOE's own compositor, or read niri's configuration. Blocking file I/O: runs on a worker.
pub(crate) fn load() -> ShortcutList {
    if crate::session_env::on_niwoe() {
        return own::load();
    }
    match niwoe_niri::binds::read() {
        Ok(binds) => ShortcutList::Ready(from_binds(&binds)),
        Err(error) => {
            tracing::warn!(%error, "shortcuts: niri configuration not readable");
            ShortcutList::Failed(reason(&error))
        }
    }
}

fn reason(error: &ReadError) -> String {
    let name = |path: &std::path::Path| {
        path.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string())
    };
    match error {
        ReadError::Missing(path) => t!("{file} is missing.", file = name(path)),
        ReadError::Unreadable(path, _) => t!("{file} is not readable.", file = name(path)),
        ReadError::Syntax(path, e) => t!(
            "{file} has an error (line {line}).",
            file = name(path),
            line = e.line
        ),
        ReadError::Includes(path, _) => {
            t!("The includes in {file} have an error.", file = name(path))
        }
    }
}

/// The shown bindings, grouped in the page's order; hidden ones
/// (`hotkey-overlay-title=null`) are left out.
pub(crate) fn from_binds(binds: &[Bind]) -> Vec<Shortcut> {
    let mut list: Vec<Shortcut> = binds
        .iter()
        .filter_map(|bind| {
            let title = match &bind.title {
                Title::Hidden => return None,
                Title::Text(text) if !plain(text).trim().is_empty() => localized(plain(text)),
                _ => describe(bind),
            };
            let (mods, trigger) = niwoe_niri::binds::key_identity(&bind.key);
            Some(Shortcut {
                title,
                keys: key_labels(&bind.key),
                group: group(bind),
                id: format!("{mods}+{trigger}"),
            })
        })
        .collect();
    list.sort_by_key(|s| s.group);
    list
}

/// A title of NIWOE's own niri configuration, which is German, in the
/// current language. A title the user wrote stays as it is.
fn localized(title: String) -> String {
    if niwoe_i18n::current() == niwoe_i18n::Language::German {
        return title;
    }
    let digits = title.trim_start_matches(|c: char| !c.is_ascii_digit());
    if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
        let start = &title[..title.len() - digits.len()];
        if let Some(text) = niwoe_i18n::from_german(&format!("{start}{{number}}")) {
            return niwoe_i18n::fill(text, &[("number", &digits)]);
        }
    }
    let whole = niwoe_i18n::from_german(&title).map(str::to_string);
    whole
        .or_else(|| {
            let (text, note) = title.split_once(" (")?;
            let text = niwoe_i18n::from_german(text)?;
            let note = niwoe_i18n::from_german(note.strip_suffix(')')?)?;
            Some(format!("{text} ({note})"))
        })
        .unwrap_or(title)
}

/// Titles only the shipped configuration has; `localized` looks them up.
const _: [&str; 7] = [
    mark!("mouse wheel"),
    mark!("fallback"),
    mark!("emergency exit"),
    mark!("Screenshot with niri"),
    mark!("Microphone off or on"),
    mark!("Play or pause"),
    mark!("Stop playback"),
];

/// A title without Pango markup (niri allows it in titles).
fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_tag = false;
    for c in text.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            c if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// The caps of a key: modifiers in a fixed order, then the key.
pub(crate) fn key_labels(key: &str) -> Vec<String> {
    let mut parts: Vec<&str> = key.split('+').map(str::trim).collect();
    let trigger = parts.pop().unwrap_or_default();
    let order: [(&[&str], &str); 6] = [
        (&["mod", "super", "win"], "Super"),
        (&["ctrl", "control"], t!("Ctrl")),
        (&["alt"], "Alt"),
        (&["iso_level3_shift", "mod5"], "AltGr"),
        (&["iso_level5_shift", "mod3"], t!("Level 5")),
        (&["shift"], t!("Shift")),
    ];
    let mut keys: Vec<String> = Vec::new();
    for (names, label) in order {
        if parts
            .iter()
            .any(|p| names.contains(&p.to_ascii_lowercase().as_str()))
            && !keys.iter().any(|k| k == label)
        {
            keys.push(label.into());
        }
    }
    keys.push(trigger_label(trigger));
    keys
}

fn trigger_label(key: &str) -> String {
    let lower = key.to_ascii_lowercase();
    let named = match lower.as_str() {
        "return" | "kp_enter" => "Enter",
        "space" => t!("Space"),
        "left" => "←",
        "right" => "→",
        "up" => "↑",
        "down" => "↓",
        "page_up" | "prior" => t!("Page ↑"),
        "page_down" | "next" => t!("Page ↓"),
        "home" => t!("Home"),
        "end" => t!("End"),
        "escape" => "Esc",
        "tab" => "Tab",
        "backspace" => t!("Backspace"),
        "delete" => t!("Del"),
        "insert" => t!("Ins"),
        "print" => t!("Print"),
        "comma" => ",",
        "period" => ".",
        "minus" => "-",
        "plus" => "+",
        "equal" => "=",
        "slash" => "/",
        "backslash" => "\\",
        "semicolon" => ";",
        "apostrophe" => "'",
        "grave" => "`",
        "bracketleft" => "[",
        "bracketright" => "]",
        "xf86audioraisevolume" => t!("Volume up"),
        "xf86audiolowervolume" => t!("Volume down"),
        "xf86audiomute" => t!("Mute"),
        "xf86audiomicmute" => t!("Mute microphone"),
        "xf86monbrightnessup" => t!("Brighter"),
        "xf86monbrightnessdown" => t!("Dimmer"),
        "xf86audioplay" => t!("Play"),
        "xf86audiopause" => t!("Pause"),
        "xf86audiostop" => t!("Stop"),
        "xf86audioprev" => t!("Previous track"),
        "xf86audionext" => t!("Next track"),
        "mouseleft" => t!("Left mouse button"),
        "mouseright" => t!("Right mouse button"),
        "mousemiddle" => t!("Middle mouse button"),
        "mouseback" => t!("Back mouse button"),
        "mouseforward" => t!("Forward mouse button"),
        "wheelscrollup" => t!("Mouse wheel ↑"),
        "wheelscrolldown" => t!("Mouse wheel ↓"),
        "wheelscrollleft" => t!("Mouse wheel ←"),
        "wheelscrollright" => t!("Mouse wheel →"),
        "touchpadscrollup" => "Touchpad ↑",
        "touchpadscrolldown" => "Touchpad ↓",
        "touchpadscrollleft" => "Touchpad ←",
        "touchpadscrollright" => "Touchpad →",
        _ => "",
    };
    if !named.is_empty() {
        return named.into();
    }
    if let Some(rest) = key.strip_prefix("XF86") {
        return rest.to_string();
    }
    if key.chars().count() == 1 || is_function_key(&lower) {
        return key.to_uppercase();
    }
    let mut chars = key.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

fn is_function_key(key: &str) -> bool {
    key.strip_prefix('f')
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// The program a `spawn` or `spawn-sh` starts, without its folder.
fn program(bind: &Bind) -> &str {
    let first = bind.args.first().map(String::as_str).unwrap_or_default();
    let command = if bind.action == "spawn-sh" {
        first.split_whitespace().next().unwrap_or_default()
    } else {
        first
    };
    command.rsplit('/').next().unwrap_or(command)
}

/// Tools of the system rather than programs to work with.
const SYSTEM_TOOLS: &[&str] = &[
    "wpctl",
    "pactl",
    "amixer",
    "playerctl",
    "brightnessctl",
    "light",
    "loginctl",
    "systemctl",
];

pub(crate) fn group(bind: &Bind) -> Group {
    let action = bind.action.as_str();
    if action == "spawn" || action == "spawn-sh" {
        let program = program(bind);
        return match (program, bind.args.get(1).map(String::as_str)) {
            ("niwoe-ctl", Some("launch")) => Group::Programs,
            ("niwoe-ctl", Some("window")) => Group::Windows,
            (
                "niwoe-ctl",
                Some(
                    "hub" | "search" | "clipboard" | "quick-settings" | "settings"
                    | "notifications",
                ),
            ) => Group::HubAndBar,
            (p, _) if p.starts_with("niwoe-") || SYSTEM_TOOLS.contains(&p) => Group::System,
            _ => Group::Programs,
        };
    }
    if action.contains("workspace")
        || action.contains("overview")
        || action.starts_with("focus-monitor")
    {
        Group::Workspaces
    } else if action.contains("window") || action.contains("column") {
        Group::Windows
    } else {
        Group::System
    }
}

/// A title from the action, for bindings without their own.
pub(crate) fn describe(bind: &Bind) -> String {
    let arg = bind.args.first().map(String::as_str).unwrap_or_default();
    match bind.action.as_str() {
        "spawn" | "spawn-sh" => return describe_spawn(bind),
        "focus-workspace" => return t!("Go to workspace {number}", number = arg),
        "move-column-to-workspace" | "move-window-to-workspace" => {
            return t!("Move window to workspace {number}", number = arg)
        }
        "set-column-width" | "set-window-width" => {
            return match arg.chars().next() {
                Some('-') => t!("Make window narrower").into(),
                Some('+') => t!("Make window wider").into(),
                _ => t!("Window width {size}", size = arg),
            }
        }
        "set-window-height" => {
            return match arg.chars().next() {
                Some('-') => t!("Make window shorter").into(),
                Some('+') => t!("Make window taller").into(),
                _ => t!("Window height {size}", size = arg),
            }
        }
        "next-window" | "previous-window" => {
            let same = bind
                .props
                .iter()
                .any(|(n, v)| n == "filter" && v == "app-id");
            let title = match (bind.action == "next-window", same) {
                (true, true) => t!("Switch to the app's next window"),
                (false, true) => t!("Switch to the app's previous window"),
                (true, false) => t!("Switch to the next window"),
                (false, false) => t!("Switch to the previous window"),
            };
            return title.into();
        }
        _ => {}
    }
    match ACTIONS.iter().find(|(name, _)| *name == bind.action) {
        Some((_, title)) => tr(title).into(),
        None => readable(&bind.action),
    }
}

fn describe_spawn(bind: &Bind) -> String {
    let args: Vec<&str> = bind.args.iter().map(String::as_str).collect();
    if program(bind) == "niwoe-ctl" && bind.action == "spawn" {
        let title = match args.get(1..).unwrap_or_default() {
            ["hub", ..] => Some(t!("Open or close the Hub")),
            ["search", ..] => Some(t!("Open or close the search")),
            ["quick-settings", ..] => Some(t!("Open or close the side panel")),
            ["settings", ..] => Some(t!("Open settings")),
            ["window", ..] => Some(t!("Minimize window (compact layout)")),
            ["notifications", ..] => Some(t!("Open or close notifications")),
            ["lock", ..] => Some(t!("Lock screen")),
            ["launch", "terminal", ..] => Some(t!("Open terminal")),
            ["launch", "browser", ..] => Some(t!("Open browser")),
            ["launch", "files", ..] => Some(t!("Open files")),
            ["volume", "mute", ..] => Some(t!("Sound off or on")),
            ["volume", v, ..] if v.starts_with('-') => Some(t!("Volume down")),
            ["volume", ..] => Some(t!("Volume up")),
            ["screenshot", "screen", ..] => Some(t!("Screenshot of the screen")),
            ["screenshot", "window", ..] => Some(t!("Screenshot of a window")),
            ["screenshot", ..] => Some(t!("Take a screenshot or recording")),
            _ => None,
        };
        if let Some(title) = title {
            return title.into();
        }
    }
    let name = program(bind);
    if name.is_empty() {
        t!("Run command").into()
    } else {
        t!("Start {name}", name = name)
    }
}

/// `focus-column-right-or-first` → "Focus column right or first".
fn readable(action: &str) -> String {
    let text = action.replace('-', " ");
    let mut chars = text.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// Titles of niri's common actions without arguments.
const ACTIONS: &[(&str, &str)] = &[
    ("close-window", mark!("Close window")),
    ("fullscreen-window", mark!("Fullscreen")),
    (
        "toggle-windowed-fullscreen",
        mark!("Fullscreen inside the window"),
    ),
    ("maximize-column", mark!("Maximize window")),
    (
        "maximize-window-to-edges",
        mark!("Window to the screen edges"),
    ),
    ("center-column", mark!("Center window")),
    ("center-window", mark!("Center window")),
    ("center-visible-columns", mark!("Center visible windows")),
    ("focus-column-left", mark!("Focus window on the left")),
    ("focus-column-right", mark!("Focus window on the right")),
    (
        "focus-column-or-monitor-left",
        mark!("Focus window on the left"),
    ),
    (
        "focus-column-or-monitor-right",
        mark!("Focus window on the right"),
    ),
    ("focus-window-up", mark!("Focus window above")),
    ("focus-window-down", mark!("Focus window below")),
    ("focus-column-first", mark!("Focus first window")),
    ("focus-column-last", mark!("Focus last window")),
    (
        "focus-window-previous",
        mark!("Focus previously used window"),
    ),
    ("move-column-left", mark!("Move window left")),
    ("move-column-right", mark!("Move window right")),
    (
        "move-column-left-or-to-monitor-left",
        mark!("Move window left"),
    ),
    (
        "move-column-right-or-to-monitor-right",
        mark!("Move window right"),
    ),
    ("move-window-up", mark!("Move window up")),
    ("move-window-down", mark!("Move window down")),
    ("move-column-to-first", mark!("Move window to the start")),
    ("move-column-to-last", mark!("Move window to the end")),
    (
        "consume-window-into-column",
        mark!("Bring window into the column"),
    ),
    (
        "expel-window-from-column",
        mark!("Take window out of the column"),
    ),
    (
        "consume-or-expel-window-left",
        mark!("Move window left into a column"),
    ),
    (
        "consume-or-expel-window-right",
        mark!("Move window right into a column"),
    ),
    ("toggle-column-tabbed-display", mark!("Show column as tabs")),
    ("switch-preset-column-width", mark!("Switch window width")),
    ("switch-preset-window-width", mark!("Switch window width")),
    ("switch-preset-window-height", mark!("Switch window height")),
    ("reset-window-height", mark!("Reset window height")),
    (
        "expand-column-to-available-width",
        mark!("Expand window to the free width"),
    ),
    ("toggle-window-floating", mark!("Let window float")),
    (
        "switch-focus-between-floating-and-tiling",
        mark!("Switch between floating and tiled windows"),
    ),
    ("focus-workspace-up", mark!("Workspace above")),
    ("focus-workspace-down", mark!("Workspace below")),
    (
        "focus-workspace-previous",
        mark!("Previously used workspace"),
    ),
    (
        "move-column-to-workspace-up",
        mark!("Move window one workspace up"),
    ),
    (
        "move-column-to-workspace-down",
        mark!("Move window one workspace down"),
    ),
    (
        "move-window-to-workspace-up",
        mark!("Move window one workspace up"),
    ),
    (
        "move-window-to-workspace-down",
        mark!("Move window one workspace down"),
    ),
    ("move-workspace-up", mark!("Move workspace up")),
    ("move-workspace-down", mark!("Move workspace down")),
    (
        "move-workspace-to-monitor-left",
        mark!("Move workspace to the display on the left"),
    ),
    (
        "move-workspace-to-monitor-right",
        mark!("Move workspace to the display on the right"),
    ),
    (
        "move-workspace-to-monitor-up",
        mark!("Move workspace to the display above"),
    ),
    (
        "move-workspace-to-monitor-down",
        mark!("Move workspace to the display below"),
    ),
    ("toggle-overview", mark!("Open or close the overview")),
    ("open-overview", mark!("Open the overview")),
    ("close-overview", mark!("Close the overview")),
    ("focus-monitor-left", mark!("Focus display on the left")),
    ("focus-monitor-right", mark!("Focus display on the right")),
    ("focus-monitor-up", mark!("Focus display above")),
    ("focus-monitor-down", mark!("Focus display below")),
    ("focus-monitor-previous", mark!("Focus previous display")),
    ("focus-monitor-next", mark!("Focus next display")),
    (
        "move-column-to-monitor-left",
        mark!("Move window to the display on the left"),
    ),
    (
        "move-column-to-monitor-right",
        mark!("Move window to the display on the right"),
    ),
    (
        "move-column-to-monitor-up",
        mark!("Move window to the display above"),
    ),
    (
        "move-column-to-monitor-down",
        mark!("Move window to the display below"),
    ),
    (
        "move-window-to-monitor-left",
        mark!("Move window to the display on the left"),
    ),
    (
        "move-window-to-monitor-right",
        mark!("Move window to the display on the right"),
    ),
    (
        "move-window-to-monitor-up",
        mark!("Move window to the display above"),
    ),
    (
        "move-window-to-monitor-down",
        mark!("Move window to the display below"),
    ),
    ("screenshot", mark!("Screenshot of an area")),
    ("screenshot-screen", mark!("Screenshot of the screen")),
    ("screenshot-window", mark!("Screenshot of the window")),
    ("power-off-monitors", mark!("Turn displays off")),
    ("power-on-monitors", mark!("Turn displays on")),
    ("quit", mark!("End session")),
    ("suspend", mark!("Sleep")),
    (
        "toggle-keyboard-shortcuts-inhibit",
        mark!("Give shortcuts to the app or take them back"),
    ),
    ("show-hotkey-overlay", mark!("Show niri's shortcuts")),
    ("switch-layout", mark!("Switch keyboard layout")),
];

#[cfg(test)]
#[path = "shortcuts/tests.rs"]
pub(crate) mod tests;
