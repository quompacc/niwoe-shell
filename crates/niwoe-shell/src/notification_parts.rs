//! The picture and the action buttons of a notification (approved draft
//! of the screenshot tool, "Danach"): the picture fills the card's width
//! with rounded corners, the buttons sit in a row below the text, the
//! first in the accent as the main choice. The keyboard reaches the
//! buttons in the open history.
//!
//! The picture arrives decoded and scaled (`notifications::preview`);
//! painting only copies it.

use niwoe_tokens::{Notifications as Tokens, Typography};
use niwoe_ui::{
    effect::{
        measure_text, paint_fill, paint_focus, paint_text, rounded_rect_path, truncate_to_fit,
    },
    paint::Rect,
    style::Color,
    Theme,
};
use tiny_skia::{FillRule, FilterQuality, Paint, Pattern, PixmapMut, SpreadMode, Transform};

use crate::notification_view::NoteHit;
use crate::notifications::state::{Action, Preview};

const T: Tokens = Tokens::DEFAULT;
const LABEL: f32 = Typography::DEFAULT.caption_size as f32;

/// Room the picture takes in a toast, with the gap below it.
pub(crate) fn preview_height(preview: Option<&Preview>) -> i32 {
    preview.map_or(0, |p| p.size().1 + T.row_gap)
}

/// Room a row of buttons takes, with the gap above it.
pub(crate) fn actions_height(actions: &[Action]) -> i32 {
    if actions.is_empty() {
        0
    } else {
        T.row_gap + T.action_height
    }
}

/// Paint the picture centred in `width` from `y`; returns the height used.
pub(crate) fn paint_preview(
    canvas: &mut PixmapMut<'_>,
    x: i32,
    y: i32,
    width: i32,
    preview: &Preview,
) -> i32 {
    let pixmap = preview.pixmap();
    let (w, h) = preview.size();
    let area = Rect {
        x: x + (width - w).max(0) / 2,
        y,
        width: w,
        height: h,
    };
    let Some(path) = rounded_rect_path(area, T.preview_radius.min(h / 2).min(w / 2)) else {
        return 0;
    };
    // On whole physical pixels: a raster of this scale is only copied.
    let Some(path) = path.transform(niwoe_ui::scale::transform()) else {
        return 0;
    };
    let target = niwoe_ui::scale::rect(area);
    let fit = (
        target.width as f32 / pixmap.width() as f32,
        target.height as f32 / pixmap.height() as f32,
    );
    let paint = Paint {
        shader: Pattern::new(
            pixmap.as_ref(),
            SpreadMode::Pad,
            if fit == (1.0, 1.0) {
                FilterQuality::Nearest
            } else {
                FilterQuality::Bilinear
            },
            1.0,
            Transform::from_row(fit.0, 0.0, 0.0, fit.1, target.x as f32, target.y as f32),
        ),
        anti_alias: true,
        ..Paint::default()
    };
    canvas.fill_path(
        &path,
        &paint,
        FillRule::Winding,
        Transform::identity(),
        None,
    );
    h + T.row_gap
}

