//! Why a printer does not print, from `lpstat -l -p`: the keywords printers
//! send (RFC 8011, "printer-state-reasons") and the words of CUPS.

use niwoe_i18n::t;
use std::collections::HashMap;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Trouble {
    /// The keywords without "-error", "-warning" and "-report".
    reasons: Vec<String>,
    /// What CUPS adds in words, in English or by the printer.
    message: String,
}

/// By printer; those without trouble are left out.
pub(super) fn parse(listing: &str) -> HashMap<String, Trouble> {
    let mut found: HashMap<String, Trouble> = HashMap::new();
    let mut current = None;
    let mut first = false;
    for line in listing.lines() {
        if let Some(rest) = line.strip_prefix("printer ") {
            current = rest.split_whitespace().next().map(str::to_string);
            first = true;
            continue;
        }
        let Some(name) = &current else { continue };
        let line = line.trim();
        // The message stands right below the printer, before the fields.
        if std::mem::take(&mut first)
            && !line.starts_with("Form mounted")
            && line != "reason unknown"
            && !line.is_empty()
        {
            found.entry(name.clone()).or_default().message = line.chars().take(120).collect();
        }
        if let Some(alerts) = line.strip_prefix("Alerts:") {
            for alert in alerts.split_whitespace().filter(|alert| *alert != "none") {
                let word = ["-error", "-warning", "-report"]
                    .iter()
                    .find_map(|end| alert.strip_suffix(end))
                    .unwrap_or(alert);
                let trouble = found.entry(name.clone()).or_default();
                if !trouble.reasons.iter().any(|r| r == word) {
                    trouble.reasons.push(word.to_string());
                }
            }
        }
    }
    found
}

fn known(reason: &str) -> Option<&'static str> {
    Some(match reason {
        "media-empty" | "media-needed" | "input-tray-missing" => t!("No paper"),
        "media-low" => t!("Little paper left"),
        "media-jam" => t!("Paper jam"),
        "toner-empty" | "marker-supply-empty" => t!("Ink or toner is empty"),
        "toner-low" | "marker-supply-low" => t!("Ink or toner is running low"),
        "door-open" | "cover-open" | "interlock-open" => t!("A cover is open"),
        "marker-waste-full" => t!("The waste container is full"),
        "output-area-full" => t!("The output tray is full"),
        "offline" | "shutdown" | "timed-out" | "connecting-to-device" => {
            t!("The printer does not answer")
        }
        "paused" | "moving-to-paused" => t!("Paused"),
        "cups-missing-filter" | "cups-insecure-filter" => t!("The printer driver is missing"),
        _ => return None,
    })
}

impl Trouble {
    /// For people: what is known in their language, else what CUPS says.
    pub(crate) fn text(&self) -> Option<String> {
        let mut said: Vec<&str> = Vec::new();
        for text in self.reasons.iter().filter_map(|reason| known(reason)) {
            if !said.contains(&text) {
                said.push(text);
            }
        }
        if !said.is_empty() {
            return Some(said.join(", "));
        }
        (!self.message.is_empty()).then(|| self.message.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reason_is_said_and_no_trouble_says_nothing() {
        let found = parse(
            "printer Office is idle.  enabled since Mon\n\tForm mounted:\n\tAlerts: none\n\
             printer Empty now printing Empty-3.  enabled since Mon\n\tForm mounted:\n\tAlerts: media-empty-error media-needed toner-low-warning\n\
             printer Gone disabled since Mon -\n\tThe printer is not responding.\n\tForm mounted:\n\tAlerts: x-vendor-7-error\n\
             printer Off disabled since Mon -\n\treason unknown\n\tAlerts: paused\n",
        );
        assert!(!found.contains_key("Office"));
        let text = |name: &str| found[name].text().unwrap();
        assert_eq!(
            text("Empty"),
            "Kein Papier, Tinte oder Toner geht zur Neige"
        );
        assert_eq!(text("Gone"), "The printer is not responding.");
        assert_eq!(text("Off"), "Angehalten");
        assert_eq!(Trouble::default().text(), None);
    }
}
