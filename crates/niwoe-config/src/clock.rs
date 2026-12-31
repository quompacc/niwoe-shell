//! How the time is written, and what the panel's clock shows beside it.

/// The date beside the time in the panel.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PanelDate {
    None,
    Date,
    #[default]
    Weekday,
}

impl PanelDate {
    pub const ALL: [PanelDate; 3] = [PanelDate::None, PanelDate::Date, PanelDate::Weekday];

    /// As in `config.toml`.
    pub fn key(self) -> &'static str {
        match self {
            PanelDate::None => "none",
            PanelDate::Date => "date",
            PanelDate::Weekday => "weekday",
        }
    }

    pub fn from_key(key: &str) -> PanelDate {
        let known = Self::ALL.into_iter().find(|date| date.key() == key);
        known.unwrap_or_default()
    }
}

/// The user's choices on the page "Time and weather".
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ClockStyle {
    /// "3:05 PM" instead of "15:05".
    pub twelve_hours: bool,
    pub panel_date: PanelDate,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_survive_the_file() {
        for date in PanelDate::ALL {
            assert_eq!(PanelDate::from_key(date.key()), date);
        }
        assert_eq!(PanelDate::from_key("?"), PanelDate::Weekday);
        let read = |text: &str| crate::NiwoeConfig::parse(text).unwrap().general.clock;
        assert_eq!(read(""), ClockStyle::default());
        let text = "[general]\ntwelve_hours = true\npanel_date = \"date\"\n";
        let want = ClockStyle {
            twelve_hours: true,
            panel_date: PanelDate::Date,
        };
        assert_eq!(read(text), want);
    }
}
