//! What a portal call asks for and what the dialog answers, without D-Bus
//! types: the D-Bus side (`dbus.rs`) converts, the window side only sees
//! these.

use std::collections::HashMap;

use zbus::zvariant::{OwnedValue, Value};

use crate::files::filter::Filter;

/// The kind of dialog a call wants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// FileChooser.OpenFile (with `directory`: choose a folder).
    Open,
    /// FileChooser.SaveFile.
    Save,
    /// FileChooser.SaveFiles: a folder for several files.
    SaveFiles,
    /// AppChooser.ChooseApplication ("Öffnen mit").
    ChooseApp,
}

/// The window the dialog belongs to (`parent_window`, see
/// xdg-desktop-portal's "window identifiers").
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Parent {
    /// `wayland:<handle>` from xdg-foreign (niri: v2 only).
    Wayland(String),
    /// Empty, `x11:…` or anything else: the dialog opens on its own.
    None,
}

impl Parent {
    pub fn parse(window: &str) -> Self {
        match window.strip_prefix("wayland:") {
            Some(handle) if !handle.is_empty() && !handle.contains(char::is_control) => {
                Parent::Wayland(handle.to_owned())
            }
            _ => Parent::None,
        }
    }
}

/// The options of a call that the dialog uses. Unknown or mistyped options
/// are ignored (the frontend checked the types already).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Options {
    pub accept_label: Option<String>,
    pub multiple: bool,
    pub directory: bool,
    pub modal: bool,
    /// Folder to start in (`current_folder`, a NUL-terminated byte path).
    pub current_folder: Option<Vec<u8>>,
    /// SaveFile: the suggested name.
    pub current_name: Option<String>,
    /// SaveFile: the file being saved again.
    pub current_file: Option<Vec<u8>>,
    /// SaveFiles: the names of the files.
    pub files: Vec<Vec<u8>>,
    /// AppChooser: what the user chose last time.
    pub last_choice: Option<String>,
    /// AppChooser: the file's type and name.
    pub content_type: Option<String>,
    pub filename: Option<String>,
    /// OpenFile/SaveFile: the app's filters and the one to start with.
    pub filters: Vec<Filter>,
    pub current_filter: Option<Filter>,
}

impl Options {
    pub fn parse(options: &HashMap<String, OwnedValue>) -> Self {
        let string = |key: &str| {
            options
                .get(key)
                .and_then(|v| v.downcast_ref::<String>().ok())
        };
        let flag = |key: &str| {
            options
                .get(key)
                .and_then(|v| v.downcast_ref::<bool>().ok())
                .unwrap_or(false)
        };
        let bytes = |key: &str| options.get(key).and_then(|v| byte_path(v));
        let files = match options.get("files").map(|v| &**v) {
            Some(Value::Array(array)) => array.iter().filter_map(byte_path).collect(),
            _ => Vec::new(),
        };
        Self {
            accept_label: string("accept_label"),
            multiple: flag("multiple"),
            directory: flag("directory"),
            modal: flag("modal"),
            current_folder: bytes("current_folder"),
            current_name: string("current_name"),
            current_file: bytes("current_file"),
            files,
            last_choice: string("last_choice"),
            content_type: string("content_type"),
            filename: string("filename"),
            filters: match options.get("filters").map(|v| &**v) {
                Some(Value::Array(array)) => array.iter().filter_map(filter_of).collect(),
                _ => Vec::new(),
            },
            current_filter: options.get("current_filter").and_then(|v| filter_of(v)),
        }
    }
}

/// A filter `(sa(us))`: its name and its patterns (0) or types (1).
fn filter_of(value: &Value<'_>) -> Option<Filter> {
    let Value::Structure(s) = value else {
        return None;
    };
    let [Value::Str(name), Value::Array(rules)] = s.fields() else {
        return None;
    };
    let rules = rules.iter().filter_map(|rule| match rule {
        Value::Structure(r) => match r.fields() {
            [Value::U32(kind), Value::Str(text)] => Some((*kind, text.to_string())),
            _ => None,
        },
        _ => None,
    });
    Some(Filter::new(name, rules))
}

/// An `ay` path without its closing NUL.
fn byte_path(value: &Value<'_>) -> Option<Vec<u8>> {
    let Value::Array(array) = value else {
        return None;
    };
    let mut out: Vec<u8> = array
        .iter()
        .map(|b| match b {
            Value::U8(b) => Some(*b),
            _ => None,
        })
        .collect::<Option<_>>()?;
    if out.last() == Some(&0) {
        out.pop();
    }
    (!out.is_empty() && !out.contains(&0)).then_some(out)
}

/// One request for a dialog, handed from the D-Bus side to the window.
#[derive(Debug)]
pub struct Ask {
    /// The request's object path (`handle`): names it for `Close`.
    pub handle: String,
    pub kind: Kind,
    pub app_id: String,
    pub parent: Parent,
    pub title: String,
    pub options: Options,
    /// AppChooser: the desktop IDs to offer (without `.desktop`).
    pub choices: Vec<String>,
    pub reply: tokio::sync::oneshot::Sender<Answer>,
}

