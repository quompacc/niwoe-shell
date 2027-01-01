//! Window identities, never app identities, drive the Hub's window actions.
use crate::wayland::WindowInfo;
use crate::wayland::WorkspaceEntry;
use niwoe_i18n::t;
use niwoe_tokens::{window_picker::WindowPicker as L, Controls, Radius, Spacing, Typography};
use niwoe_ui::{
    effect::{paint_border, paint_fill, paint_text, rounded_rect_path, truncate_to_fit},
    paint::Rect,
};

#[derive(Default)]
pub(crate) struct Picker {
    pub selected: usize,
    pub target_window: Option<String>,
    pub message: String,
}

#[derive(Debug, PartialEq)]
pub(crate) enum Hit {
    Row(usize),
    Move(usize),
    Previous,
    Next,
    Back,
}

pub(crate) fn visible(selected: usize, count: usize) -> std::ops::Range<usize> {
    let start = selected.min(count.saturating_sub(1)) / L::ROWS * L::ROWS;
    start..(start + L::ROWS).min(count)
}

fn card(width: u32, height: u32) -> Rect {
    let card_width = L::WIDTH.min(width as i32 - Spacing::DEFAULT.md * 2);
    let height_card = L::HEADER + L::ROWS as i32 * L::ROW_HEIGHT + L::FOOTER;
    Rect {
        x: (width as i32 - card_width) / 2,
        y: (height as i32 - height_card) / 2,
        width: card_width,
        height: height_card,
    }
}

fn inside(r: Rect, x: i32, y: i32) -> bool {
    x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height
}

pub(crate) fn hit(
    picker: &Picker,
    count: usize,
    width: u32,
    height: u32,
    x: i32,
    y: i32,
) -> Option<Hit> {
    let rect = card(width, height);
    if !inside(rect, x, y) {
        return Some(Hit::Back);
    }
    if y < rect.y + L::HEADER {
        return None;
    }
    let row = ((y - rect.y - L::HEADER) / L::ROW_HEIGHT) as usize;
    if row < L::ROWS {
        let index = visible(picker.selected, count).start + row;
        return (index < count).then(|| {
            if picker.target_window.is_none() && x >= rect.x + rect.width - L::ACTION_WIDTH {
                Hit::Move(index)
            } else {
                Hit::Row(index)
            }
        });
    }
    Some(if x < rect.x + rect.width / 3 {
        Hit::Previous
    } else if x >= rect.x + rect.width * 2 / 3 {
        Hit::Next
    } else {
        Hit::Back
    })
}

fn fill(pm: &mut tiny_skia::PixmapMut<'_>, rect: Rect, color: niwoe_tokens::Color) {
    if let Some(path) = rounded_rect_path(rect, Radius::DEFAULT.md) {
        paint_fill(pm, &path, color);
    }
}

/// A button in the middle of `area`, with the gap of a card around it.
fn button(pm: &mut tiny_skia::PixmapMut<'_>, area: Rect, label: &str, p: niwoe_tokens::Palette) {
    let height = niwoe_tokens::Form::DEFAULT.option_height;
    let gap = Spacing::DEFAULT.md;
    let rect = Rect {
        x: area.x + gap,
        y: area.y + (area.height - height) / 2,
        width: area.width - gap * 2,
        height,
    };
    let c = p.control();
    niwoe_ui::effect::paint_button_ground(
        pm,
        rect,
        niwoe_tokens::Controls::pill(rect.height),
        c.rest,
        c.rim,
    );
    let size = Typography::DEFAULT.body_size as f32;
    let label = truncate_to_fit(label, rect.width, size);
    let (width, _) = niwoe_ui::effect::measure_text(&label, size);
    let x = rect.x + (rect.width - width) / 2;
    crate::glass_kit::text_at(pm, &label, x, rect, size, p.text);
}

