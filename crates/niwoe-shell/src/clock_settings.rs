//! The page "Time and weather": the system's zone and time, whether the
//! network sets it, and how the panel shows it; and the weather there.
//!
//! Reading needs no rights. Changes to the system go through a small helper
//! (`crates/niwoe-clock`) that asks for an administrator's password.

pub(crate) mod zones;

use std::path::Path;
use std::process::Command;
use std::time::Duration;

use niwoe_config::PanelDate;
use niwoe_i18n::mark;
use niwoe_sys::local_time::{self, Time, LOCALTIME};

use zones::Zone;

const HELPER: &str = "/usr/libexec/niwoe-set-clock";
/// The password dialog waits for the person.
const TIMEOUT: Duration = Duration::from_secs(300);
/// Longest text taken in a line.
const MAX_TYPED: usize = 64;

#[derive(Debug, Clone, Default)]
pub(crate) enum ClockState {
    #[default]
    Loading,
    Ready(Box<SystemClock>),
}

#[derive(Debug, Clone, Default)]
pub(crate) struct SystemClock {
    /// The system's zone; `None` when `/etc/localtime` names none.
    pub zone: Option<String>,
    /// `/etc/rc.conf` sets the zone at every start.
    pub fixed_zone: bool,
    pub zones: Vec<Zone>,
    pub network: Network,
    /// The last change did not go through.
    pub failed: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Network {
    /// No service that could do it.
    #[default]
    Missing,
    Off,
    /// On, and whether the clock agrees with it by now.
    On {
        agreed: bool,
    },
}

impl SystemClock {
    pub(crate) fn gather() -> SystemClock {
        let network = match local_time::network_time() {
            None => Network::Missing,
            Some(false) => Network::Off,
            Some(true) => Network::On { agreed: agreed() },
        };
        let rc = std::fs::read_to_string("/etc/rc.conf").unwrap_or_default();
        SystemClock {
            zone: local_time::zone_of(Path::new(LOCALTIME)),
            fixed_zone: sets_zone(&rc),
            zones: zones::read(Path::new(local_time::ZONES)),
            network,
            failed: false,
        }
    }

    /// The zone in words: "Berlin · Europe".
    pub(crate) fn zone_name(&self) -> Option<String> {
        let id = self.zone.as_deref()?;
        let known = self.zones.iter().find(|zone| zone.id == id);
        Some(known.map_or_else(|| id.to_owned(), Zone::label))
    }

