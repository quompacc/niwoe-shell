//! "Dieses Gerät": fixed facts about the machine in one quiet card.
use super::*;

pub(super) fn draw_device(pm: &mut PixmapMut<'_>, rect: Rect, parts: &[(Part, String)], ink: &Ink) {
    fill(pm, rect, ink.fill, H.tile_radius);
    outline(pm, rect, ink.border, H.tile_radius, Controls::BORDER as f32);
    let pad = H.device_padding;
    let columns = H.device_columns;
    let cell_w = (rect.width - 2 * pad - (columns - 1) * GAP) / columns;
    let icon = Controls::SYMBOL_SIZE as i32;
    for (i, (part, value)) in parts.iter().take(columns as usize).enumerate() {
        let x = rect.x + pad + i as i32 * (cell_w + GAP);
        let symbol = match part {
            Part::Processor => Symbol::Processor,
            Part::Graphics => Symbol::Graphics,
            Part::Memory => Symbol::Memory,
            Part::Disk => Symbol::Disk,
            Part::System => Symbol::Monitor,
        };
        draw_symbol(pm, symbol, x, rect.y + pad, icon, ink.dim);
        let text_x = x + icon + SMALL_GAP * 2;
        let room = x + cell_w - text_x;
        let line = |n: i32| Rect {
            x: text_x,
            y: rect.y + pad + n * (CAPTION as i32 + SMALL_GAP + 1),
            width: room,
            height: CAPTION as i32 + SMALL_GAP,
        };
        text_at(pm, part.label(), text_x, line(0), CAPTION, ink.dim);
        let (first, second) = wrap_two(value, room, CAPTION + 1.0);
        text_at(pm, &first, text_x, line(1), CAPTION + 1.0, ink.text);
        if !second.is_empty() {
            text_at(pm, &second, text_x, line(2), CAPTION + 1.0, ink.text);
        }
    }
}

/// Split at a word so the first line fits; the second is cut with "…".
fn wrap_two(text: &str, width: i32, size: f32) -> (String, String) {
    if measure_text(text, size).0 <= width {
        return (text.to_string(), String::new());
    }
    let mut split = 0;
    for (i, c) in text.char_indices() {
        if c == ' ' && measure_text(&text[..i], size).0 <= width {
            split = i;
        }
    }
    if split == 0 {
        return (truncate_to_fit(text, width, size), String::new());
    }
    let rest = text[split..].trim_start().trim_start_matches("· ");
    (
        text[..split].trim_end_matches(" ·").to_string(),
        truncate_to_fit(rest, width, size),
    )
}
