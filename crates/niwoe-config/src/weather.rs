//! The weather in the bar: off until the user turns it on and names a place.

/// A place on the map. Hundredths of a degree, about a kilometre: finer
/// than any forecast, and nobody learns the house.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeatherPlace {
    pub name: String,
    /// South and west are below zero.
    pub north: i32,
    pub east: i32,
}

impl WeatherPlace {
    /// `None` when there is no such place on the earth.
    pub fn new(name: &str, north: i32, east: i32) -> Option<WeatherPlace> {
        let name = name.trim();
        let there = north.abs() <= 9_000 && east.abs() <= 18_000;
        (there && !name.is_empty()).then(|| WeatherPlace {
            name: name.into(),
            north,
            east,
        })
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Weather {
    pub on: bool,
    pub place: Option<WeatherPlace>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::NiwoeConfig;

    #[test]
    fn nothing_is_asked_until_the_user_says_so() {
        assert_eq!(Weather::default(), NiwoeConfig::default().general.weather);
        assert!(!Weather::default().on);
    }

    #[test]
    fn a_place_survives_the_file() {
        let place = WeatherPlace::new("L'Aquila \"Nord\"", 4_235, -1_340);
        let weather = Weather { on: true, place };
        let text = NiwoeConfig::with_weather("[general]\ntheme = \"dark\"\n", &weather);
        let read = NiwoeConfig::parse(&text).unwrap();
        assert_eq!(read.general.weather, weather);
        let off = Weather {
            on: false,
            ..weather
        };
        let text = NiwoeConfig::with_weather(&text, &off);
        assert_eq!(NiwoeConfig::parse(&text).unwrap().general.weather, off);
    }

    #[test]
    fn a_place_off_the_map_is_none() {
        assert_eq!(WeatherPlace::new("x", 9_001, 0), None);
        assert_eq!(WeatherPlace::new(" ", 0, 0), None);
    }
}
