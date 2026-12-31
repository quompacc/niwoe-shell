//! What a portal call asks for and what the dialog answers, without D-Bus
//! types: the D-Bus side (`dbus.rs`) converts, the window side only sees
//! these.

use std::collections::HashMap;

use zbus::zvariant::{OwnedValue, Value};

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
    pub modal: bool,
    /// What the user chose last time.
    pub last_choice: Option<String>,
    /// The file's type and name.
    pub content_type: Option<String>,
    pub filename: Option<String>,
}

impl Options {
    pub fn parse(options: &HashMap<String, OwnedValue>) -> Self {
        let string = |key: &str| {
            options
                .get(key)
                .and_then(|v| v.downcast_ref::<String>().ok())
        };
        Self {
            modal: options
                .get("modal")
                .and_then(|v| v.downcast_ref::<bool>().ok())
                .unwrap_or(false),
            last_choice: string("last_choice"),
            content_type: string("content_type"),
            filename: string("filename"),
        }
    }
}

/// One request for a dialog, handed from the D-Bus side to the window.
#[derive(Debug)]
pub struct Ask {
    /// The request's object path (`handle`): names it for `Close`.
    pub handle: String,
    pub app_id: String,
    pub parent: Parent,
    pub options: Options,
    /// The desktop IDs to offer (without `.desktop`).
    pub choices: Vec<String>,
    pub reply: tokio::sync::oneshot::Sender<Answer>,
}

/// The dialog's answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// The user closed or cancelled the dialog (response 1).
    Cancelled,
    /// The dialog could not be shown (response 2).
    Failed,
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
            Answer::App { .. } => 0,
            Answer::Cancelled => 1,
            Answer::Failed => 2,
        }
    }

    /// The `results` vardict of the reply.
    pub fn results(&self) -> HashMap<String, OwnedValue> {
        let Answer::App { choice, .. } = self else {
            return HashMap::new();
        };
        let choice = OwnedValue::try_from(Value::from(choice.as_str()));
        choice
            .map(|v| ("choice".to_owned(), v))
            .into_iter()
            .collect()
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
        map.insert("modal".into(), owned(Value::from("not a bool")));
        map.insert("filename".into(), owned(Value::from("Plan.pdf")));
        let options = Options::parse(&map);
        assert!(!options.modal);
        assert_eq!(options.filename.as_deref(), Some("Plan.pdf"));
        assert_eq!(options.content_type, None);
    }

    #[test]
    fn answers_become_responses() {
        assert_eq!(Answer::Cancelled.response(), 1);
        assert!(Answer::Cancelled.results().is_empty());
        assert_eq!(Answer::Failed.response(), 2);
        let app = Answer::App {
            choice: "org.gnome.Papers".into(),
            always: None,
        };
        assert_eq!(app.response(), 0);
        assert!(app.results().contains_key("choice"));
    }
}
