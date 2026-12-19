//! The lock screen as one picture (approved draft, round 5): the blurred
//! wallpaper, a large clock with the date, and a glass card with the user,
//! the password pill and one line of help, warning or error below it. A
//! pill at the bottom left names the keyboard layout, one at the bottom
//! right shows the network link and the power source.

use niwoe_tokens::{contrast_text, Color, Elevation, LockScreen, Palette};
use niwoe_ui::effect::{symbol_icon, Symbol};
use tiny_skia::{
    FillRule, Paint, Path, PathBuilder, Pixmap, PixmapMut, PixmapPaint, Rect, Stroke, Transform,
};

/// What the password field is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Idle,
    Pending,
    Failed,
}

/// Everything that changes between two pictures.
pub struct Scene<'a> {
    pub time: &'a str,
    pub date: &'a str,
    pub user: &'a str,
    /// "Gesperrt seit 11:30".
    pub since: &'a str,
    pub password_len: usize,
    pub status: Status,
    pub caps_lock: bool,
    /// The keyboard layout's name, empty while unknown.
    pub layout: &'a str,
    /// The network link that is up, if any.
    pub link: Option<niwoe_sysfs::Link>,
    /// "Netzbetrieb", or the battery's charge such as "72 % · lädt".
    pub power: &'a str,
}

/// The power source as the footer names it.
pub fn power_label(battery: &niwoe_sysfs::BatterySnapshot) -> String {
    use niwoe_sysfs::ChargeState;
    if !battery.present {
        return "Netzbetrieb".to_string();
    }
    match battery.state {
        ChargeState::Charging => format!("{} % · lädt", battery.capacity),
        ChargeState::Full => format!("{} % · voll", battery.capacity),
        _ => format!("{} %", battery.capacity),
    }
}

/// Colours and radii from the theme, fixed for the lock's lifetime.
#[derive(Debug, Clone, Copy)]
pub struct Style {
    /// The palette as drawn on glass (`Palette::on_glass`).
    pub palette: Palette,
    pub card_radius: f32,
    /// The glass card's frame (the theme's border at its glass opacity).
    pub frame: Color,
    pub light: bool,
}

/// Where the parts sit on a `width`×`height` screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    pub clock_top: f32,
    pub date_top: f32,
    pub card: (i32, i32, i32, i32),
}

impl Layout {
    pub fn new(width: u32, height: u32) -> Layout {
        let t = LockScreen::DEFAULT;
        let stack = t.clock_size + t.clock_gap as f32 + t.date_size + t.card_gap as f32;
        let card_h = t.card_height();
        let free = (height as f32 - stack - card_h as f32).max(0.0);
        let clock_top = (free * t.top_share).round();
        let date_top = clock_top + t.clock_size + t.clock_gap as f32;
        let card_top = (date_top + t.date_size + t.card_gap as f32).round() as i32;
        let card_w = t.card_width.min(width as i32);
        let card_x = (width as i32 - card_w) / 2;
        Layout {
            clock_top,
            date_top,
            card: (card_x, card_top, card_w, card_h),
        }
    }
}

/// Paint the background's card shadow once; the background stays as it is
/// afterwards, every picture starts from it.
pub fn bake_shadow(bg: &mut Pixmap, layout: &Layout, style: &Style) {
    let (x, y, w, h) = layout.card;
    let (bw, bh) = (bg.width() as i32, bg.height() as i32);
    let card = Elevation::CARD;
    niwoe_ui::draw_soft_shadow(
        bg.data_mut(),
        bw,
        bh,
        x,
        y,
        w,
        h,
        style.card_radius,
        card.blur,
        card.alpha(style.light),
        card.offset_y,
        true,
    );
}

