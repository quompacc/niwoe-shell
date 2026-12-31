//! The weather in the bar, from Open-Meteo (<https://open-meteo.com>, free
//! for non-commercial use, data under CC BY 4.0). Off until the user turns
//! it on and names a place; then the service is asked twice an hour, on a
//! worker, and learns nothing but the place.

mod ask;
pub(crate) mod card;

use std::sync::mpsc::{Receiver, Sender};

use niwoe_config::{Weather, WeatherPlace};
use niwoe_i18n::t;
use niwoe_ui::effect::Symbol;

/// Seconds between two reports, between two tries, and until an old report
/// says nothing about now.
const EVERY: i64 = 30 * 60;
const AGAIN: i64 = 5 * 60;
const TOO_OLD: i64 = 3 * 60 * 60;

/// Where the data come from; the licence wants it named and linked.
pub(crate) const SOURCE: &str = "https://open-meteo.com/";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Report {
    /// Whole degrees Celsius.
    pub(crate) temperature: i32,
    pub(crate) sky: Sky,
    pub(crate) night: bool,
    /// Today first.
    pub(crate) days: Vec<Day>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Day {
    pub(crate) date: (i32, u8, u8),
    pub(crate) sky: Sky,
    pub(crate) high: i32,
    pub(crate) low: i32,
    /// The chance of rain or snow in percent.
    pub(crate) wet: Option<u8>,
}

/// The service's weather code (WMO 4677, the part it uses).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Sky(pub(crate) u8);

impl Sky {
    pub(crate) fn words(self) -> &'static str {
        match self.0 {
            0 => t!("Clear##sky"),
            1 => t!("Mostly clear"),
            2 => t!("Partly cloudy"),
            3 => t!("Overcast"),
            45 | 48 => t!("Fog"),
            51..=55 => t!("Drizzle"),
            56 | 57 | 66 | 67 => t!("Freezing rain"),
            61..=65 => t!("Rain"),
            71..=77 => t!("Snow"),
            80..=82 => t!("Showers"),
            85 | 86 => t!("Snow showers"),
            95..=99 => t!("Thunderstorm"),
            _ => t!("Unknown"),
        }
    }

    pub(crate) fn symbol(self, night: bool) -> Symbol {
        match (self.0, night) {
            (0 | 1, false) => Symbol::Sun,
            (0 | 1, true) => Symbol::Sleep,
            (2, false) => Symbol::SunCloud,
            (45 | 48, _) => Symbol::Fog,
            (51..=67 | 80..=82, _) => Symbol::Rain,
            (71..=77 | 85 | 86, _) => Symbol::Snow,
            (95..=99, _) => Symbol::Thunder,
            _ => Symbol::Cloud,
        }
    }
}

/// "−3°"
pub(crate) fn degrees(value: i32) -> String {
    let sign = if value < 0 { "\u{2212}" } else { "" };
    format!("{sign}{}°", value.abs())
}

/// A place the search found, and where it lies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Found {
    pub(crate) place: WeatherPlace,
    pub(crate) region: String,
}

/// What a worker brings; `None` when the service could not be asked.
pub(crate) enum News {
    Report(WeatherPlace, Option<Report>),
    Places(String, Option<Vec<Found>>),
}

pub(crate) struct WeatherUi {
    pub(crate) choice: Weather,
    /// The last report, when it came (seconds since the epoch) and that
    /// time in words.
    last: Option<(Report, i64, String)>,
    /// `None` before the first try for this place.
    tried: Option<i64>,
    asking: bool,
    news: (Sender<News>, Receiver<News>),
}

impl WeatherUi {
    pub(crate) fn new(choice: Weather) -> WeatherUi {
        WeatherUi {
            choice,
            last: None,
            tried: None,
            asking: false,
            news: std::sync::mpsc::channel(),
        }
    }

    /// Another choice: what is known belongs to the old place.
    pub(crate) fn choose(&mut self, choice: Weather) {
        if choice.place != self.choice.place || !choice.on {
            self.last = None;
        }
        self.choice = choice;
        self.tried = None;
    }

    /// The place to ask for now. A clock set back counts as time gone by.
    fn due(&self, now: i64) -> Option<&WeatherPlace> {
        let within = |since: i64, span: i64| (0..span).contains(&(now - since));
        let fresh = self.last.as_ref().is_some_and(|last| within(last.1, EVERY));
        let wait = self.asking || fresh || self.tried.is_some_and(|at| within(at, AGAIN));
        self.choice
            .place
            .as_ref()
            .filter(|_| self.choice.on && !wait)
    }

    /// Ask when it is time to.
    pub(crate) fn ask(&mut self, now: i64) {
        let Some(place) = self.due(now).cloned() else {
            return;
        };
        self.asking = true;
        self.tried = Some(now);
        self.work(move || News::Report(place.clone(), ask::report(&place)));
    }