/// Paint the buttons of notification `id` in a row from `y` (after the
/// gap) and add their click targets; `focus` is the index the keyboard is
/// on.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_actions(
    canvas: &mut PixmapMut<'_>,
    x: i32,
    y: i32,
    width: i32,
    id: u32,
    actions: &[Action],
    focus: Option<usize>,
    theme: &Theme,
    hits: &mut Vec<(crate::Rect, NoteHit)>,
) {
    let count = actions.len().min(T.max_actions) as i32;
    if count == 0 {
        return;
    }
    let p = theme.palette;
    let top = y + T.row_gap;
    // Each button as wide as its label, all of them sharing the row when
    // the labels are long.
    let share = (width - (count - 1) * T.action_gap) / count;
    let mut left = x;
    for (index, action) in actions.iter().take(count as usize).enumerate() {
        let natural = measure_text(&action.label, LABEL).0 + 2 * T.action_padding;
        let button = Rect {
            x: left,
            y: top,
            width: natural.min(share).max(T.action_height),
            height: T.action_height,
        };
        let (fill, text) = if index == 0 {
            (p.accent, niwoe_tokens::contrast_text(p.accent))
        } else {
            let t = p.text;
            (Color::rgba(t.r, t.g, t.b, T.entry_fill_alpha * 2), p.text)
        };
        if let Some(path) = rounded_rect_path(button, button.height / 2) {
            paint_fill(canvas, &path, fill);
        }
        let label = truncate_to_fit(&action.label, button.width - 2 * T.action_padding, LABEL);
        let (label_w, label_h) = measure_text(&label, LABEL);
        paint_text(
            canvas,
            &label,
            button.x + (button.width - label_w) / 2,
            button.y + (button.height + label_h) / 2,
            LABEL,
            text,
        );
        if focus == Some(index) {
            paint_focus(canvas, button, p.border_focus(), button.height / 2);
        }
        hits.push((
            crate::Rect {
                x: button.x,
                y: button.y,
                w: button.width,
                h: button.height,
            },
            NoteHit::Action(id, index as u8),
        ));
        left += button.width + T.action_gap;
    }
}

/// The actions of the shell's file notices: "open" starts the default
/// program for `file` (GIO follows `mimeapps.list`), "folder" the file
/// manager in its folder. The program and its arguments.
pub(crate) fn open_command(key: &str, file: &std::path::Path) -> Option<(String, Vec<String>)> {
    match key {
        "open" => Some((
            "gio".to_string(),
            vec!["open".to_string(), file.to_string_lossy().into_owned()],
        )),
        "folder" => {
            let dir = file.parent()?;
            Some(crate::default_apps::pick_file_manager_at(
                dir.to_string_lossy().into_owned(),
            ))
        }
        _ => None,
    }
}

/// The next action button for Tab (`forward`) or Shift+Tab, in reading
/// order of the painted targets; wraps around.
pub(crate) fn next_focus(
    hits: &[(crate::Rect, NoteHit)],
    current: Option<(u32, usize)>,
    forward: bool,
) -> Option<(u32, usize)> {
    let buttons: Vec<(u32, usize)> = hits
        .iter()
        .filter_map(|(_, hit)| match hit {
            NoteHit::Action(id, index) => Some((*id, usize::from(*index))),
            _ => None,
        })
        .collect();
    if buttons.is_empty() {
        return None;
    }
    let at = current.and_then(|c| buttons.iter().position(|b| *b == c));
    let next = match (at, forward) {
        (None, true) => 0,
        (None, false) => buttons.len() - 1,
        (Some(i), true) => (i + 1) % buttons.len(),
        (Some(i), false) => (i + buttons.len() - 1) % buttons.len(),
    };
    Some(buttons[next])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect() -> crate::Rect {
        crate::Rect {
            x: 0,
            y: 0,
            w: 1,
            h: 1,
        }
    }

    #[test]
    fn tab_walks_the_buttons_in_order_and_wraps() {
        let hits = vec![
            (rect(), NoteHit::Card),
            (rect(), NoteHit::Action(7, 0)),
            (rect(), NoteHit::Action(7, 1)),
            (rect(), NoteHit::Remove(7)),
            (rect(), NoteHit::Action(3, 0)),
        ];
        assert_eq!(next_focus(&hits, None, true), Some((7, 0)));
        assert_eq!(next_focus(&hits, None, false), Some((3, 0)));
        assert_eq!(next_focus(&hits, Some((7, 1)), true), Some((3, 0)));
        assert_eq!(next_focus(&hits, Some((3, 0)), true), Some((7, 0)));
        assert_eq!(next_focus(&hits, Some((7, 0)), false), Some((3, 0)));
        // A button that went away starts the walk again.
        assert_eq!(next_focus(&hits, Some((9, 0)), true), Some((7, 0)));
        assert_eq!(next_focus(&hits[..1], None, true), None);
    }
}