/// Draw the whole picture over `bg` into `out` (both RGBA, same size).
/// `cover` is the glass card's tint cover for this background.
pub fn paint(out: &mut PixmapMut, bg: &Pixmap, style: &Style, scene: &Scene, cover: u8) {
    out.data_mut().copy_from_slice(bg.data());
    let t = LockScreen::DEFAULT;
    let p = &style.palette;
    let width = out.width() as f32;
    let layout = Layout::new(out.width(), out.height());

    text_centered(
        out,
        scene.time,
        t.clock_size,
        width / 2.0,
        layout.clock_top,
        p.text,
    );
    text_centered(
        out,
        scene.date,
        t.date_size,
        width / 2.0,
        layout.date_top,
        p.text,
    );

    let (cx, cy, cw, ch) = layout.card;
    let (cx, cy, cw, ch) = (cx as f32, cy as f32, cw as f32, ch as f32);
    if let Some(card) = rounded(cx, cy, cw, ch, style.card_radius) {
        fill(out, &card, with_alpha(p.surface, cover));
        stroke(out, &card, style.frame, 1.0);
    }

    // The user: avatar with the initial, name, since when locked.
    let pad = t.card_padding as f32;
    let avatar = t.avatar_size as f32;
    let (ax, ay) = (cx + pad, cy + pad);
    if let Some(circle) = rounded(ax, ay, avatar, avatar, avatar / 2.0) {
        fill(out, &circle, with_alpha(p.accent, t.accent_alpha));
    }
    let initial: String = scene
        .user
        .chars()
        .take(1)
        .flat_map(char::to_uppercase)
        .collect();
    text_centered(
        out,
        &initial,
        t.initial_size,
        ax + avatar / 2.0,
        ay + (avatar - line_height(t.initial_size)) / 2.0,
        p.accent,
    );
    let name_x = ax + avatar + t.avatar_gap as f32;
    let lines = line_height(t.name_size) + t.name_line_gap as f32 + line_height(t.line_size);
    let name_top = ay + (avatar - lines) / 2.0;
    text(out, scene.user, t.name_size, name_x, name_top, p.text);
    text(
        out,
        scene.since,
        t.line_size,
        name_x,
        name_top + line_height(t.name_size) + t.name_line_gap as f32,
        p.text_dim,
    );

    // The password pill.
    let field_h = t.field_height as f32;
    let (fx, fy, fw) = (
        cx + pad,
        ay + avatar + t.card_row_gap as f32,
        cw - 2.0 * pad,
    );
    let failed = scene.status == Status::Failed;
    if let Some(pill) = rounded(fx, fy, fw, field_h, field_h / 2.0) {
        fill(out, &pill, with_alpha(p.text, t.fill_alpha));
        stroke(out, &pill, if failed { p.error } else { style.frame }, 1.0);
    }
    if !failed {
        let o = t.ring_offset + t.ring_width / 2.0;
        if let Some(ring) = rounded(
            fx - o,
            fy - o,
            fw + 2.0 * o,
            field_h + 2.0 * o,
            field_h / 2.0 + o,
        ) {
            stroke(out, &ring, p.accent, t.ring_width);
        }
    }
    let icon_x = fx + t.field_padding as f32;
    symbol(
        out,
        Symbol::Lock,
        p.text_dim,
        t.field_icon_size,
        icon_x,
        fy + field_h / 2.0,
    );
    let content_x = icon_x + t.field_icon_size as f32 + t.field_icon_gap as f32;
    if scene.password_len == 0 {
        let top = fy + (field_h - line_height(t.field_text_size)) / 2.0;
        text(
            out,
            "Passwort",
            t.field_text_size,
            content_x,
            top,
            p.text_dim,
        );
    } else {
        let step = t.dot_size + t.dot_gap;
        for i in 0..scene.password_len.min(t.dot_max) {
            let x = content_x + i as f32 * step;
            let y = fy + (field_h - t.dot_size) / 2.0;
            if let Some(dot) = rounded(x, y, t.dot_size, t.dot_size, t.dot_size / 2.0) {
                fill(out, &dot, p.text);
            }
        }
    }
    let button = t.button_size as f32;
    let (bx, by) = (
        fx + fw - t.button_inset as f32 - button,
        fy + (field_h - button) / 2.0,
    );
    if let Some(circle) = rounded(bx, by, button, button, button / 2.0) {
        fill(out, &circle, p.accent);
    }
    symbol(
        out,
        Symbol::ArrowRight,
        contrast_text(p.accent),
        t.button_icon_size,
        bx + (button - t.button_icon_size as f32) / 2.0,
        by + button / 2.0,
    );

    // One line below: error, then Caps Lock, then the hint.
    let (line, color, warn) = match (scene.status, scene.caps_lock) {
        (Status::Failed, _) => ("Falsches Passwort. Bitte noch einmal.", p.error, true),
        (Status::Pending, _) => ("Wird geprüft …", p.text_dim, false),
        (Status::Idle, true) => ("Feststelltaste ist an", p.warning, true),
        (Status::Idle, false) => ("Enter entsperrt · Esc leert das Feld", p.text_dim, false),
    };
    let line_top = fy + field_h + t.field_line_gap as f32;
    let mut line_x = fx;
    if warn {
        let size = t.line_icon_size;
        let middle = line_top + line_height(t.line_size) / 2.0;
        symbol(out, Symbol::Warning, color, size, line_x, middle);
        line_x += size as f32 + t.line_icon_gap as f32;
    }
    text(out, line, t.line_size, line_x, line_top, color);

    if !scene.layout.is_empty() {
        footer_pill(
            out,
            style,
            Side::Left,
            &[(Symbol::Keyboard, scene.layout)],
            cover,
        );
    }
    let link = match scene.link {
        Some(niwoe_sysfs::Link::Wired) => (Symbol::NetworkWired, "Verbunden"),
        Some(niwoe_sysfs::Link::Wireless) => (Symbol::Network, "Verbunden"),
        None => (Symbol::Network, "Nicht verbunden"),
    };
    footer_pill(
        out,
        style,
        Side::Right,
        &[link, (Symbol::Battery, scene.power)],
        cover,
    );
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Left,
    Right,
}

