//! What the start menu of the compact layout holds: every program by
//! letter, the pinned ones, the files used last, and the way the keyboard
//! goes through them. Drawing is in `start_view.rs`.

use std::path::PathBuf;

use niwoe_i18n::t;
use niwoe_tokens::StartMenu as Size;
use niwoe_ui::effect::Symbol;

use crate::hub_state::Target;
use crate::launcher::DesktopApp;
use crate::panel::PinnedApp;
use crate::widget_action::WidgetAction;

const S: Size = Size::DEFAULT;

/// The start menu's own state; what it shares with the Hub (query,
/// selection) stays there.
#[derive(Default)]
pub(crate) struct StartMenu {
    /// Places in the list of programs, sorted by name, without hidden ones.
    pub(crate) apps: Vec<usize>,
    pub(crate) lines: Vec<Line>,
    pub(crate) recent: Vec<Recent>,
    pub(crate) recent_rx: Option<std::sync::mpsc::Receiver<Vec<Recent>>>,
    /// The first line of the program list shown.
    pub(crate) scroll: usize,
    pub(crate) menu: Option<Menu>,
    /// The person's name, read when the menu opens.
    pub(crate) user: String,
}

/// The right mouse button's menu on a program.
pub(crate) struct Menu {
    /// Its upper left corner on the card.
    pub(crate) at: (i32, i32),
    /// The lit line.
    pub(crate) lit: Option<usize>,
    pub(crate) app: PinnedApp,
    pub(crate) pin: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Line {
    Letter(char),
    /// A place in `StartMenu::apps`.
    App(usize),
}

impl Line {
    pub(crate) fn height(self) -> i32 {
        match self {
            Self::Letter(_) => S.letter_height,
            Self::App(_) => S.row_height,
        }
    }
}

/// A file used lately.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Recent {
    pub(crate) name: String,
    pub(crate) path: PathBuf,
}

/// The session's buttons at the bottom, from left to right.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Session {
    Settings,
    Lock,
    Sleep,
    LogOut,
    Restart,
    ShutDown,
}

impl Session {
    pub(crate) const ALL: [Self; 6] = [
        Self::Settings,
        Self::Lock,
        Self::Sleep,
        Self::LogOut,
        Self::Restart,
        Self::ShutDown,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Settings => t!("Settings"),
            Self::Lock => t!("Lock"),
            Self::Sleep => t!("Sleep"),
            Self::LogOut => t!("Log out"),
            Self::Restart => t!("Restart"),
            Self::ShutDown => t!("Shut down"),
        }
    }

    pub(crate) fn symbol(self) -> Symbol {
        match self {
            Self::Settings => Symbol::Settings,
            Self::Lock => Symbol::Lock,
            Self::Sleep => Symbol::Sleep,
            Self::LogOut => Symbol::Logout,
            Self::Restart => Symbol::Refresh,
            Self::ShutDown => Symbol::Power,
        }
    }

    /// The action and the name it waits under for the second click.
    pub(crate) fn action(self) -> Option<(WidgetAction, &'static str)> {
        Some(match self {
            Self::Settings => return None,
            Self::Lock => (WidgetAction::PowerLock, "power-lock"),
            Self::Sleep => (WidgetAction::PowerSleep, "power-sleep"),
            Self::LogOut => (WidgetAction::PowerLogout, "power-logout"),
            Self::Restart => (WidgetAction::PowerRestart, "power-restart"),
            Self::ShutDown => (WidgetAction::PowerOff, "power-off"),
        })
    }
}

/// The letter a name is filed under; umlauts under their base letter.
fn letter(name: &str) -> char {
    let first = name.chars().next().unwrap_or('#');
    let first = first.to_lowercase().next().unwrap_or(first);
    let base = match first {
        'ä' | 'à' | 'á' | 'â' | 'å' => 'a',
        'ö' | 'ò' | 'ó' | 'ô' | 'ø' => 'o',
        'ü' | 'ù' | 'ú' | 'û' => 'u',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'ç' => 'c',
        other => other,
    };
    if base.is_alphabetic() {
        base.to_uppercase().next().unwrap_or(base)
    } else {
        '#'
    }
}