pub(crate) fn draw(
    canvas: &mut [u8],
    width: u32,
    height: u32,
    picker: &Picker,
    windows: &[WindowInfo],
    workspaces: &[WorkspaceEntry],
    theme: &niwoe_config::ThemeConfig,
) {
    let Some(mut pm) = niwoe_ui::scale::canvas(canvas, width, height) else {
        return;
    };
    let p = crate::ui::tokens::bgra_palette_from_config(theme);
    let rect = card(width, height);
    fill(&mut pm, rect, p.surface);
    if let Some(path) = rounded_rect_path(rect, Radius::DEFAULT.md) {
        paint_border(&mut pm, &path, p.border, Controls::BORDER as f32);
    }
    let pad = Spacing::DEFAULT.md;
    let caption = Typography::DEFAULT.caption_size as f32;
    let body = Typography::DEFAULT.body_size as f32;
    let count = if picker.target_window.is_some() {
        workspaces.len()
    } else {
        windows.len()
    };
    let heading = if let Some(id) = &picker.target_window {
        windows
            .iter()
            .find(|w| &w.id == id)
            .map(|w| t!("Move: {window}", window = title(w)))
            .unwrap_or_else(|| t!("The window was closed").into())
    } else {
        t!("All windows · {count}", count = count)
    };
    paint_text(
        &mut pm,
        &truncate_to_fit(&heading, rect.width - pad * 2, body),
        rect.x + pad,
        rect.y + L::HEADER / 2,
        body,
        p.text,
    );
    for (row, index) in visible(picker.selected, count).enumerate() {
        let y = rect.y + L::HEADER + row as i32 * L::ROW_HEIGHT;
        let r = Rect {
            x: rect.x + pad,
            y,
            width: rect.width - pad * 2,
            height: L::ROW_HEIGHT,
        };
        if index == picker.selected.min(count.saturating_sub(1)) {
            fill(&mut pm, r, p.surface_alt);
            niwoe_ui::effect::paint_focus(&mut pm, r, p.border_focus(), Radius::DEFAULT.md);
        }
        let (label, detail) = if picker.target_window.is_some() {
            let entry = &workspaces[index];
            (
                entry.name.clone(),
                t!("Workspace {number}", number = entry.workspace),
            )
        } else {
            let w = &windows[index];
            let place = w
                .workspace_name
                .clone()
                .unwrap_or_else(|| t!("Workspace {number}", number = w.workspace));
            (
                title(w).to_owned(),
                format!(
                    "{}{}",
                    place,
                    if w.minimized { t!(" · minimized") } else { "" }
                ),
            )
        };
        let text_width = r.width
            - pad * 2
            - if picker.target_window.is_none() {
                L::ACTION_WIDTH
            } else {
                0
            };
        niwoe_ui::effect::paint_text_pair(
            &mut pm,
            Rect {
                x: r.x + pad,
                width: text_width,
                ..r
            },
            &label,
            &detail,
            p.text,
            p.text_dim,
        );
        if picker.target_window.is_none() {
            let area = Rect {
                x: r.x + r.width - L::ACTION_WIDTH,
                width: L::ACTION_WIDTH,
                ..r
            };
            button(&mut pm, area, t!("Move …"), p);
        }
    }
    if count == 0 {
        paint_text(
            &mut pm,
            t!("No open windows"),
            rect.x + pad,
            rect.y + L::HEADER + L::ROW_HEIGHT,
            body,
            p.text_dim,
        );
    }
    // Three buttons, one in each third (`hit`).
    let third = rect.width / 3;
    for (index, label) in [t!("‹ Previous"), t!("Close"), t!("Next ›")]
        .into_iter()
        .enumerate()
    {
        let area = Rect {
            x: rect.x + index as i32 * third,
            y: rect.y + rect.height - L::FOOTER,
            width: third,
            height: L::FOOTER,
        };
        button(&mut pm, area, label, p);
    }
    if !picker.message.is_empty() {
        paint_text(
            &mut pm,
            &picker.message,
            rect.x + pad,
            rect.y + L::HEADER - pad / 2,
            caption,
            p.text_dim,
        );
    }
}

