//! Keys drawn as small caps: the Hub's page "Tastenkürzel" and the
//! shortcuts in its search results. Quiet fill and glass rim like the
//! Hub's tiles; sizes from `niwoe_tokens::Keycap`.
use crate::glass_kit::{fill, outline, text_at, with_alpha, Ink};
use niwoe_tokens::{Controls, Keycap};
use niwoe_ui::{effect::measure_text, paint::Rect};
use tiny_skia::PixmapMut;

const K: Keycap = Keycap::DEFAULT;
const SIZE: f32 = K.text_size as f32;

fn cap_width(label: &str) -> i32 {
    (measure_text(label, SIZE).0 + 2 * K.pad_x).max(K.min_width)
}

/// The width of a row of caps.
pub(crate) fn width(keys: &[String]) -> i32 {
    let caps: i32 = keys.iter().map(|k| cap_width(k)).sum();
    caps + K.gap * (keys.len() as i32 - 1).max(0)
}

/// Draw `keys` so the last cap ends at `right`, centered in `row`.
pub(crate) fn draw(pm: &mut PixmapMut<'_>, keys: &[String], right: i32, row: Rect, ink: &Ink) {
    let mut x = right - width(keys);
    let y = row.y + (row.height - K.height) / 2;
    for key in keys {
        let w = cap_width(key);
        let cap = Rect {
            x,
            y,
            width: w,
            height: K.height,
        };
        fill(pm, cap, with_alpha(ink.text, K.fill_alpha), K.radius);
        outline(pm, cap, ink.border, K.radius, Controls::BORDER as f32);
        let label_w = measure_text(key, SIZE).0;
        text_at(pm, key, x + (w - label_w) / 2, cap, SIZE, ink.text);
        x += w + K.gap;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caps_grow_with_their_label_and_keep_a_minimum() {
        assert_eq!(width(&[",".into()]), K.min_width);
        let one = width(&["Q".into()]);
        assert!(one >= K.min_width);
        let two = width(&["Q".into(), "Q".into()]);
        assert_eq!(two, 2 * one + K.gap);
        assert!(width(&["Umschalt".into()]) > K.min_width);
        assert_eq!(width(&[]), 0);
    }
}
