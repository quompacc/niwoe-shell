//! Icons, list rows and highlighted titles shared by the Hub at rest and
//! its result list.
use super::*;

/// A themed program icon centered in `rect`, or `fallback` as a symbol.
pub(super) fn draw_app_icon(
    pm: &mut PixmapMut<'_>,
    icons: &crate::icons::IconCache,
    name: Option<&str>,
    rect: Rect,
    size: i32,
    fallback: Symbol,
    color: Color,
) {
    let (x, y) = (
        rect.x + (rect.width - size) / 2,
        rect.y + (rect.height - size) / 2,
    );
    match name
        .and_then(|n| icons.lookup(n, size as u32))
        .and_then(crate::icons::icon_image_to_pixmap)
    {
        Some(image) => pm.draw_pixmap(
            x,
            y,
            image.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        ),
        None => draw_symbol(pm, fallback, x, y, size, color),
    }
}

/// The icon name for a window: its program's catalogue entry, else its
/// app id (themes name many icons after it).
pub(super) fn window_icon<'a>(
    w: &'a WindowInfo,
    apps: &'a [crate::launcher::DesktopApp],
) -> Option<&'a str> {
    let id = w.app_id.as_deref()?;
    apps.iter()
        .find(|a| {
            a.desktop_id.trim_end_matches(".desktop") == id
                || a.startup_wm_class.as_deref() == Some(id)
        })
        .and_then(|a| a.icon_name.as_deref())
        .or(Some(id))
}

/// The square behind a row's icon: accent for programs, quiet otherwise.
pub(super) fn icon_box(
    pm: &mut PixmapMut<'_>,
    rect: Rect,
    icons: &crate::icons::IconCache,
    name: Option<&str>,
    fallback: Symbol,
    accent: bool,
    ink: &Ink,
) {
    fill(
        pm,
        rect,
        if accent { ink.accent_soft } else { ink.fill },
        H.icon_box_radius,
    );
    let color = if accent { ink.accent } else { ink.text };
    draw_app_icon(pm, icons, name, rect, H.app_icon_size, fallback, color);
}

pub(super) struct RowText<'a> {
    pub title: &'a str,
    pub matched: Option<(usize, usize)>,
    pub detail: &'a str,
    pub right: &'a str,
    /// Keep room for the Enter symbol right of the note.
    pub enter: bool,
    /// Room kept free left of the note (a shortcut's caps).
    pub extra: i32,
}

/// A list row: icon box, title over detail, a quiet note on the right.
/// Returns where the room kept by `extra` ends on the right.
pub(super) fn row(
    pm: &mut PixmapMut<'_>,
    rect: Rect,
    text: RowText<'_>,
    icon: impl FnOnce(&mut PixmapMut<'_>, Rect),
    ink: &Ink,
) -> i32 {
    let pad = GAP;
    let boxed = Rect {
        x: rect.x + pad,
        y: rect.y + (rect.height - H.icon_box_size) / 2,
        width: H.icon_box_size,
        height: H.icon_box_size,
    };
    icon(pm, boxed);
    let enter_w = if text.enter {
        Controls::SYMBOL_SIZE as i32 + SMALL_GAP
    } else {
        0
    };
    let right_w = if text.right.is_empty() {
        enter_w
    } else {
        measure_text(text.right, CAPTION).0 + GAP + enter_w
    };
    if !text.right.is_empty() {
        let note_x = rect.x + rect.width - pad - right_w + GAP;
        text_at(pm, text.right, note_x, rect, CAPTION, ink.dim);
    }
    let x = boxed.x + boxed.width + GAP;
    let extra_end = rect.x + rect.width - pad - right_w;
    let extra = if text.extra > 0 { text.extra + GAP } else { 0 };
    let room = extra_end - extra - x;
    let half = rect.height / 2;
    // Without a detail line the title sits in the middle of the row.
    let top = if text.detail.is_empty() {
        rect
    } else {
        Rect {
            y: rect.y + half - BODY as i32 - SMALL_GAP / 2,
            height: BODY as i32 + SMALL_GAP,
            ..rect
        }
    };
    let bottom = Rect {
        y: rect.y + half + SMALL_GAP / 2,
        height: CAPTION as i32 + SMALL_GAP,
        ..rect
    };
    highlighted(pm, text.title, text.matched, x, top, room, ink);
    if !text.detail.is_empty() {
        text_at(
            pm,
            &truncate_to_fit(text.detail, room, CAPTION),
            x,
            bottom,
            CAPTION,
            ink.dim,
        );
    }
    extra_end
}

/// A title with the matched part in the accent.
pub(super) fn highlighted(
    pm: &mut PixmapMut<'_>,
    title: &str,
    matched: Option<(usize, usize)>,
    x: i32,
    rect: Rect,
    room: i32,
    ink: &Ink,
) {
    let fits = measure_text(title, BODY).0 <= room;
    match matched
        .filter(|&(a, b)| fits && a < b && title.is_char_boundary(a) && title.is_char_boundary(b))
    {
        Some((a, b)) => {
            let mut cursor = x;
            for (part, color) in [
                (&title[..a], ink.text),
                (&title[a..b], ink.accent),
                (&title[b..], ink.text),
            ] {
                if !part.is_empty() {
                    text_at(pm, part, cursor, rect, BODY, color);
                    cursor += measure_text(part, BODY).0;
                }
            }
        }
        None => text_at(
            pm,
            &truncate_to_fit(title, room, BODY),
            x,
            rect,
            BODY,
            ink.text,
        ),
    }
}