/// The programs by name and the lines that list them.
pub(crate) fn list(apps: &[DesktopApp], hidden: impl Fn(&str) -> bool) -> (Vec<usize>, Vec<Line>) {
    let mut order: Vec<(char, String, usize)> = apps
        .iter()
        .enumerate()
        .filter(|(_, app)| !hidden(&app.program))
        .map(|(index, app)| (letter(&app.name), app.name.to_lowercase(), index))
        .collect();
    order.sort();
    let mut lines = Vec::with_capacity(order.len() + 27);
    let mut last = None;
    for (at, (letter, ..)) in order.iter().enumerate() {
        if last != Some(*letter) {
            lines.push(Line::Letter(*letter));
            last = Some(*letter);
        }
        lines.push(Line::App(at));
    }
    (
        order.into_iter().map(|(_, _, index)| index).collect(),
        lines,
    )
}

/// The last start that still fills `height` with lines.
pub(crate) fn last_scroll(lines: &[Line], height: i32) -> usize {
    let mut room = height;
    for (index, line) in lines.iter().enumerate().rev() {
        room -= line.height();
        if room < 0 {
            return (index + 1).min(lines.len() - 1);
        }
    }
    0
}

/// The scroll that shows program `app`, moved as little as needed. The
/// first of a letter brings the letter along.
pub(crate) fn scroll_to(lines: &[Line], scroll: usize, app: usize, height: i32) -> usize {
    let Some(at) = lines.iter().position(|line| *line == Line::App(app)) else {
        return scroll;
    };
    let first = match at.checked_sub(1).map(|before| lines[before]) {
        Some(Line::Letter(_)) => at - 1,
        _ => at,
    };
    if first < scroll {
        return first;
    }
    let mut start = scroll;
    let mut span: i32 = lines[start..=at].iter().map(|line| line.height()).sum();
    while span > height && start < at {
        span -= lines[start].height();
        start += 1;
    }
    start
}

/// The files used last that still exist, newest first. Reads the disk:
/// runs on a worker, for a file may lie on a server that is gone.
pub(crate) fn recent_files() -> Vec<Recent> {
    let text = niwoe_mime::xbel::file()
        .and_then(|file| std::fs::read_to_string(file).ok())
        .unwrap_or_default();
    niwoe_mime::xbel::parse(&text)
        .iter()
        .filter_map(|item| niwoe_mime::uri::to_path(&item.href))
        .filter(|path| path.is_file())
        .filter_map(|path| {
            let name = path.file_name()?.to_string_lossy().into_owned();
            Some(Recent { name, path })
        })
        .take(S.max_recent as usize)
        .collect()
}

/// How many of each there are to walk through; in this order, then the
/// store and the session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Order {
    pub(crate) apps: usize,
    pub(crate) tiles: usize,
    pub(crate) recent: usize,
}

/// One place to stop at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stop {
    App(usize),
    Tile(usize),
    Recent(usize),
    Store,
    Session(Session),
}

/// A key that moves the selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    Up,
    Down,
    Left,
    Right,
    PageUp,
    PageDown,
    Home,
    End,
    NextPart,
    PreviousPart,
}

const PAGE: usize = 8;

impl Order {
    pub(crate) fn tile(self, index: usize) -> usize {
        self.apps + index
    }

    pub(crate) fn recent(self, index: usize) -> usize {
        self.tile(self.tiles) + index
    }

    pub(crate) fn store(self) -> usize {
        self.recent(self.recent)
    }

    pub(crate) fn session(self, index: usize) -> usize {
        self.store() + 1 + index
    }

    pub(crate) fn len(self) -> usize {
        self.session(Session::ALL.len())
    }