/// The dialog's answer.
#[derive(Debug, Clone, PartialEq, Eq)]
// Files and App come with the dialog's views (plan, steps 4 and 8).
#[cfg_attr(not(test), allow(dead_code))]
pub enum Answer {
    /// The user closed or cancelled the dialog (response 1).
    Cancelled,
    /// The dialog could not be shown (response 2).
    Failed,
    /// Files or a folder were chosen (response 0): `file://` URIs.
    Files { uris: Vec<String> },
    /// A program was chosen (response 0): its desktop ID; `always`: the
    /// type it is to open from now on without asking ("Immer … verwenden").
    App {
        choice: String,
        always: Option<String>,
    },
}

impl Answer {
    /// The portal response code: 0 success, 1 cancelled, 2 other.
    pub fn response(&self) -> u32 {
        match self {
            Answer::Files { .. } | Answer::App { .. } => 0,
            Answer::Cancelled => 1,
            Answer::Failed => 2,
        }
    }

    /// The `results` vardict of the reply.
    pub fn results(&self) -> HashMap<String, OwnedValue> {
        let mut out = HashMap::new();
        let mut put = |key: &str, value: Value<'_>| {
            if let Ok(value) = OwnedValue::try_from(value) {
                out.insert(key.to_owned(), value);
            }
        };
        match self {
            Answer::Files { uris } => put("uris", Value::from(uris.clone())),
            Answer::App { choice, .. } => put("choice", Value::from(choice.as_str())),
            Answer::Cancelled | Answer::Failed => {}
        }
        out
    }
}

/// What the D-Bus side tells the window side.
#[derive(Debug)]
pub enum ToUi {
    Ask(Box<Ask>),
    /// The app withdrew the request (`Request.Close`): close its dialog.
    Close(String),
    /// AppChooser.UpdateChoices: the programs changed while it was open.
    UpdateChoices {
        handle: String,
        choices: Vec<String>,
    },
    /// The portal ends (idle).
    Quit,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn owned(value: Value<'_>) -> OwnedValue {
        OwnedValue::try_from(value).unwrap()
    }

    #[test]
    fn parent_windows() {
        assert_eq!(
            Parent::parse("wayland:abc-123"),
            Parent::Wayland("abc-123".into())
        );
        assert_eq!(Parent::parse("wayland:"), Parent::None);
        assert_eq!(Parent::parse("x11:4a"), Parent::None);
        assert_eq!(Parent::parse(""), Parent::None);
    }

    #[test]
    fn options_are_read_by_type() {
        let mut map = HashMap::new();
        map.insert("multiple".into(), owned(Value::from(true)));
        map.insert("accept_label".into(), owned(Value::from("_Öffnen")));
        map.insert(
            "current_folder".into(),
            owned(Value::from(b"/home/eduard/Dokumente\0".to_vec())),
        );
        map.insert("directory".into(), owned(Value::from("not a bool")));
        map.insert(
            "files".into(),
            owned(Value::from(vec![b"a.txt\0".to_vec(), b"b.txt\0".to_vec()])),
        );
        let options = Options::parse(&map);
        assert!(options.multiple);
        assert!(!options.directory);
        assert_eq!(options.accept_label.as_deref(), Some("_Öffnen"));
        assert_eq!(
            options.current_folder.as_deref(),
            Some(&b"/home/eduard/Dokumente"[..])
        );
        assert_eq!(options.files, [b"a.txt".to_vec(), b"b.txt".to_vec()]);
    }

    #[test]
    fn filters_come_with_patterns_and_types() {
        let pdf = (
            "PDF-Dokumente",
            vec![(0u32, "*.pdf"), (1u32, "application/pdf")],
        );
        let images = ("Bilder", vec![(1u32, "image/*")]);
        let mut map = HashMap::new();
        map.insert(
            "filters".into(),
            owned(Value::from(vec![pdf.clone(), images])),
        );
        map.insert("current_filter".into(), owned(Value::from(pdf)));
        let options = Options::parse(&map);
        assert_eq!(options.filters.len(), 2);
        assert_eq!(options.filters[0].name, "PDF-Dokumente");
        assert_eq!(options.filters[0].rules.len(), 2);
        assert_eq!(options.current_filter.as_ref(), Some(&options.filters[0]));
    }

    #[test]
    fn answers_become_responses() {
        assert_eq!(Answer::Cancelled.response(), 1);
        assert!(Answer::Cancelled.results().is_empty());
        assert_eq!(Answer::Failed.response(), 2);
        let files = Answer::Files {
            uris: vec!["file:///tmp/a".into()],
        };
        assert_eq!(files.response(), 0);
        assert!(files.results().contains_key("uris"));
        let app = Answer::App {
            choice: "org.gnome.Papers".into(),
            always: None,
        };
        assert_eq!(app.response(), 0);
        assert!(app.results().contains_key("choice"));
    }
}
