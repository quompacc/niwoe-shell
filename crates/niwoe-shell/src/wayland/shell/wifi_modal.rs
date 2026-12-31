//! The question of a connection: the password of a Wi-Fi, the code of a
//! Bluetooth device. A centered overlay that grabs the keyboard while shown,
//! so what is typed never reaches type-to-search.

use crate::bluetooth_pairing::{Ask, Question, MAX_CODE};
use crate::network::WifiNetwork;
use crate::wifi_password_modal::{Field, Words};
use niwoe_i18n::t;

#[derive(Debug)]
pub(crate) enum Prompt {
    /// The network awaiting its password.
    Wifi(WifiNetwork),
    Pairing(Ask),
}

impl Prompt {
    /// Whether another character goes into the field.
    pub(crate) fn takes(&self, typed: &str) -> bool {
        match self {
            Prompt::Wifi(_) => true,
            Prompt::Pairing(ask) => {
                ask.question == Question::TypeHere && typed.chars().count() < MAX_CODE
            }
        }
    }

    pub(crate) fn words<'a>(&'a self, typed: &'a str) -> Words<'a> {
        match self {
            Prompt::Wifi(network) => Words {
                title: t!("Connect to Wi-Fi").into(),
                note: network.ssid.trim(),
                field: Some(Field::Hidden(typed.chars().count())),
                yes: Some(t!("Connect")),
                no: t!("Cancel"),
            },
            Prompt::Pairing(ask) => Words {
                title: t!("Pair {device}", device = ask.device.trim()),
                note: ask.note(),
                field: match &ask.question {
                    Question::Compare(code) | Question::TypeThere(code) => Some(Field::Shown(code)),
                    Question::TypeHere => Some(Field::Typed(typed)),
                    Question::Failed => None,
                },
                yes: ask.has_yes().then(|| t!("Pair")),
                no: match ask.question {
                    Question::Failed => t!("Close"),
                    _ => t!("Cancel"),
                },
            },
        }
    }
}

pub(crate) struct WifiModal {
    pub(crate) open: bool,
    pub(crate) hover: Option<crate::wifi_password_modal::ModalButton>,
    /// What is asked; `None` when closed.
    pub(crate) prompt: Option<Prompt>,
    /// What was typed so far.
    pub(crate) input: String,
}
