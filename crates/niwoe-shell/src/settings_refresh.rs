//! One-shot Settings data refreshes kept off the Wayland event loop.

pub(crate) mod wallpaper;

use std::sync::mpsc::Sender;

use crate::settings_view::SettingsCategory;

pub(crate) enum SettingsData {
    SystemInfo(crate::sysinfo::SystemInfo),
    Users(crate::users::UserState),
    /// The YubiKey being enrolled waits for a touch; `Users` follows.
    TouchStick,
    Printers(crate::printers::PrinterSnapshot),
    Audio(crate::audio::AudioSnapshot),
    Network(crate::network::NetworkLists),
    Bluetooth(crate::bluetooth::BluetoothSnapshot),
    DefaultApps(crate::default_apps::refresh::RefreshData),
    Wallpaper(wallpaper::WallpaperData),
    Cursor(crate::cursor::preview::CursorPreviews),
    Shortcuts(crate::shortcuts::ShortcutList),
    Clock(crate::clock_settings::ClockState),
    /// The worker ended without data (it panicked); the page keeps what it
    /// showed and may ask again.
    Failed,
}

pub(crate) struct SettingsRefreshResult {
    pub category: SettingsCategory,
    pub data: SettingsData,
}

/// Sends `Failed` for its category unless a result went out first, so a
/// worker that panics never leaves its category marked as running.
struct ResultSender {
    category: SettingsCategory,
    tx: Option<Sender<SettingsRefreshResult>>,
}

impl ResultSender {
    fn send(mut self, data: SettingsData) {
        if let Some(tx) = self.tx.take() {
            let category = self.category;
            let _ = tx.send(SettingsRefreshResult { category, data });
            crate::wake::wake();
        }
    }
}

impl Drop for ResultSender {
    fn drop(&mut self) {
        if let Some(tx) = self.tx.take() {
            tracing::warn!(category = ?self.category, "settings refresh worker ended without data");
            let _ = tx.send(SettingsRefreshResult {
                category: self.category,
                data: SettingsData::Failed,
            });
            crate::wake::wake();
        }
    }
}

pub(crate) fn supports(category: SettingsCategory) -> bool {
    matches!(
        category,
        SettingsCategory::SystemOverview
            | SettingsCategory::Users
            | SettingsCategory::Printers
            | SettingsCategory::Sound
            | SettingsCategory::Network
            | SettingsCategory::Bluetooth
            | SettingsCategory::DefaultApps
            | SettingsCategory::Theme
            | SettingsCategory::Cursor
            | SettingsCategory::Shortcuts
            | SettingsCategory::Clock
    )
}

pub(crate) fn spawn(
    category: SettingsCategory,
    wallpaper: wallpaper::WallpaperRequest,
    cursor: crate::cursor::preview::CursorRequest,
    icon_config: (String, String),
    default_apps_change: Option<crate::default_apps::refresh::ChangeRequest>,
    tx: Sender<SettingsRefreshResult>,
) {
    if !supports(category) {
        return;
    }
    std::thread::spawn(move || {
        let sender = ResultSender {
            category,
            tx: Some(tx),
        };
        let data = match category {
            SettingsCategory::SystemOverview => {
                SettingsData::SystemInfo(crate::sysinfo::SystemInfo::gather())
            }
            SettingsCategory::Users => SettingsData::Users(crate::users::UserAccounts::gather()),
            SettingsCategory::Printers => {
                SettingsData::Printers(crate::printers::PrinterSnapshot::poll())
            }
            SettingsCategory::Sound => SettingsData::Audio(crate::audio::AudioSnapshot::poll()),
            SettingsCategory::Network => {
                SettingsData::Network(crate::network::NetworkLists::poll())
            }
            SettingsCategory::Bluetooth => {
                SettingsData::Bluetooth(crate::bluetooth::BluetoothSnapshot::poll())
            }
            SettingsCategory::DefaultApps => SettingsData::DefaultApps(
                crate::default_apps::refresh::RefreshData::load(&icon_config, default_apps_change),
            ),
            SettingsCategory::Theme => {
                SettingsData::Wallpaper(wallpaper::WallpaperData::load(wallpaper))
            }
            SettingsCategory::Cursor => {
                SettingsData::Cursor(crate::cursor::preview::CursorPreviews::load(
                    cursor.themes,
                    cursor.size,
                    cursor.previous,
                ))
            }
            SettingsCategory::Shortcuts => SettingsData::Shortcuts(crate::shortcuts::load()),
            SettingsCategory::Clock => SettingsData::Clock(read_clock(false)),
            _ => return,
        };
        sender.send(data);
    });
}