    pub(crate) fn search(&self, typed: String) {
        self.work(move || {
            let found = ask::places(&typed, niwoe_i18n::current().code());
            News::Places(typed, found)
        });
    }

    fn work(&self, job: impl FnOnce() -> News + Send + 'static) {
        let news = self.news.0.clone();
        std::thread::spawn(move || {
            let _ = news.send(job());
            crate::wake::wake();
        });
    }

    pub(crate) fn news(&self) -> Option<News> {
        self.news.1.try_recv().ok()
    }

    /// Take a report in; false when it is for a place no longer wanted.
    pub(crate) fn take(
        &mut self,
        place: &WeatherPlace,
        report: Option<Report>,
        (now, words): (i64, String),
    ) -> bool {
        self.asking = false;
        let wanted = self.choice.on && self.choice.place.as_ref() == Some(place);
        if !wanted {
            // The place chosen meanwhile has waited for this.
            self.tried = None;
            return false;
        }
        if let Some(report) = report {
            self.last = Some((report, now, words));
        }
        true
    }

    /// The report to show and when it came; an old one is none.
    pub(crate) fn shown(&self, now: i64) -> Option<(&Report, &str)> {
        let (report, at, words) = self.last.as_ref()?;
        (now - at < TOO_OLD).then_some((report, words.as_str()))
    }

    /// Symbol and temperature for the bar.
    pub(crate) fn in_bar(&self, now: i64) -> Option<(Symbol, String)> {
        let (report, _) = self.shown(now)?;
        let symbol = report.sky.symbol(report.night);
        Some((symbol, degrees(report.temperature)))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn sample() -> Report {
        let day = |day, sky, high, low, wet| Day {
            date: (2027, 1, day),
            sky: Sky(sky),
            high,
            low,
            wet: Some(wet),
        };
        Report {
            temperature: 6,
            sky: Sky(80),
            night: false,
            days: vec![
                day(1, 80, 7, 4, 93),
                day(2, 71, 4, 1, 80),
                day(3, 3, 5, 3, 13),
                day(4, 0, 4, -1, 4),
                day(5, 95, -10, -12, 60),
            ],
        }
    }

    fn chosen() -> WeatherUi {
        WeatherUi::new(Weather {
            on: true,
            place: WeatherPlace::new("Hamburg", 5355, 999),
        })
    }

    #[test]
    fn it_asks_only_when_on_and_only_now_and_then() {
        assert_eq!(WeatherUi::new(Weather::default()).due(9_000), None);
        let mut ui = chosen();
        let place = ui.due(9_000).unwrap().clone();
        ui.choice.on = false;
        assert_eq!(ui.due(9_000), None);
        ui.choice.on = true;

        // A try that failed, then one that did not.
        ui.tried = Some(9_000);
        assert_eq!(ui.due(9_000 + AGAIN - 1), None);
        assert!(ui.due(9_000 + AGAIN).is_some());
        assert!(ui.take(&place, Some(sample()), (9_300, "12:00".into())));
        assert_eq!(ui.due(9_300 + EVERY - 1), None);
        assert!(ui.due(9_300 + EVERY).is_some());
        assert!(ui.due(1_000).is_some(), "the clock was set back");
    }

    #[test]
    fn an_old_report_and_one_for_another_place_are_not_shown() {
        let mut ui = chosen();
        let place = ui.choice.place.clone().unwrap();
        ui.take(&place, Some(sample()), (0, "12:00".into()));
        assert_eq!(ui.in_bar(60), Some((Symbol::Rain, "6°".into())));
        // Without the net the last one stays for a while.
        ui.take(&place, None, (60, "12:01".into()));
        assert!(ui.in_bar(TOO_OLD - 1).is_some());
        assert_eq!(ui.in_bar(TOO_OLD), None);

        ui.choose(Weather {
            on: true,
            place: WeatherPlace::new("Bremen", 5308, 881),
        });
        assert_eq!(ui.in_bar(60), None);
        assert!(!ui.take(&place, Some(sample()), (60, String::new())));
        assert_eq!(ui.in_bar(60), None);
        assert!(ui.due(60).is_some());
    }

    #[test]
    fn every_code_of_the_service_has_words() {
        let codes = [
            0, 1, 2, 3, 45, 48, 51, 53, 55, 56, 57, 61, 63, 65, 66, 67, 71, 73, 75, 77, 80, 81, 82,
            85, 86, 95, 96, 97, 99,
        ];
        for code in codes {
            assert_ne!(Sky(code).words(), t!("Unknown"), "{code}");
        }
        assert_eq!(Sky(0).symbol(true), Symbol::Sleep);
        assert_eq!(degrees(-3), "\u{2212}3°");
        assert_eq!(degrees(0), "0°");
    }
}
