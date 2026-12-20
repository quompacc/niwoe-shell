//! The key bindings niri runs with, as the Hub shows them: a German title,
//! the keys as caps in German, and a group. Read from niri's configuration
//! (`niwoe_niri::binds`) when the page or the Hub opens and again after
//! niri reloads it; nothing is polled. Display only: NIWOE never writes
//! bindings.
use niwoe_niri::binds::{Bind, ReadError, Title};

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
            Group::HubAndBar => "Hub und Leiste",
            Group::Windows => "Fenster",
            Group::Workspaces => "Arbeitsbereiche",
            Group::Programs => "Programme",
            Group::System => "System",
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

/// Read niri's configuration. Blocking file I/O: runs on a worker.
pub(crate) fn load() -> ShortcutList {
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
        ReadError::Missing(path) => format!("{} fehlt.", name(path)),
        ReadError::Unreadable(path, _) => format!("{} ist nicht lesbar.", name(path)),
        ReadError::Syntax(path, e) => format!("{} ist fehlerhaft (Zeile {}).", name(path), e.line),
        ReadError::Includes(path, _) => {
            format!("Die Einbindungen in {} sind fehlerhaft.", name(path))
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
                Title::Text(text) if !plain(text).trim().is_empty() => plain(text),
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
    const ORDER: [(&[&str], &str); 6] = [
        (&["mod", "super", "win"], "Super"),
        (&["ctrl", "control"], "Strg"),
        (&["alt"], "Alt"),
        (&["iso_level3_shift", "mod5"], "AltGr"),
        (&["iso_level5_shift", "mod3"], "Ebene 5"),
        (&["shift"], "Umschalt"),
    ];
    let mut keys: Vec<String> = Vec::new();
    for (names, label) in ORDER {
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
        "space" => "Leertaste",
        "left" => "←",
        "right" => "→",
        "up" => "↑",
        "down" => "↓",
        "page_up" | "prior" => "Bild ↑",
        "page_down" | "next" => "Bild ↓",
        "home" => "Pos1",
        "end" => "Ende",
        "escape" => "Esc",
        "tab" => "Tab",
        "backspace" => "Rücktaste",
        "delete" => "Entf",
        "insert" => "Einfg",
        "print" => "Druck",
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
        "xf86audioraisevolume" => "Lauter",
        "xf86audiolowervolume" => "Leiser",
        "xf86audiomute" => "Stumm",
        "xf86audiomicmute" => "Mikrofon stumm",
        "xf86monbrightnessup" => "Heller",
        "xf86monbrightnessdown" => "Dunkler",
        "xf86audioplay" => "Wiedergabe",
        "xf86audiopause" => "Pause",
        "xf86audiostop" => "Stopp",
        "xf86audioprev" => "Voriger Titel",
        "xf86audionext" => "Nächster Titel",
        "mouseleft" => "Linke Maustaste",
        "mouseright" => "Rechte Maustaste",
        "mousemiddle" => "Mittlere Maustaste",
        "mouseback" => "Maustaste zurück",
        "mouseforward" => "Maustaste vor",
        "wheelscrollup" => "Mausrad ↑",
        "wheelscrolldown" => "Mausrad ↓",
        "wheelscrollleft" => "Mausrad ←",
        "wheelscrollright" => "Mausrad →",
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
            ("niwoe-ctl", Some("hub" | "quick-settings" | "settings" | "notifications")) => {
                Group::HubAndBar
            }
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

/// A German title from the action, for bindings without their own.
pub(crate) fn describe(bind: &Bind) -> String {
    let arg = bind.args.first().map(String::as_str).unwrap_or_default();
    match bind.action.as_str() {
        "spawn" | "spawn-sh" => return describe_spawn(bind),
        "focus-workspace" => return format!("Zu Arbeitsbereich {arg}"),
        "move-column-to-workspace" | "move-window-to-workspace" => {
            return format!("Fenster auf Arbeitsbereich {arg}")
        }
        "set-column-width" | "set-window-width" => {
            return match arg.chars().next() {
                Some('-') => "Fenster schmaler".into(),
                Some('+') => "Fenster breiter".into(),
                _ => format!("Fensterbreite {arg}"),
            }
        }
        "set-window-height" => {
            return match arg.chars().next() {
                Some('-') => "Fenster niedriger".into(),
                Some('+') => "Fenster höher".into(),
                _ => format!("Fensterhöhe {arg}"),
            }
        }
        "next-window" | "previous-window" => {
            let same = bind
                .props
                .iter()
                .any(|(n, v)| n == "filter" && v == "app-id");
            let way = if bind.action == "next-window" {
                "nächsten"
            } else {
                "vorigen"
            };
            return if same {
                format!("Zum {way} Fenster des Programms wechseln")
            } else {
                format!("Zum {way} Fenster wechseln")
            };
        }
        _ => {}
    }
    match ACTIONS.iter().find(|(name, _)| *name == bind.action) {
        Some((_, title)) => (*title).into(),
        None => readable(&bind.action),
    }
}

fn describe_spawn(bind: &Bind) -> String {
    let args: Vec<&str> = bind.args.iter().map(String::as_str).collect();
    if program(bind) == "niwoe-ctl" && bind.action == "spawn" {
        let title = match args.get(1..).unwrap_or_default() {
            ["hub", ..] => Some("Hub öffnen oder schließen"),
            ["quick-settings", ..] => Some("Statusmenü öffnen oder schließen"),
            ["settings", ..] => Some("Einstellungen öffnen"),
            ["notifications", ..] => Some("Benachrichtigungen öffnen oder schließen"),
            ["lock", ..] => Some("Bildschirm sperren"),
            ["launch", "terminal", ..] => Some("Terminal öffnen"),
            ["launch", "browser", ..] => Some("Browser öffnen"),
            ["launch", "files", ..] => Some("Dateien öffnen"),
            ["volume", "mute", ..] => Some("Ton aus oder an"),
            ["volume", v, ..] if v.starts_with('-') => Some("Leiser"),
            ["volume", ..] => Some("Lauter"),
            ["screenshot", "screen", ..] => Some("Bildschirmfoto des Bildschirms"),
            ["screenshot", "window", ..] => Some("Bildschirmfoto eines Fensters"),
            ["screenshot", ..] => Some("Bildschirmfoto oder -video aufnehmen"),
            _ => None,
        };
        if let Some(title) = title {
            return title.into();
        }
    }
    let name = program(bind);
    if name.is_empty() {
        "Befehl ausführen".into()
    } else {
        format!("{name} starten")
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
    ("close-window", "Fenster schließen"),
    ("fullscreen-window", "Vollbild"),
    ("toggle-windowed-fullscreen", "Vollbild im Fenster"),
    ("maximize-column", "Fenster maximieren"),
    ("maximize-window-to-edges", "Fenster bis an die Ränder"),
    ("center-column", "Fenster zentrieren"),
    ("center-window", "Fenster zentrieren"),
    ("center-visible-columns", "Sichtbare Fenster zentrieren"),
    ("focus-column-left", "Fenster links wählen"),
    ("focus-column-right", "Fenster rechts wählen"),
    ("focus-window-up", "Fenster darüber wählen"),
    ("focus-window-down", "Fenster darunter wählen"),
    ("focus-column-first", "Erstes Fenster wählen"),
    ("focus-column-last", "Letztes Fenster wählen"),
    ("focus-window-previous", "Vorher benutztes Fenster wählen"),
    ("move-column-left", "Fenster nach links schieben"),
    ("move-column-right", "Fenster nach rechts schieben"),
    ("move-window-up", "Fenster nach oben schieben"),
    ("move-window-down", "Fenster nach unten schieben"),
    ("move-column-to-first", "Fenster an den Anfang schieben"),
    ("move-column-to-last", "Fenster ans Ende schieben"),
    ("consume-window-into-column", "Fenster in die Spalte holen"),
    ("expel-window-from-column", "Fenster aus der Spalte lösen"),
    (
        "consume-or-expel-window-left",
        "Fenster nach links in eine Spalte",
    ),
    (
        "consume-or-expel-window-right",
        "Fenster nach rechts in eine Spalte",
    ),
    ("toggle-column-tabbed-display", "Spalte als Reiter zeigen"),
    ("switch-preset-column-width", "Fensterbreite wechseln"),
    ("switch-preset-window-width", "Fensterbreite wechseln"),
    ("switch-preset-window-height", "Fensterhöhe wechseln"),
    ("reset-window-height", "Fensterhöhe zurücksetzen"),
    (
        "expand-column-to-available-width",
        "Fenster auf freie Breite ziehen",
    ),
    ("toggle-window-floating", "Fenster frei schweben lassen"),
    (
        "switch-focus-between-floating-and-tiling",
        "Zwischen freien und angeordneten Fenstern wechseln",
    ),
    ("focus-workspace-up", "Arbeitsbereich darüber"),
    ("focus-workspace-down", "Arbeitsbereich darunter"),
    (
        "focus-workspace-previous",
        "Vorher benutzter Arbeitsbereich",
    ),
    (
        "move-column-to-workspace-up",
        "Fenster einen Arbeitsbereich nach oben",
    ),
    (
        "move-column-to-workspace-down",
        "Fenster einen Arbeitsbereich nach unten",
    ),
    (
        "move-window-to-workspace-up",
        "Fenster einen Arbeitsbereich nach oben",
    ),
    (
        "move-window-to-workspace-down",
        "Fenster einen Arbeitsbereich nach unten",
    ),
    ("move-workspace-up", "Arbeitsbereich nach oben schieben"),
    ("move-workspace-down", "Arbeitsbereich nach unten schieben"),
    (
        "move-workspace-to-monitor-left",
        "Arbeitsbereich auf den Bildschirm links",
    ),
    (
        "move-workspace-to-monitor-right",
        "Arbeitsbereich auf den Bildschirm rechts",
    ),
    (
        "move-workspace-to-monitor-up",
        "Arbeitsbereich auf den Bildschirm darüber",
    ),
    (
        "move-workspace-to-monitor-down",
        "Arbeitsbereich auf den Bildschirm darunter",
    ),
    ("toggle-overview", "Übersicht öffnen oder schließen"),
    ("open-overview", "Übersicht öffnen"),
    ("close-overview", "Übersicht schließen"),
    ("focus-monitor-left", "Bildschirm links wählen"),
    ("focus-monitor-right", "Bildschirm rechts wählen"),
    ("focus-monitor-up", "Bildschirm darüber wählen"),
    ("focus-monitor-down", "Bildschirm darunter wählen"),
    ("focus-monitor-previous", "Vorigen Bildschirm wählen"),
    ("focus-monitor-next", "Nächsten Bildschirm wählen"),
    (
        "move-column-to-monitor-left",
        "Fenster auf den Bildschirm links",
    ),
    (
        "move-column-to-monitor-right",
        "Fenster auf den Bildschirm rechts",
    ),
    (
        "move-column-to-monitor-up",
        "Fenster auf den Bildschirm darüber",
    ),
    (
        "move-column-to-monitor-down",
        "Fenster auf den Bildschirm darunter",
    ),
    (
        "move-window-to-monitor-left",
        "Fenster auf den Bildschirm links",
    ),
    (
        "move-window-to-monitor-right",
        "Fenster auf den Bildschirm rechts",
    ),
    (
        "move-window-to-monitor-up",
        "Fenster auf den Bildschirm darüber",
    ),
    (
        "move-window-to-monitor-down",
        "Fenster auf den Bildschirm darunter",
    ),
    ("screenshot", "Bildschirmfoto eines Bereichs"),
    ("screenshot-screen", "Bildschirmfoto des Bildschirms"),
    ("screenshot-window", "Bildschirmfoto des Fensters"),
    ("power-off-monitors", "Bildschirme ausschalten"),
    ("power-on-monitors", "Bildschirme einschalten"),
    ("quit", "Sitzung beenden"),
    ("suspend", "Bereitschaft"),
    (
        "toggle-keyboard-shortcuts-inhibit",
        "Tastenkürzel für das Programm freigeben oder zurückholen",
    ),
    ("show-hotkey-overlay", "Tastenkürzel von niri zeigen"),
    ("switch-layout", "Tastaturbelegung wechseln"),
];

#[cfg(test)]
#[path = "shortcuts/tests.rs"]
pub(crate) mod tests;