/// A glass pill in a bottom corner with symbol and label parts, a thin line
/// between two parts.
fn footer_pill(
    out: &mut PixmapMut,
    style: &Style,
    side: Side,
    parts: &[(Symbol, &str)],
    cover: u8,
) {
    let t = LockScreen::DEFAULT;
    let p = &style.palette;
    let h = t.pill_height as f32;
    let icon = t.line_icon_size as f32;
    let pad = t.pill_padding as f32;
    let part_width = |label: &str| {
        icon + t.line_icon_gap as f32 + niwoe_ui::measure_text(label, t.line_size).0 as f32
    };
    let parts_width: f32 = parts.iter().map(|(_, label)| part_width(label)).sum();
    // Each line between two parts has one padding on either side.
    let w = 2.0 * pad + parts_width + parts.len().saturating_sub(1) as f32 * (2.0 * pad + 1.0);
    let x = match side {
        Side::Left => t.footer_margin as f32,
        Side::Right => out.width() as f32 - t.footer_margin as f32 - w,
    };
    let y = out.height() as f32 - t.footer_bottom as f32 - h;
    if let Some(pill) = rounded(x, y, w, h, h / 2.0) {
        fill(out, &pill, with_alpha(p.surface, cover));
        stroke(out, &pill, style.frame, 1.0);
    }
    let mut part_x = x + pad;
    for (index, (glyph, label)) in parts.iter().enumerate() {
        if index > 0 {
            let line_x = part_x + pad;
            if let Some(rect) = Rect::from_xywh(line_x, y + (h - icon) / 2.0, 1.0, icon) {
                // The bar's hairline: the text colour, faint.
                let line = with_alpha(p.text, niwoe_tokens::Panel::DEFAULT.divider_alpha);
                fill(out, &PathBuilder::from_rect(rect), line);
            }
            part_x = line_x + 1.0 + pad;
        }
        symbol(out, *glyph, p.text, t.line_icon_size, part_x, y + h / 2.0);
        text(
            out,
            label,
            t.line_size,
            part_x + icon + t.line_icon_gap as f32,
            y + (h - line_height(t.line_size)) / 2.0,
            p.text,
        );
        part_x += part_width(label);
    }
}

fn line_height(size: f32) -> f32 {
    let (ascent, descent) = niwoe_ui::ui_line_metrics(size);
    ascent - descent
}

/// Text whose line box starts at `top`.
fn text(out: &mut PixmapMut, s: &str, size: f32, x: f32, top: f32, color: Color) {
    let (ascent, _) = niwoe_ui::ui_line_metrics(size);
    niwoe_ui::paint_text(
        out,
        s,
        x.round() as i32,
        (top + ascent).round() as i32,
        size,
        color,
    );
}

fn text_centered(out: &mut PixmapMut, s: &str, size: f32, cx: f32, top: f32, color: Color) {
    let (w, _) = niwoe_ui::measure_text(s, size);
    text(out, s, size, cx - w as f32 / 2.0, top, color);
}