fn title(window: &WindowInfo) -> &str {
    if window.title.trim().is_empty() {
        window.app_id.as_deref().unwrap_or(t!("Untitled window"))
    } else {
        &window.title
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn focus_keeps_the_neutral_token_color_in_the_bgra_shell_buffer() {
        let theme = niwoe_config::ThemeConfig::default();
        let mut canvas = vec![0; 880 * 620 * 4];
        let entry = WorkspaceEntry {
            workspace: 1,
            name: "ÄÖÜ Bereich".into(),
        };
        draw(
            &mut canvas,
            880,
            620,
            &Picker {
                target_window: Some("window".into()),
                ..Default::default()
            },
            &[],
            &[entry],
            &theme,
        );
        let r = card(880, 620);
        let x = r.x
            + Spacing::DEFAULT.md
            + Controls::FOCUS_INSET
            + Radius::DEFAULT.md
            + Spacing::DEFAULT.md;
        let y = r.y + L::HEADER + Controls::FOCUS_INSET;
        let offset = ((y * 880 + x) * 4) as usize;
        let a = crate::ui::tokens::theme_from_config(&theme)
            .palette
            .border_focus();
        assert_eq!(&canvas[offset..offset + 4], &[a.b, a.g, a.r, a.a]);
    }
    #[test]
    fn pages_reach_last_window_and_workspace_and_clamp_after_close() {
        assert_eq!(visible(63, 64), 60..64);
        assert_eq!(visible(63, 1), 0..1);
        assert_eq!(visible(0, 0), 0..0);
        let picker = Picker {
            selected: 63,
            ..Default::default()
        };
        let r = card(880, 620);
        assert_eq!(
            hit(
                &picker,
                64,
                880,
                620,
                r.x + Spacing::DEFAULT.md,
                r.y + L::HEADER
            ),
            Some(Hit::Row(60))
        );
        assert_eq!(
            hit(
                &picker,
                64,
                880,
                620,
                r.x + r.width - Spacing::DEFAULT.md,
                r.y + L::HEADER
            ),
            Some(Hit::Move(60))
        );
    }

    #[test]
    fn native_preview_keeps_distinct_and_minimized_windows() {
        let windows: Vec<_> = (0..14)
            .map(|i| WindowInfo {
                id: format!("window-{i}"),
                title: format!("Dokument {} - mehrere Fenster derselben App", i + 1),
                workspace: (i % 3 + 1) as u8,
                output: None,
                workspace_name: None,
                minimized: i % 2 == 0,
                waiting: false,
                app_id: Some("org.example.Editor".into()),
            })
            .collect();
        let workspaces: Vec<_> = (1..=64)
            .map(|i| WorkspaceEntry {
                workspace: i as u8,
                name: format!("Bereich {i}"),
            })
            .collect();
        let target = std::env::var_os("NIWOE_PICKER_WORKSPACES").is_some();
        let picker = Picker {
            selected: if target { 63 } else { 7 },
            target_window: target.then(|| windows[0].id.clone()),
            message: String::new(),
        };
        let mut canvas = vec![0; 880 * 620 * 4];
        draw(
            &mut canvas,
            880,
            620,
            &picker,
            &windows,
            &workspaces,
            &niwoe_config::ThemeConfig::default(),
        );
        assert!(canvas.iter().any(|v| *v != 0));
        if let Ok(path) = std::env::var("NIWOE_PICKER_PREVIEW") {
            for pixel in canvas.as_chunks_mut::<4>().0 {
                pixel.swap(0, 2);
            }
            tiny_skia::Pixmap::from_vec(canvas, tiny_skia::IntSize::from_wh(880, 620).unwrap())
                .unwrap()
                .save_png(path)
                .unwrap();
        }
    }
}
