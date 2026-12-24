//! The volume, shown for a moment over the lower edge whenever it changes:
//! by key, on the headphones, in a program. Its slider can be dragged.

use std::cell::Cell;

use niwoe_config::ThemeConfig;
use niwoe_i18n::t;
use niwoe_tokens::Osd;
use niwoe_ui::effect::{measure_text, truncate_to_fit};

use crate::{
    audio::AudioSnapshot,
    card_parts::{hit, rect, slider, slider_value, status_icon, BODY, CAPTION},
    glass_kit::{text_at, Ink},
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
    draw_card_body(painter, theme);
    SLIDER.set(None);
    let ink = Ink::new(&crate::ui::tokens::glass_theme_from_config(theme), theme).bgra();
    let Some(mut pm) = painter.pixmap() else {
        return;
    };
    let pm = &mut pm;
    let device = audio.default_output.as_ref();
    let muted = device.is_none_or(|device| device.muted);
    let volume = device.and_then(|device| device.volume_percent);

    let icon = rect(O.padding, O.padding, O.icon_width, O.height - 2 * O.padding);
    let color = if muted { ink.dim } else { ink.text };
    status_icon(pm, Symbol::Audio(muted || volume == Some(0)), icon, color);

    let x = icon.x + icon.width;
    let room = O.width - O.padding - x;
    let name = device.map_or(t!("No audio output"), |device| device.name.as_str());
    let line = rect(x, O.padding, room, O.name_height);
    let shown = truncate_to_fit(name, room, CAPTION);
    text_at(pm, &shown, x, line, CAPTION, ink.dim);

    let y = line.y + line.height;
    let track = rect(x, y, room - O.value_width, O.slider_height);
    slider(pm, &ink, track, volume.unwrap_or(0), muted);
    let value = match volume {
        Some(_) if muted => t!("Muted").to_owned(),
        Some(volume) => format!("{volume} %"),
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
    if volume.is_some() {
        SLIDER.set(Some(hit(track)));
    }
}

/// The volume under a pointer at `x` of the card.
pub(crate) fn volume_at(x: f64) -> Option<u8> {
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
        assert_eq!(volume_at(0.0), Some(0));
        assert_eq!(volume_at(f64::from(O.width)), Some(100));
        let middle = O.padding + O.icon_width;
        let middle = middle + (O.width - O.padding - O.value_width - middle) / 2;
        assert_eq!(volume_at(f64::from(middle)), Some(50));
        paint(&theme, &AudioSnapshot::unavailable());
        assert_eq!(volume_at(100.0), None);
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
