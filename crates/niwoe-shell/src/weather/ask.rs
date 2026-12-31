//! The two questions to Open-Meteo and what its answers say. They come from
//! the net: whatever is missing or out of range makes no report.

use niwoe_config::WeatherPlace;
use serde_json::Value;

use super::{Day, Found, Report, Sky};

const LONGEST: usize = 64 * 1024;
/// Days in the card, and places in the list of the settings.
pub(crate) const DAYS: usize = 5;
const PLACES: usize = crate::clock_settings::FOUND_IDS.len();
/// Longest name taken from the service.
const NAME: usize = 60;

pub(super) fn report(place: &WeatherPlace) -> Option<Report> {
    parse_report(&niwoe_sys::page::read(&report_address(place), LONGEST)?)
}

fn report_address(place: &WeatherPlace) -> String {
    let part = |hundredths: i32| f64::from(hundredths) / 100.0;
    format!(
        "https://api.open-meteo.com/v1/forecast?latitude={:.2}&longitude={:.2}\
         &current=temperature_2m,weather_code,is_day\
         &daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max\
         &timezone=auto&forecast_days={DAYS}",
        part(place.north),
        part(place.east)
    )
}

pub(super) fn places(typed: &str, language: &str) -> Option<Vec<Found>> {
    parse_places(&niwoe_sys::page::read(
        &places_address(typed, language),
        LONGEST,
    )?)
}

fn places_address(typed: &str, language: &str) -> String {
    let name: String = typed
        .trim()
        .bytes()
        .map(|b| match b {
            b if b.is_ascii_alphanumeric() => char::from(b).to_string(),
            b => format!("%{b:02X}"),
        })
        .collect();
    format!(
        "https://geocoding-api.open-meteo.com/v1/search?name={name}&count={PLACES}\
         &language={language}&format=json"
    )
}

/// Whole degrees between the coldest and the hottest there ever was.
fn whole(value: &Value) -> Option<i32> {
    let value = value.as_f64()?.round();
    (-99.0..=99.0).contains(&value).then_some(value as i32)
}

fn small(value: &Value) -> Option<u8> {
    value
        .as_f64()
        .filter(|v| (0.0..=100.0).contains(v))
        .map(|v| v.round() as u8)
}

fn date(text: &str) -> Option<(i32, u8, u8)> {
    let mut parts = text.splitn(3, '-');
    let year = parts.next()?.parse().ok()?;
    let (month, day) = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
    Some((year, month, day))
}

fn parse_report(text: &str) -> Option<Report> {
    let all: Value = serde_json::from_str(text).ok()?;
    let (now, daily) = (&all["current"], &all["daily"]);
    let days = daily["time"].as_array()?.iter().take(DAYS).enumerate();
    let days = days.map_while(|(i, day)| {
        Some(Day {
            date: date(day.as_str()?)?,
            sky: Sky(small(&daily["weather_code"][i])?),
            high: whole(&daily["temperature_2m_max"][i])?,
            low: whole(&daily["temperature_2m_min"][i])?,
            wet: small(&daily["precipitation_probability_max"][i]),
        })
    });
    Some(Report {
        temperature: whole(&now["temperature_2m"])?,
        sky: Sky(small(&now["weather_code"])?),
        night: now["is_day"].as_f64() == Some(0.0),
        days: days.collect(),
    })
}

fn parse_places(text: &str) -> Option<Vec<Found>> {
    let all: Value = serde_json::from_str(text).ok()?;
    // Without any the service leaves the list out.
    let Some(results) = all["results"].as_array() else {
        return all.is_object().then(Vec::new);
    };
    let word = |value: &Value| -> String {
        let text = value.as_str().unwrap_or_default().chars();
        text.filter(|c| !c.is_control()).take(NAME).collect()
    };
    let hundredths = |value: &Value| Some((value.as_f64()? * 100.0).round() as i32);
    let found = results.iter().filter_map(|one| {
        let (north, east) = (
            hundredths(&one["latitude"])?,
            hundredths(&one["longitude"])?,
        );
        let region = [word(&one["admin1"]), word(&one["country"])];
        Some(Found {
            place: WeatherPlace::new(&word(&one["name"]), north, east)?,
            region: region
                .into_iter()
                .filter(|r| !r.is_empty())
                .collect::<Vec<_>>()
                .join(", "),
        })
    });
    Some(found.take(PLACES).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    // As answered on 31.12.2026, shortened.
    const REPORT: &str = r#"{"latitude":53.55673,"current":{"time":"2026-12-31T15:15",
        "temperature_2m":-0.4,"weather_code":1,"is_day":0},
        "daily":{"time":["2026-12-31","2027-01-01","2027-01-02"],"weather_code":[80,80,71],
        "temperature_2m_max":[7.3,5.0,4.1],"temperature_2m_min":[3.9,1.1,-0.8],
        "precipitation_probability_max":[93,null,90]}}"#;
    const PLACES: &str = r#"{"results":[{"name":"Hamburg","latitude":53.55073,
        "longitude":9.99302,"country":"Deutschland","admin1":"Hamburg"},
        {"name":"Weit weg","latitude":530.0,"longitude":1.0},{"name":"Ohne Ort"},
        {"name":"Boa\nVista","latitude":2.81972,"longitude":-60.67333}]}"#;

    #[test]
    fn a_report_is_read() {
        let report = parse_report(REPORT).unwrap();
        assert_eq!((report.temperature, report.night), (0, true));
        assert_eq!(report.days.len(), 3);
        assert_eq!(report.days[0].date, (2026, 12, 31));
        assert_eq!((report.days[2].high, report.days[2].low), (4, -1));
        assert_eq!((report.days[0].wet, report.days[1].wet), (Some(93), None));
        for bad in ["", "[]", "{}", r#"{"error":true,"reason":"x"}"#] {
            assert_eq!(parse_report(bad), None, "{bad}");
        }
        let hot = REPORT.replace("-0.4", "4000");
        assert_eq!(parse_report(&hot), None);
    }

    #[test]
    fn places_are_read_and_wrong_ones_left_out() {
        let found = parse_places(PLACES).unwrap();
        let names: Vec<_> = found.iter().map(|f| f.place.name.as_str()).collect();
        assert_eq!(names, ["Hamburg", "BoaVista"]);
        assert_eq!((found[0].place.north, found[0].place.east), (5355, 999));
        assert_eq!(found[0].region, "Hamburg, Deutschland");
        assert_eq!(found[1].place.east, -6067);
        assert_eq!(parse_places(r#"{"generationtime_ms":0.5}"#), Some(vec![]));
        assert_eq!(parse_places("no json"), None);
    }

    #[test]
    fn the_questions_say_nothing_but_the_place() {
        let place = WeatherPlace::new("Boa Vista", 282, -6067).unwrap();
        let address = report_address(&place);
        assert!(address.contains("latitude=2.82&longitude=-60.67&"));
        assert!(!address.contains("Boa") && !address.contains(' '));
        let search = places_address(" Bad Tölz&x=1 ", "de");
        assert!(search.contains("name=Bad%20T%C3%B6lz%26x%3D1&count="));
    }

    #[test]
    #[ignore = "asks the real service; run by hand"]
    fn the_service_answers() {
        let found = places("Hamburg", "de").unwrap();
        println!("{found:?}\n{:?}", report(&found[0].place).unwrap());
    }
}