/// A symbol `size` px square, left edge at `x`, centred on `middle`.
fn symbol(out: &mut PixmapMut, symbol: Symbol, color: Color, size: u32, x: f32, middle: f32) {
    if let Some(icon) = symbol_icon(symbol, color, size) {
        out.draw_pixmap(
            x.round() as i32,
            (middle - size as f32 / 2.0).round() as i32,
            icon.as_ref().as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
    }
}

fn with_alpha(color: Color, alpha: u8) -> Color {
    Color::rgba(color.r, color.g, color.b, alpha)
}

fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    let rect = Rect::from_xywh(x, y, w, h)?;
    if r <= 0.0 {
        return Some(PathBuilder::from_rect(rect));
    }
    // A circle's quarter as one cubic.
    let k = 0.552_284_8 * r;
    let (x1, y1) = (x + w, y + h);
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x1 - r, y);
    pb.cubic_to(x1 - r + k, y, x1, y + r - k, x1, y + r);
    pb.line_to(x1, y1 - r);
    pb.cubic_to(x1, y1 - r + k, x1 - r + k, y1, x1 - r, y1);
    pb.line_to(x + r, y1);
    pb.cubic_to(x + r - k, y1, x, y1 - r + k, x, y1 - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    pb.close();
    pb.finish()
}

fn paint_of(color: Color) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color_rgba8(color.r, color.g, color.b, color.a);
    paint.anti_alias = true;
    paint
}

fn fill(out: &mut PixmapMut, path: &Path, color: Color) {
    out.fill_path(
        path,
        &paint_of(color),
        FillRule::Winding,
        Transform::identity(),
        None,
    );
}

fn stroke(out: &mut PixmapMut, path: &Path, color: Color, width: f32) {
    let stroke = Stroke {
        width,
        ..Stroke::default()
    };
    out.stroke_path(path, &paint_of(color), &stroke, Transform::identity(), None);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style() -> Style {
        Style {
            palette: Palette::DARK.on_glass(),
            card_radius: 24.0,
            frame: Color::rgba(255, 255, 255, 26),
            light: false,
        }
    }

    fn scene(len: usize, status: Status, caps_lock: bool) -> Scene<'static> {
        Scene {
            time: "11:42",
            date: "Samstag, 19. Dezember",
            user: "eduard",
            since: "Gesperrt seit 11:30",
            password_len: len,
            status,
            caps_lock,
            layout: "Deutsch",
            link: Some(niwoe_sysfs::Link::Wired),
            power: "Netzbetrieb",
        }
    }

    fn picture(scene: &Scene) -> Pixmap {
        let mut bg = Pixmap::new(1280, 800).unwrap();
        bg.fill(tiny_skia::Color::from_rgba8(40, 50, 70, 255));
        let mut out = Pixmap::new(1280, 800).unwrap();
        paint(&mut out.as_mut(), &bg, &style(), scene, 220);
        out
    }

    #[test]
    fn the_stack_is_centred_a_little_high() {
        let layout = Layout::new(1280, 800);
        let (x, y, w, h) = layout.card;
        assert_eq!(x + w / 2, 640);
        assert!(layout.clock_top > 100.0 && layout.clock_top < 200.0);
        assert!(y + h < 800 - LockScreen::DEFAULT.pill_height);
        // A tiny screen squeezes the free space, never below zero.
        assert_eq!(Layout::new(400, 300).clock_top, 0.0);
    }

    #[test]
    fn every_state_draws_something_different() {
        let pictures = [
            picture(&scene(0, Status::Idle, false)),
            picture(&scene(3, Status::Idle, false)),
            picture(&scene(3, Status::Idle, true)),
            picture(&scene(0, Status::Failed, false)),
            picture(&scene(3, Status::Pending, false)),
        ];
        for (i, a) in pictures.iter().enumerate() {
            for b in &pictures[i + 1..] {
                assert_ne!(a.data(), b.data());
            }
        }
    }

    #[test]
    fn the_power_label_names_the_source() {
        use niwoe_sysfs::{BatterySnapshot, ChargeState};
        assert_eq!(power_label(&BatterySnapshot::default()), "Netzbetrieb");
        let battery = |state| BatterySnapshot {
            present: true,
            capacity: 72,
            state,
            on_ac: false,
        };
        assert_eq!(power_label(&battery(ChargeState::Discharging)), "72 %");
        assert_eq!(power_label(&battery(ChargeState::Charging)), "72 % · lädt");
        assert_eq!(power_label(&battery(ChargeState::Full)), "72 % · voll");
    }

    #[test]
    fn a_long_password_does_not_widen_the_pill() {
        let t = LockScreen::DEFAULT;
        assert_eq!(
            picture(&scene(t.dot_max, Status::Idle, false)).data(),
            picture(&scene(t.dot_max + 10, Status::Idle, false)).data()
        );
    }
}
