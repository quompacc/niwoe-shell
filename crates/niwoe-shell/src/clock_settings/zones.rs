//! The time zones by place, and the search among them. The list is the
//! system's own (`zone.tab` and `iso3166.tab` of tzdata).

use std::path::Path;

use niwoe_i18n::{mark, tr};
use niwoe_sys::local_time::is_zone_name;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Zone {
    /// "Europe/Vienna".
    pub id: String,
    /// What the search looks in, folded.
    terms: String,
}

/// Places people search a zone by that is named after another one, and
/// names in German.
const TERMS: [(&str, &str); 4] = [
    (
        "Europe/Berlin",
        "deutschland hamburg munchen munich koln cologne frankfurt stuttgart leipzig dresden",
    ),
    ("Europe/Vienna", "osterreich graz linz salzburg innsbruck"),
    ("Europe/Zurich", "schweiz bern basel genf geneva lausanne"),
    ("Europe/London", "england schottland wales grossbritannien"),
];

/// Cities whose German name is another one.
const CITIES: [(&str, &str); 19] = [
    ("Europe/Vienna", mark!("Vienna")),
    ("Europe/Zurich", mark!("Zurich")),
    ("Europe/Prague", mark!("Prague")),
    ("Europe/Warsaw", mark!("Warsaw")),
    ("Europe/Copenhagen", mark!("Copenhagen")),
    ("Europe/Rome", mark!("Rome")),
    ("Europe/Brussels", mark!("Brussels")),
    ("Europe/Luxembourg", mark!("Luxembourg")),
    ("Europe/Moscow", mark!("Moscow")),
    ("Europe/Athens", mark!("Athens")),
    ("Europe/Lisbon", mark!("Lisbon")),
    ("Europe/Belgrade", mark!("Belgrade")),
    ("Europe/Bucharest", mark!("Bucharest")),
    ("Europe/Kyiv", mark!("Kyiv")),
    ("Africa/Cairo", mark!("Cairo")),
    ("Asia/Tokyo", mark!("Tokyo")),
    ("Asia/Singapore", mark!("Singapore")),
    ("Asia/Shanghai", mark!("Shanghai")),
    ("Asia/Jerusalem", mark!("Jerusalem")),
];

const REGIONS: [(&str, &str); 10] = [
    ("Africa", mark!("Africa")),
    ("America", mark!("America")),
    ("Antarctica", mark!("Antarctica")),
    ("Arctic", mark!("Arctic")),
    ("Asia", mark!("Asia")),
    ("Atlantic", mark!("Atlantic")),
    ("Australia", mark!("Australia")),
    ("Europe", mark!("Europe")),
    ("Indian", mark!("Indian Ocean")),
    ("Pacific", mark!("Pacific")),
];

impl Zone {
    fn new(id: &str, country: &str) -> Zone {
        let more = TERMS.iter().find(|(zone, _)| *zone == id);
        let terms = format!(
            "{id} {} {country} {}",
            city(id),
            more.map_or("", |(_, more)| more)
        );
        Zone {
            id: id.to_owned(),
            terms: fold(&terms),
        }
    }

    pub(crate) fn city(&self) -> String {
        city(&self.id)
    }

    /// "Vienna · Europe".
    pub(crate) fn label(&self) -> String {
        match self.id.split_once('/') {
            Some((region, _)) => {
                let known = REGIONS.iter().find(|(id, _)| *id == region);
                format!(
                    "{} · {}",
                    self.city(),
                    known.map_or(region, |(_, name)| tr(name))
                )
            }
            None => self.city(),
        }
    }
}

fn city(id: &str) -> String {
    if let Some((_, name)) = CITIES.iter().find(|(zone, _)| *zone == id) {
        return tr(name).to_owned();
    }
    let place = id.split_once('/').map_or(id, |(_, place)| place);
    // "Argentina/Buenos_Aires" is Buenos Aires, Argentina.
    let place = place.replace('_', " ");
    match place.split_once('/') {
        Some((land, city)) => format!("{city}, {land}"),
        None => place,
    }
}

