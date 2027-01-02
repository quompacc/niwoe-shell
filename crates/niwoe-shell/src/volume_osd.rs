//! The volume, shown for a moment over the lower edge whenever it changes:
//! by key, on the headphones, in a program. Its slider can be dragged.
//! The light of a built-in screen is shown the same way.

use std::cell::Cell;

use niwoe_config::ThemeConfig;
use niwoe_i18n::t;
use niwoe_tokens::Osd;
use niwoe_ui::effect::{measure_text, truncate_to_fit};

use crate::{
    audio::AudioSnapshot,
    card_parts::{hit, rect, slider, slider_value, status_icon, BODY, CAPTION},
    glass_kit::text_at,
    panel_view::status_symbols::Symbol,
    popup_card::draw_card_body,
    Painter, Rect,
};

const O: Osd = Osd::DEFAULT;

thread_local! {
    /// Where the slider was drawn last.
    static SLIDER: Cell<Option<Rect>> = const { Cell::new(None) };
}

pub(crate) fn draw(painter: &mut Painter<'_>, theme: &ThemeConfig, audio: &AudioSnapshot) {
    let device = audio.default_output.as_ref();
    let muted = device.is_none_or(|device| device.muted);
    let volume = device.and_then(|device| device.volume_percent);
    let shown = Shown {
        symbol: Symbol::Audio(muted || volume == Some(0)),
        name: device.map_or(t!("No audio output"), |device| device.name.as_str()),
        percent: volume,
        muted,
    };
    draw_level(painter, theme, &shown);
}

/// The light of the built-in screen, after its keys.
pub(crate) fn draw_brightness(painter: &mut Painter<'_>, theme: &ThemeConfig, percent: Option<u8>) {
    let shown = Shown {
        symbol: Symbol::Brightness,
        name: t!("Brightness"),
        percent,
        muted: false,
    };
    draw_level(painter, theme, &shown);
}

struct Shown<'a> {
    symbol: Symbol,
    name: &'a str,
    percent: Option<u8>,
    muted: bool,
}

/// A symbol, a name, and below it a slider with its value.
fn draw_level(painter: &mut Painter<'_>, theme: &ThemeConfig, shown: &Shown<'_>) {
    draw_card_body(painter, theme);
    SLIDER.set(None);
    let ink = crate::glass_kit::bgra(crate::glass_kit::ink(
        &crate::ui::tokens::glass_theme_from_config(theme),
        theme,
    ));
    let Some(mut pm) = painter.pixmap() else {
        return;
    };
    let pm = &mut pm;
    let icon = rect(O.padding, O.padding, O.icon_width, O.height - 2 * O.padding);
    let color = if shown.muted { ink.dim } else { ink.text };
    status_icon(pm, shown.symbol, icon, color);

    let x = icon.x + icon.width;
    let room = O.width - O.padding - x;
    let line = rect(x, O.padding, room, O.name_height);
    let name = truncate_to_fit(shown.name, room, CAPTION);
    text_at(pm, &name, x, line, CAPTION, ink.dim);

    let y = line.y + line.height;
    let track = rect(x, y, room - O.value_width, O.slider_height);
    slider(pm, &ink, track, shown.percent.unwrap_or(0), shown.muted);
    let value = match shown.percent {
        Some(_) if shown.muted => t!("Muted").to_owned(),
        Some(percent) => format!("{percent} %"),
        None => "—".to_owned(),
    };
    let value_x = O.width - O.padding - measure_text(&value, BODY).0;
    text_at(
        pm,
        &value,
        value_x,
        rect(x, y, room, O.slider_height),
        BODY,
        color,
    );
    if shown.percent.is_some() {
        SLIDER.set(Some(hit(track)));
    }
}

/// The microphone, after it was switched off or on.
pub(crate) fn draw_microphone(
    painter: &mut Painter<'_>,
    theme: &ThemeConfig,
    audio: &AudioSnapshot,
) {
    draw_card_body(painter, theme);
    SLIDER.set(None);
    let ink = crate::glass_kit::bgra(crate::glass_kit::ink(
        &crate::ui::tokens::glass_theme_from_config(theme),
        theme,
    ));
    let Some(mut pm) = painter.pixmap() else {
        return;
    };
    let device = audio.default_input.as_ref();
    let muted = device.is_none_or(|device| device.muted);
    let color = if muted { ink.dim } else { ink.text };
    let icon = rect(O.padding, O.padding, O.icon_width, O.height - 2 * O.padding);
    status_icon(&mut pm, Symbol::Microphone(muted), icon, color);

    let x = icon.x + icon.width;
    let room = O.width - O.padding - x;
    let name = device.map_or("", |device| device.name.as_str());
    let line = rect(x, O.padding, room, O.name_height);
    let shown = truncate_to_fit(name, room, CAPTION);
    text_at(&mut pm, &shown, x, line, CAPTION, ink.dim);
    let state = if muted {
        t!("Microphone off")
    } else {
        t!("Microphone on")
    };
    let row = rect(x, line.y + line.height, room, O.slider_height);
    text_at(&mut pm, state, x, row, BODY, ink.text);
}