    /// The time is set by hand: only then can it be.
    pub(crate) fn by_hand(&self) -> bool {
        !matches!(self.network, Network::On { .. })
    }
}

/// Whether the kernel's clock is kept by a time server.
fn agreed() -> bool {
    // SAFETY: timex is plain data; modes 0 only reads.
    unsafe {
        let mut state = std::mem::zeroed::<libc::timex>();
        libc::adjtimex(&mut state) >= 0 && state.status & libc::STA_UNSYNC == 0
    }
}

/// Whether `rc.conf` has a `TIMEZONE` that is in use.
fn sets_zone(rc: &str) -> bool {
    rc.lines().any(|line| {
        let value = line.trim_start().strip_prefix("TIMEZONE=");
        value.is_some_and(|value| !value.trim_matches(['"', '\'', ' ']).is_empty())
    })
}

pub(crate) const FOUND_IDS: [&str; 8] = [
    "clock-found-0",
    "clock-found-1",
    "clock-found-2",
    "clock-found-3",
    "clock-found-4",
    "clock-found-5",
    "clock-found-6",
    "clock-found-7",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    TwelveHours(bool),
    PanelDate(PanelDate),
    Network(bool),
    EditZone,
    /// One of the zones or places found.
    Found(usize),
    EditTime,
    Weather(bool),
    EditPlace,
    Save,
    Cancel,
}

type Control = (&'static str, Action, &'static str);

pub(crate) const HOURS: [Control; 2] = [
    (
        "clock-hours-24",
        Action::TwelveHours(false),
        mark!("24 hours"),
    ),
    (
        "clock-hours-12",
        Action::TwelveHours(true),
        mark!("12 hours"),
    ),
];
pub(crate) const PANEL_DATE: [Control; 3] = [
    (
        "clock-date-none",
        Action::PanelDate(PanelDate::None),
        mark!("Off##date"),
    ),
    (
        "clock-date-date",
        Action::PanelDate(PanelDate::Date),
        mark!("Date"),
    ),
    (
        "clock-date-weekday",
        Action::PanelDate(PanelDate::Weekday),
        mark!("Weekday"),
    ),
];
pub(crate) const NETWORK: [Control; 2] = [
    ("clock-network-on", Action::Network(true), mark!("On")),
    ("clock-network-off", Action::Network(false), mark!("Off")),
];
pub(crate) const WEATHER: [Control; 2] = [
    ("clock-weather-on", Action::Weather(true), mark!("On")),
    ("clock-weather-off", Action::Weather(false), mark!("Off")),
];
const LINES: [(&str, Action); 5] = [
    ("clock-edit-place", Action::EditPlace),
    ("clock-edit-zone", Action::EditZone),
    ("clock-edit-time", Action::EditTime),
    ("clock-save", Action::Save),
    ("clock-cancel", Action::Cancel),
];

impl Action {
    pub(crate) fn parse(id: &str) -> Option<Action> {
        let control = HOURS
            .iter()
            .chain(&PANEL_DATE)
            .chain(&NETWORK)
            .chain(&WEATHER);
        control
            .map(|(known, action, _)| (*known, *action))
            .chain(LINES)
            .find(|(known, _)| *known == id)
            .map(|(_, action)| action)
            .or_else(|| {
                FOUND_IDS
                    .iter()
                    .position(|known| *known == id)
                    .map(Action::Found)
            })
    }
}

/// A line being typed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Edit {
    /// A search, and the places found in `SystemClock::zones`.
    Zone {
        typed: String,
        found: Vec<usize>,
    },
    Time {
        typed: String,
        refused: bool,
    },
    /// The place of the weather. The service is asked at the button, not
    /// with every letter.
    Place {
        typed: String,
        search: Search,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Search {
    Typing,
    Asking,
    Found(Vec<crate::weather::Found>),
    Failed,
}

impl Edit {
    pub(crate) fn place() -> Edit {
        Edit::Place {
            typed: String::new(),
            search: Search::Typing,
        }
    }

    pub(crate) fn zone() -> Edit {
        Edit::Zone {
            typed: String::new(),
            found: Vec::new(),
        }
    }

    /// Starts with the time it is.
    pub(crate) fn time() -> Edit {
        let now = local_time::now().unwrap_or((2026, 1, 1, 12, 0));
        let date = niwoe_i18n::date(now.0, now.1, now.2);
        Edit::Time {
            typed: format!("{date} {}", local_time::clock(now.3, now.4)),
            refused: false,
        }
    }

    /// `change` alters the text; then a search looks again.
    pub(crate) fn alter(&mut self, zones: &[Zone], change: impl FnOnce(&mut String)) {
        match self {
            Edit::Zone { typed, found } => {
                change(typed);
                *found = zones::find(zones, typed, FOUND_IDS.len());
            }
            Edit::Time { typed, refused } => {
                change(typed);
                *refused = false;
            }
            Edit::Place { typed, search } => {
                change(typed);
                *search = Search::Typing;
            }
        }
    }

    pub(crate) fn push(&mut self, zones: &[Zone], c: char) {
        self.alter(zones, |typed| {
            if !c.is_control() && typed.chars().count() < MAX_TYPED {
                typed.push(c);
            }
        });
    }

    /// What saving does; without it a time is marked as refused.
    pub(crate) fn change(&mut self, zones: &[Zone]) -> Option<Change> {
        match self {
            Edit::Zone { found, .. } => {
                let zone = zones.get(*found.first()?)?;
                Some(Change::Zone(zone.id.clone()))
            }
            Edit::Time { typed, refused } => {
                let secs = typed_time(typed, local_time::now()).and_then(local_time::seconds);
                *refused = secs.is_none();
                secs.map(Change::Time)
            }
            // Not the system's: see `wayland/state/weather.rs`.
            Edit::Place { .. } => None,
        }
    }
}

/// "24.12.2026, 15:05".
pub(crate) fn now_in_words() -> String {
    let Some((year, month, day, hour, minute)) = local_time::now() else {
        return String::new();
    };
    let date = niwoe_i18n::date(year, month, day);
    format!("{date}, {}", local_time::clock(hour, minute))
}

/// "24.12.2026 15:05", "2026-12-24 15:05", "15:05" (today), and "3:05 PM"
/// for each of them.
fn typed_time(typed: &str, now: Option<Time>) -> Option<Time> {
    let upper = typed.trim().to_uppercase();
    let (text, half) = match (upper.strip_suffix("AM"), upper.strip_suffix("PM")) {
        (Some(text), _) => (text, Some(0)),
        (_, Some(text)) => (text, Some(12)),
        _ => (upper.as_str(), None),
    };
    let mut parts = text.split_whitespace();
    let (first, second) = (parts.next()?, parts.next());
    if parts.next().is_some() {
        return None;
    }
    let numbers = |text: &str, mark: char| -> Option<Vec<u32>> {
        text.split(mark)
            .map(|part| {
                let plain = part.len() <= 4 && part.bytes().all(|b| b.is_ascii_digit());
                plain.then(|| part.parse().ok())?
            })
            .collect()
    };
    let (year, month, day) = match second {
        None => now.map(|(year, month, day, ..)| (year, month, day))?,
        Some(_) if first.contains('-') => match numbers(first, '-')?[..] {
            [year, month, day] => (year as i32, month, day),
            _ => return None,
        },
        Some(_) => match numbers(first, '.')?[..] {
            [day, month, year] => (year as i32, month, day),
            _ => return None,
        },
    };
    let [hour, minute] = numbers(second.unwrap_or(first), ':')?[..] else {
        return None;
    };
    let hour = match half {
        None => hour,
        Some(half) if (1..=12).contains(&hour) => hour % 12 + half,
        Some(_) => return None,
    };
    Some((year, month, day, hour, minute))
}

/// What the helper is asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Change {
    Zone(String),
    Time(i64),
    Network(bool),
}

impl Change {
    fn arguments(&self) -> [String; 2] {
        match self {
            Change::Zone(zone) => ["zone".into(), zone.clone()],
            Change::Time(secs) => ["time".into(), secs.to_string()],
            Change::Network(on) => ["network".into(), if *on { "on" } else { "off" }.into()],
        }
    }