    pub(crate) fn stop(self, index: usize) -> Option<Stop> {
        Some(if index < self.apps {
            Stop::App(index)
        } else if index < self.recent(0) {
            Stop::Tile(index - self.apps)
        } else if index < self.store() {
            Stop::Recent(index - self.recent(0))
        } else if index == self.store() {
            Stop::Store
        } else {
            Stop::Session(*Session::ALL.get(index - self.session(0))?)
        })
    }

    /// Where a part begins that has something in it.
    fn parts(self) -> impl DoubleEndedIterator<Item = usize> + Clone {
        [
            (self.apps, 0),
            (self.tiles, self.tile(0)),
            (self.recent, self.recent(0)),
            (1, self.store()),
            (1, self.session(0)),
        ]
        .into_iter()
        .filter(|(count, _)| *count > 0)
        .map(|(_, start)| start)
    }

    /// The selection after `step`; `shown` is the program to enter the
    /// list at from the right.
    pub(crate) fn step(self, now: Option<usize>, step: Step, shown: usize) -> usize {
        let columns = S.tile_columns as usize;
        let last = self.len() - 1;
        let Some(now) = now.filter(|now| *now <= last) else {
            return match step {
                Step::Up | Step::End | Step::PreviousPart => self.session(0),
                Step::Right if self.tiles > 0 => self.tile(0),
                _ => 0,
            };
        };
        let right_side = self.parts().find(|start| *start >= self.apps);
        match step {
            Step::NextPart => return self.parts().find(|start| *start > now).unwrap_or(0),
            Step::PreviousPart => {
                let part = self.parts().rfind(|start| *start <= now).unwrap_or(0);
                return self
                    .parts()
                    .rfind(|start| *start < part)
                    .unwrap_or(self.session(0));
            }
            Step::Home => return 0,
            Step::End => return self.session(0),
            _ => {}
        }
        match self.stop(now) {
            Some(Stop::App(at)) => match step {
                Step::Up => at.saturating_sub(1),
                Step::PageUp => at.saturating_sub(PAGE),
                Step::PageDown => (at + PAGE).min(self.apps - 1),
                Step::Right => right_side.unwrap_or(now),
                Step::Left => now,
                _ => (at + 1).min(self.apps - 1),
            },
            Some(Stop::Tile(at)) => match step {
                Step::Up | Step::PageUp => self.tile(at.checked_sub(columns).unwrap_or(at)),
                Step::Left if at % columns == 0 && self.apps > 0 => shown,
                Step::Left => now - usize::from(at > 0),
                Step::Right => self.tile((at + 1).min(self.tiles - 1)),
                _ if at + columns < self.tiles => now + columns,
                // A shorter row below is entered at its end.
                _ if at / columns < (self.tiles - 1) / columns => self.tile(self.tiles - 1),
                _ => self.recent(0),
            },
            Some(Stop::Session(_)) => match step {
                Step::Up | Step::PageUp => self.store(),
                Step::Left => (now - 1).max(self.session(0)),
                Step::Right => (now + 1).min(last),
                _ => now,
            },
            // The files and the store: one below the other.
            _ => match step {
                Step::Left if self.apps > 0 => shown,
                Step::Up | Step::PageUp => (now - usize::from(now > 0)).max(self.apps),
                Step::Down | Step::PageDown => now + 1,
                _ => now,
            },
        }
    }
}

impl StartMenu {
    /// What a stop opens.
    pub(crate) fn target(&self, stop: Stop, apps: &[DesktopApp]) -> Option<Target> {
        Some(match stop {
            Stop::App(at) => Target::App(crate::hub_state::app_identity(
                apps.get(*self.apps.get(at)?)?,
            )),
            Stop::Tile(at) => Target::Pinned(at),
            Stop::Recent(at) => Target::File(self.recent.get(at)?.path.clone()),
            Stop::Store => Target::Store(crate::store::Section::Discover),
            Stop::Session(Session::Settings) => Target::SettingsHome,
            Stop::Session(session) => Target::Session(session),
        })
    }
}

#[cfg(test)]
#[path = "start_menu_tests.rs"]
mod tests;