/// The value under a pointer at `x` of the card.
pub(crate) fn value_at(x: f64) -> Option<u8> {
    SLIDER.get().map(|slider| slider_value(slider, x))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::{AudioDevice, AudioServiceState};

    fn audio(name: &str, volume_percent: Option<u8>, muted: bool) -> AudioSnapshot {
        AudioSnapshot {
            service: AudioServiceState::Running,
            default_output: Some(AudioDevice {
                id: 1,
                name: name.into(),
                volume_percent,
                muted,
                is_default: true,
            }),
            ..AudioSnapshot::unavailable()
        }
    }

    fn paint(theme: &ThemeConfig, audio: &AudioSnapshot) -> Vec<u8> {
        let mut card = vec![0; (O.width * O.height * 4) as usize];
        draw(
            &mut Painter::new(&mut card, O.width, O.height),
            theme,
            audio,
        );
        card
    }

    #[test]
    fn the_slider_follows_the_pointer_and_needs_a_volume() {
        let theme = ThemeConfig::default();
        paint(&theme, &audio("Kopfhörer", Some(40), false));
        assert_eq!(value_at(0.0), Some(0));
        assert_eq!(value_at(f64::from(O.width)), Some(100));
        let middle = O.padding + O.icon_width;
        let middle = middle + (O.width - O.padding - O.value_width - middle) / 2;
        assert_eq!(value_at(f64::from(middle)), Some(50));
        paint(&theme, &AudioSnapshot::unavailable());
        assert_eq!(value_at(100.0), None);
    }

    #[test]
    fn the_light_has_a_slider_of_its_own() {
        let theme = ThemeConfig::default();
        let paint = |percent| {
            let mut card = vec![0; (O.width * O.height * 4) as usize];
            let mut painter = Painter::new(&mut card, O.width, O.height);
            draw_brightness(&mut painter, &theme, percent);
            card
        };
        assert_ne!(paint(Some(30)), paint(Some(80)));
        assert_eq!(value_at(f64::from(O.width)), Some(100));
        paint(None);
        assert_eq!(value_at(100.0), None);
    }

    #[test]
    fn the_microphone_says_whether_it_is_on() {
        let theme = ThemeConfig::default();
        let paint = |muted| {
            let state = AudioSnapshot {
                default_input: audio("Webcam", Some(60), muted).default_output,
                ..AudioSnapshot::unavailable()
            };
            let mut card = vec![0; (O.width * O.height * 4) as usize];
            let mut painter = Painter::new(&mut card, O.width, O.height);
            draw_microphone(&mut painter, &theme, &state);
            card
        };
        assert_ne!(paint(true), paint(false));
        // No slider is left for a drag from the volume before.
        assert_eq!(value_at(100.0), None);
        if let Ok(dir) = std::env::var("NIWOE_OSD_PREVIEW") {
            for muted in [true, false] {
                let mut out = paint(muted);
                let pixels = out.as_chunks_mut::<4>().0;
                pixels.iter_mut().for_each(|pixel| pixel.swap(0, 2));
                let size = tiny_skia::IntSize::from_wh(O.width as u32, O.height as u32);
                let image = tiny_skia::Pixmap::from_vec(out, size.unwrap()).unwrap();
                image
                    .save_png(format!("{dir}/osd-mic-{muted}.png"))
                    .unwrap();
            }
        }
    }

    /// `NIWOE_OSD_PREVIEW=<dir>` writes them on the bare glass colour.
    #[test]
    fn every_state_looks_different() {
        let long = "Family 17h/19h HD Audio Controller Analoges Stereo der Hauptplatine";
        let states = [
            ("40", audio("WH-1000XM4", Some(40), false)),
            ("100", audio(long, Some(100), false)),
            ("0", audio("WH-1000XM4", Some(0), false)),
            ("muted", audio("WH-1000XM4", Some(40), true)),
            ("none", AudioSnapshot::unavailable()),
        ];
        for (mode, theme) in [
            ("dark", ThemeConfig::default()),
            ("light", crate::settings_view::shortcut_tests::light()),
        ] {
            let mut seen = Vec::new();
            for (name, state) in &states {
                let card = paint(&theme, state);
                assert!(!seen.contains(&card), "{name}");
                if let Ok(dir) = std::env::var("NIWOE_OSD_PREVIEW") {
                    let mut out = card.clone();
                    let pixels = out.as_chunks_mut::<4>().0;
                    pixels.iter_mut().for_each(|pixel| pixel.swap(0, 2));
                    let size = tiny_skia::IntSize::from_wh(O.width as u32, O.height as u32);
                    let image = tiny_skia::Pixmap::from_vec(out, size.unwrap()).unwrap();
                    image
                        .save_png(format!("{dir}/osd-{mode}-{name}.png"))
                        .unwrap();
                }
                seen.push(card);
            }
        }
    }
}
