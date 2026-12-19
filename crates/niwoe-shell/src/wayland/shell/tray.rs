//! The tray: status notifier items and the size of an open item's menu.

use smithay_client_toolkit::reexports::calloop::channel as cchannel;

pub(crate) struct Tray {
    pub(crate) menu_width: u32,
    pub(crate) menu_height: u32,
    pub(crate) items: Vec<crate::status_notifier::StatusNotifierItem>,
    pub(crate) tx: Option<cchannel::Sender<crate::status_notifier::DbusEvent>>,
}