/// A change on the printer page, then the list anew with what came of it.
pub(crate) fn spawn_printer_change(
    change: impl FnOnce() -> crate::printers::PrinterNotice + Send + 'static,
    tx: Sender<SettingsRefreshResult>,
) {
    std::thread::spawn(move || {
        let sender = ResultSender {
            category: SettingsCategory::Printers,
            tx: Some(tx),
        };
        let notice = change();
        let mut snapshot = crate::printers::PrinterSnapshot::poll();
        snapshot.notice = notice;
        sender.send(SettingsData::Printers(snapshot));
    });
}

fn read_clock(failed: bool) -> crate::clock_settings::ClockState {
    let mut clock = crate::clock_settings::SystemClock::gather();
    clock.failed = failed;
    crate::clock_settings::ClockState::Ready(Box::new(clock))
}

/// A change on the page "Time and weather", then the page anew.
pub(crate) fn spawn_clock_change(
    change: crate::clock_settings::Change,
    tx: Sender<SettingsRefreshResult>,
) {
    std::thread::spawn(move || {
        let sender = ResultSender {
            category: SettingsCategory::Clock,
            tx: Some(tx),
        };
        let done = change.make();
        sender.send(SettingsData::Clock(read_clock(!done)));
    });
}

/// A change on the page "Benutzer", then the page anew with what came of it.
pub(crate) fn spawn_user_change(change: crate::users::Change, tx: Sender<SettingsRefreshResult>) {
    std::thread::spawn(move || {
        let sender = ResultSender {
            category: SettingsCategory::Users,
            tx: Some(tx),
        };
        let notice = change.make();
        let mut state = crate::users::UserAccounts::gather();
        if let crate::users::UserState::Ready(accounts) = &mut state {
            accounts.notice = notice;
        }
        sender.send(SettingsData::Users(state));
    });
}

/// A change to the YubiKeys, then the page anew with what came of it.
pub(crate) fn spawn_stick_change(
    change: crate::yubikeys::Change,
    tx: Sender<SettingsRefreshResult>,
) {
    std::thread::spawn(move || {
        let category = SettingsCategory::Users;
        let sender = ResultSender {
            category,
            tx: Some(tx.clone()),
        };
        let done = change.make(|| {
            let data = SettingsData::TouchStick;
            let _ = tx.send(SettingsRefreshResult { category, data });
            crate::wake::wake();
        });
        let mut state = crate::users::UserAccounts::gather();
        if let (crate::users::UserState::Ready(accounts), Err(refusal)) = (&mut state, done) {
            accounts.notice = crate::users::Notice::Stick(refusal);
        }
        sender.send(SettingsData::Users(state));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_io_backed_pages_request_a_refresh() {
        assert!(supports(SettingsCategory::SystemOverview));
        assert!(supports(SettingsCategory::Users));
        assert!(supports(SettingsCategory::Printers));
        assert!(supports(SettingsCategory::Sound));
        assert!(supports(SettingsCategory::Network));
        assert!(supports(SettingsCategory::Bluetooth));
        assert!(supports(SettingsCategory::DefaultApps));
        assert!(supports(SettingsCategory::Theme));
        assert!(supports(SettingsCategory::Cursor));
        assert!(supports(SettingsCategory::Shortcuts));
        assert!(supports(SettingsCategory::Clock));
        assert!(!supports(SettingsCategory::Display));
    }

    #[test]
    fn a_panicking_worker_still_reports_its_category() {
        let (tx, rx) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || {
            let _sender = ResultSender {
                category: SettingsCategory::Printers,
                tx: Some(tx),
            };
            panic!("lpstat parser blew up");
        });
        assert!(worker.join().is_err());
        let result = rx.recv().expect("a result");
        assert_eq!(result.category, SettingsCategory::Printers);
        assert!(matches!(result.data, SettingsData::Failed));
    }

    #[test]
    fn a_sent_result_is_not_followed_by_failed() {
        let (tx, rx) = std::sync::mpsc::channel();
        let sender = ResultSender {
            category: SettingsCategory::Bluetooth,
            tx: Some(tx),
        };
        sender.send(SettingsData::Bluetooth(Default::default()));
        let result = rx.recv().expect("a result");
        assert!(matches!(result.data, SettingsData::Bluetooth(_)));
        assert!(rx.recv().is_err());
    }
}
