/// Keyboard, mouse and touchpad, as chosen on the "Tastatur und Maus" page.
///
/// Every field is optional: only what the user picked is written to niri's
/// `generated/input.kdl`, everything else stays as in their own niri config.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct InputConfig {
    /// xkb layout, e.g. "de".
    pub keyboard_layout: Option<String>,
    /// Its xkb variant, e.g. "nodeadkeys"; the installer writes it.
    pub keyboard_variant: Option<String>,
    /// Milliseconds before a held key repeats.
    pub repeat_delay: Option<u32>,
    /// Repeats per second.
    pub repeat_rate: Option<u32>,
    /// libinput pointer acceleration, -1.0 to 1.0.
    pub mouse_speed: Option<f64>,
    pub touchpad_speed: Option<f64>,
    pub touchpad_tap: Option<bool>,
    pub touchpad_natural_scroll: Option<bool>,
}

impl InputConfig {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// The `[input]` section, without a leading blank line.
    fn to_toml(&self) -> String {
        let mut out = String::from("[input]\n");
        if let Some(layout) = &self.keyboard_layout {
            out.push_str(&format!("keyboard_layout = {layout:?}\n"));
        }
        if let Some(variant) = &self.keyboard_variant {
            out.push_str(&format!("keyboard_variant = {variant:?}\n"));
        }
        let numbers = [
            ("repeat_delay", self.repeat_delay.map(|v| v.to_string())),
            ("repeat_rate", self.repeat_rate.map(|v| v.to_string())),
            ("mouse_speed", self.mouse_speed.map(toml_float)),
            ("touchpad_speed", self.touchpad_speed.map(toml_float)),
            ("touchpad_tap", self.touchpad_tap.map(|v| v.to_string())),
            (
                "touchpad_natural_scroll",
                self.touchpad_natural_scroll.map(|v| v.to_string()),
            ),
        ];
        for (key, value) in numbers {
            if let Some(value) = value {
                out.push_str(&format!("{key} = {value}\n"));
            }
        }
        out
    }
}

/// TOML needs a decimal point to read a float back as one.
fn toml_float(value: f64) -> String {
    let text = format!("{value}");
    if text.contains('.') {
        text
    } else {
        format!("{text}.0")
    }
}

impl NiwoeConfig {
    /// Replace the `[input]` section of config.toml.
    pub fn save_input(input: &InputConfig) {
        let config_path = config_directory().join("config.toml");
        let raw = fs::read_to_string(&config_path).unwrap_or_default();
        let mut out = strip_toml_section(&raw, "input");
        if !input.is_empty() {
            if !out.ends_with('\n') && !out.is_empty() {
                out.push('\n');
            }
            out.push('\n');
            out.push_str(&input.to_toml());
        }
        if let Some(parent) = config_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Err(e) = write_atomic(&config_path, out.as_bytes()) {
            warn!("Failed to write input settings to config: {}", e);
        } else {
            info!("Saved input settings {:?} to {:?}", input, config_path);
        }
    }
}

#[cfg(test)]
mod input_tests {
    use super::*;

    #[test]
    fn input_round_trips_through_toml() {
        let input = InputConfig {
            keyboard_layout: Some("de".into()),
            keyboard_variant: Some("nodeadkeys".into()),
            repeat_delay: Some(400),
            repeat_rate: None,
            mouse_speed: Some(0.0),
            touchpad_speed: Some(-0.5),
            touchpad_tap: Some(true),
            touchpad_natural_scroll: Some(false),
        };
        let raw = format!("[general]\ntheme = \"dark\"\n\n{}", input.to_toml());
        let config = NiwoeConfig::parse(&raw).unwrap();
        assert_eq!(config.input, input);
        assert_eq!(config.general.theme, "dark");
    }

    #[test]
    fn missing_section_means_nothing_chosen() {
        assert!(NiwoeConfig::parse("").unwrap().input.is_empty());
    }
}