    /// Runs on a worker, as it asks for a password. False when it failed.
    pub(crate) fn make(&self) -> bool {
        let mut command = Command::new("pkexec");
        command.arg(HELPER).args(self.arguments());
        crate::process::privileged(HELPER, &mut command, TIMEOUT)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn sample(network: Network) -> SystemClock {
        SystemClock {
            zone: Some("Europe/Berlin".into()),
            fixed_zone: false,
            zones: zones::tests::sample(),
            network,
            failed: false,
        }
    }

    #[test]
    fn a_time_is_read_as_people_write_it() {
        let now = Some((2026, 12, 24, 11, 40));
        for (typed, want) in [
            ("24.12.2026 15:05", (2026, 12, 24, 15, 5)),
            (" 2026-12-31  9:05 ", (2026, 12, 31, 9, 5)),
            ("7:30", (2026, 12, 24, 7, 30)),
            ("3:05 pm", (2026, 12, 24, 15, 5)),
            ("12:05 AM", (2026, 12, 24, 0, 5)),
            ("1.2.2027 12:00PM", (2027, 2, 1, 12, 0)),
        ] {
            assert_eq!(typed_time(typed, now), Some(want), "{typed:?}");
        }
        for bad in [
            "",
            "24.12.2026",
            "15",
            "15:05:00",
            "x 15:05",
            "0:05 PM",
            "13:05 PM",
            "+1:05",
            "1 2 3",
            "24.12 15:05",
        ] {
            assert_eq!(typed_time(bad, now), None, "{bad:?}");
        }
    }

    #[test]
    fn the_time_offered_can_be_saved_and_a_wrong_one_is_marked() {
        let mut edit = Edit::time();
        assert!(matches!(edit.change(&[]), Some(Change::Time(_))));
        edit.push(&[], 'x');
        assert_eq!(edit.change(&[]), None);
        assert!(matches!(edit, Edit::Time { refused: true, .. }));
    }

    #[test]
    fn enter_takes_the_first_zone_found() {
        let zones = zones::tests::sample();
        let mut edit = Edit::zone();
        assert_eq!(edit.change(&zones), None);
        "wie".chars().for_each(|c| edit.push(&zones, c));
        assert_eq!(
            edit.change(&zones),
            Some(Change::Zone("Europe/Vienna".into()))
        );
    }

    #[test]
    fn a_zone_in_rc_conf_is_seen() {
        assert!(sets_zone("FOO=1\nTIMEZONE=\"Europe/Madrid\"\n"));
        for other in [
            "",
            "#TIMEZONE=\"Europe/Madrid\"",
            "TIMEZONE=\"\"",
            "KEYMAP=x",
        ] {
            assert!(!sets_zone(other), "{other:?}");
        }
    }

    #[test]
    fn every_control_has_its_action() {
        for (id, action, _) in HOURS
            .iter()
            .chain(&PANEL_DATE)
            .chain(&NETWORK)
            .chain(&WEATHER)
        {
            assert_eq!(Action::parse(id), Some(*action));
        }
        for (id, action) in LINES {
            assert_eq!(Action::parse(id), Some(action));
        }
        assert_eq!(Action::parse("clock-found-7"), Some(Action::Found(7)));
        assert_eq!(Action::parse("clock-found-8"), None);
        let zone = Change::Zone("Asia/Tokyo".into());
        assert_eq!(zone.arguments(), ["zone", "Asia/Tokyo"]);
        assert_eq!(Change::Network(false).arguments(), ["network", "off"]);
    }
}