/// Small letters without marks, so that "Zürich" finds "Zurich".
fn fold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        match c {
            'ä' | 'á' | 'à' | 'â' | 'ã' | 'å' => out.push('a'),
            'ö' | 'ó' | 'ò' | 'ô' | 'õ' | 'ø' => out.push('o'),
            'ü' | 'ú' | 'ù' | 'û' => out.push('u'),
            'é' | 'è' | 'ê' | 'ë' => out.push('e'),
            'í' | 'ì' | 'î' | 'ï' => out.push('i'),
            'ç' => out.push('c'),
            'ñ' => out.push('n'),
            'ß' => out.push_str("ss"),
            '_' | '/' | ',' => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

/// The zones in `dir`; UTC alone when its lists cannot be read.
pub(crate) fn read(dir: &Path) -> Vec<Zone> {
    let text = |name| std::fs::read_to_string(dir.join(name)).unwrap_or_default();
    parse(&text("zone.tab"), &text("iso3166.tab"))
}

fn parse(zones: &str, countries: &str) -> Vec<Zone> {
    let lines = |text: &'_ str| -> Vec<Vec<String>> {
        text.lines()
            .filter(|line| !line.starts_with('#'))
            .map(|line| line.split('\t').map(str::to_owned).collect())
            .collect()
    };
    let countries = lines(countries);
    let country = |code: &str| {
        let line = countries.iter().find(|line| line[0] == code);
        line.and_then(|line| line.get(1)).map_or("", String::as_str)
    };
    let mut list: Vec<Zone> = lines(zones)
        .iter()
        .filter_map(|line| Some((line.first()?, line.get(2)?)))
        .filter(|(_, id)| is_zone_name(id))
        .map(|(code, id)| Zone::new(id, country(code)))
        .collect();
    list.push(Zone::new("UTC", ""));
    list.sort_by_cached_key(|zone| fold(&zone.city()));
    list
}

/// The first `most` zones for `typed`, as places in `zones`: those whose
/// city begins with it, then those where a word does.
pub(crate) fn find(zones: &[Zone], typed: &str, most: usize) -> Vec<usize> {
    let typed = fold(typed);
    let typed = typed.trim();
    if typed.is_empty() {
        return Vec::new();
    }
    let rank = |zone: &Zone| {
        if fold(&zone.city()).starts_with(typed) {
            Some(0)
        } else if format!(" {}", zone.terms).contains(&format!(" {typed}")) {
            Some(1)
        } else {
            None
        }
    };
    let mut found: Vec<(u8, usize)> = zones
        .iter()
        .enumerate()
        .filter_map(|(at, zone)| Some((rank(zone)?, at)))
        .collect();
    found.sort_unstable();
    found.into_iter().map(|(_, at)| at).take(most).collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn sample() -> Vec<Zone> {
        parse(
            "# comment\nDE\t+5230+01322\tEurope/Berlin\tmost of Germany\nDE\t+4742+00841\tEurope/Busingen\n\
             AT\t+4813+01620\tEurope/Vienna\nCH\t+4723+00832\tEurope/Zurich\nJP\t+35+139\tAsia/Tokyo\n\
             AR\t-3436-05827\tAmerica/Argentina/Buenos_Aires\nXX\tbroken\nXX\t+0+0\t../passwd\n",
            "# comment\nDE\tGermany\nAT\tAustria\nCH\tSwitzerland\nJP\tJapan\nAR\tArgentina\n",
        )
    }

    fn ids(typed: &str) -> Vec<String> {
        let zones = sample();
        let found = find(&zones, typed, 8);
        found.into_iter().map(|at| zones[at].id.clone()).collect()
    }

    #[test]
    fn places_are_found_by_city_country_and_german_name() {
        assert_eq!(sample().len(), 7);
        assert_eq!(ids("berl"), ["Europe/Berlin"]);
        assert_eq!(ids("München"), ["Europe/Berlin"]);
        assert_eq!(ids("germany"), ["Europe/Berlin", "Europe/Busingen"]);
        assert_eq!(ids("Zürich"), ["Europe/Zurich"]);
        assert_eq!(ids("Wien"), ["Europe/Vienna"]);
        assert_eq!(ids("vienna"), ["Europe/Vienna"]);
        assert_eq!(ids("buenos aires"), ["America/Argentina/Buenos_Aires"]);
        assert_eq!(ids("utc"), ["UTC"]);
        assert!(ids(" ").is_empty() && ids("erlin").is_empty());
        assert_eq!(find(&sample(), "e", 2).len(), 2);
    }

    #[test]
    fn zones_have_readable_names() {
        let label = |id| Zone::new(id, "").label();
        assert_eq!(label("Europe/Vienna"), "Wien · Europa");
        assert_eq!(label("America/New_York"), "New York · Amerika");
        assert_eq!(
            label("America/Argentina/Buenos_Aires"),
            "Buenos Aires, Argentina · Amerika"
        );
        assert_eq!(label("UTC"), "UTC");
    }
}
