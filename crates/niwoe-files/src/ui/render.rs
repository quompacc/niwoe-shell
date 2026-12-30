//! Drawing the window: the glass, the places, the path with its buttons,
//! the menu. The files are in `render_files.rs`.

use niwoe_i18n::t;
use niwoe_scene::draw::{line_height, rounded, stroke, symbol, text, text_centered, with_alpha};
use niwoe_scene::field::Field;
use niwoe_scene::kit::{
    clipped, focus_ring, rim, round_fill, shadow, state_fill, switch, text_fit, Rect,
};
use niwoe_scene::window;
use niwoe_scene::Style;
use niwoe_tokens::{Color, Elevation, FileDialog, Files, Hub, Palette};
use niwoe_ui::effect::Symbol;
use tiny_skia::{Pixmap, PixmapMut};

use niwoe_folder::browser::View;
use niwoe_folder::places::{Kind, Place};

use super::app::{App, Typing};
use super::layout::{Row, Target, BUTTONS};
use super::menu::{chosen, Choice, Menu, Part};

pub const M: Files = Files::DEFAULT;

/// Canvases kept for the next picture.
#[derive(Default)]
pub struct Scratch {
    side: Option<Pixmap>,
    pub files: Option<Pixmap>,
}

/// What a picture is drawn with.
pub struct Frame<'a> {
    pub style: &'a Style,
    /// The ground of every window ([`niwoe_tokens::WindowBar::ground`]).
    pub ground: niwoe_tokens::Color,
    pub scratch: &'a mut Scratch,
}

pub fn render(bytes: &mut [u8], width: u32, height: u32, app: &mut App, f: &mut Frame) {
    bytes.fill(0);
    let Some(mut out) = niwoe_ui::scale::canvas(bytes, width, height) else {
        return;
    };
    let out = &mut out;
    let p = f.style.palette;
    let all = Rect::new(0.0, 0.0, width as f32, height as f32);
    round_fill(out, all, 0.0, f.ground);
    if app.layout.side.w > 0.0 {
        side(out, app, p, &mut f.scratch.side);
    }
    head(out, app, p, true);
    super::render_files::files(out, app, f, true);
    if app.other.is_some() {
        app.swap();
        head(out, app, p, false);
        super::render_files::files(out, app, f, false);
        app.swap();
        let x = if app.on_right {
            app.layout.half.x
        } else {
            app.layout.half.right()
        };
        let edge = Rect::new(x, 0.0, 1.0, all.h);
        round_fill(out, edge, 0.0, FileDialog::selected(p));
        let half = app.layout.half;
        let mark = Rect::new(half.x, 0.0, half.w, M.half_mark as f32);
        round_fill(out, mark, 0.0, p.accent);
    }
    buttons(out, app, p);
    if app.layout.details.w > 0.0 {
        super::render_details::details(out, app, p);
    }
    if let Some(open) = &app.menu {
        menu(out, app, open, f.style);
    }
    super::over::over(out, app, f.style);
    niwoe_scene::kit::swap_channels(bytes);
}

/// How a control at `target` looks: under the pointer, pressed.
pub fn touched(app: &App, target: Target) -> (bool, bool) {
    let hover = app.hover == target;
    (hover, hover && app.pressed == target)
}

pub fn top_in(r: Rect, size: f32) -> f32 {
    r.middle() - line_height(size) / 2.0
}

// ---- the places ----

fn symbol_of(place: &Place) -> Symbol {
    let text = place.path.to_string_lossy();
    let phone = ["afc:", "mtp:"].iter().any(|k| text.contains(k));
    match place.kind {
        Kind::Device if phone => Symbol::Phone,
        Kind::Device if text.contains("gphoto2:") => Symbol::Image,
        Kind::Home => Symbol::Home,
        Kind::Documents => Symbol::Document,
        Kind::Pictures => Symbol::Image,
        Kind::Downloads => Symbol::Download,
        Kind::Music => Symbol::Music,
        Kind::Videos => Symbol::Video,
        Kind::Bookmark => Symbol::Bookmark,
        Kind::Device => Symbol::Disk,
        Kind::Share => Symbol::NetworkWired,
    }
}

fn side(out: &mut PixmapMut, app: &App, p: Palette, scratch: &mut Option<Pixmap>) {
    let area = app.layout.side;
    round_fill(out, area, 0.0, FileDialog::sidebar(p));
    let edge = Rect::new(area.right() - 1.0, 0.0, 1.0, area.h);
    round_fill(out, edge, 0.0, FileDialog::selected(p));
    let shown = app.place_shown();
    let recent = app.browser.view == View::Recent;
    let trash = app.browser.view == View::Trash;
    clipped(out, scratch, area, |out| {
        for row in &app.rows {
            let mut r = row.rect();
            r.y -= app.side_scroll;
            if r.bottom() < 0.0 || r.y > area.h {
                continue;
            }
            match *row {
                Row::Caption(label, _) => text(out, label, M.small, r.x, r.y, p.text_dim),
                Row::Recent(_) => {
                    let touch = touched(app, Target::Recent);
                    let label = t!("Recently used");
                    place(out, p, r, Symbol::History, label, "", recent, touch);
                }
                Row::Trash(_) => {
                    let touch = touched(app, Target::Trash);
                    place(out, p, r, Symbol::Trash, t!("Trash"), "", trash, touch);
                }
                Row::Browse(_) => {
                    let touch = touched(app, Target::Browse);
                    let here = app.in_net();
                    place(out, p, r, Symbol::Search, t!("Browse"), "", here, touch);
                }
                Row::Place(i, _) => {
                    let Some(at) = app.places.get(i) else {
                        continue;
                    };
                    let touch = touched(app, Target::Place(i));
                    let sign = symbol_of(at);
                    // Not connected yet.
                    let p = match crate::net::of_path(&at.path) {
                        Some(_) => Palette {
                            text: p.text_dim,
                            ..p
                        },
                        None => p,
                    };
                    let here = shown == Some(i);
                    place(out, p, r, sign, &at.label, &at.note, here, touch);
                }
            }
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn place(
    out: &mut PixmapMut,
    p: Palette,
    r: Rect,
    sign: Symbol,
    label: &str,
    note: &str,
    here: bool,
    (hover, pressed): (bool, bool),
) {
    if let Some(color) = state_fill(p, here, hover, pressed) {
        round_fill(out, r, M.radius as f32, color);
    }
    let pad = M.place_pad as f32;
    symbol(out, sign, p.text, M.icon, r.x + pad, r.middle());
    let mut end = r.right() - pad;
    if !note.is_empty() {
        end -= niwoe_ui::measure_text(note, M.small).0 as f32;
        text(out, note, M.small, end, top_in(r, M.small), p.text_dim);
        end -= pad;
    }
    let x = r.x + 2.0 * pad + M.icon as f32;
    text_fit(out, label, M.text, x, top_in(r, M.text), end - x, p.text);
}

// ---- the path and its buttons ----

/// `open`: this half has the keyboard.
fn head(out: &mut PixmapMut, app: &App, p: Palette, open: bool) {
    let l = &app.layout;
    match &app.location {
        Some(typed) => field(out, p, typed, "", l.path, true, false),
        None => path(out, app, p, open),
    }
    if let Some(search) = &app.search {
        let on = open && app.typing == Some(Typing::Search);
        field(out, p, search, t!("Search##field"), l.search, on, true);
    }
}

fn buttons(out: &mut PixmapMut, app: &App, p: Palette) {
    let l = &app.layout;
    // Those of the window stay, as in every program of ours
    for (button, r) in window::places(l.frame, l.width) {
        let touch = touched(app, Target::Frame(button));
        window::paint(out, p, (button, r), l.frame.filled, touch);
    }
    if !app.buttons_show() {
        return;
    }
    let quiet = p.text_disabled();
    for (target, r) in BUTTONS.into_iter().zip(l.buttons) {
        let (sign, on) = match target {
            Target::Back => (Symbol::ChevronLeft, app.browser.can_go_back()),
            Target::Forward => (Symbol::ChevronRight, app.browser.can_go_forward()),
            Target::Search => (Symbol::Search, true),
            _ => (Symbol::Menu, true),
        };
        let (hover, pressed) = touched(app, target);
        let open = match target {
            Target::Menu => app.menu.is_some(),
            Target::Search => app.search.is_some(),
            _ => false,
        };
        if let Some(color) = state_fill(p, open, hover && on, pressed && on) {
            round_fill(out, r, M.radius as f32, color);
        }
        let size = M.button_icon;
        let x = r.x + (r.w - size as f32) / 2.0;
        symbol(
            out,
            sign,
            if on { p.text } else { quiet },
            size,
            x,
            r.middle(),
        );
    }
}

/// The steps to the folder; the last, where one is, stands out.
fn path(out: &mut PixmapMut, app: &App, p: Palette, open: bool) {
    let last = app.crumbs.len().saturating_sub(1);
    for (i, crumb) in app.crumbs.iter().enumerate() {
        let (hover, _) = touched(app, Target::Crumb(i));
        let ink = if (i == last && open) || hover {
            p.text
        } else {
            p.text_dim
        };
        let r = crumb.rect;
        let pad = FileDialog::DEFAULT.crumb_pad as f32;
        // The first step begins at the edge the files share.
        let x = if i == 0 { app.layout.path.x } else { r.x + pad };
        let top = top_in(r, M.text);
        if i == last {
            strong(out, &crumb.label, x, top, r.right() - x, ink);
        } else {
            text_fit(out, &crumb.label, M.text, x, top, r.right() - x, ink);
            let size = FileDialog::DEFAULT.crumb_icon;
            symbol(
                out,
                Symbol::ChevronRight,
                p.text_dim,
                size,
                r.right(),
                r.middle(),
            );
        }
    }
}

/// The name of the open folder, in the strong face.
fn strong(out: &mut PixmapMut, s: &str, x: f32, top: f32, room: f32, ink: Color) {
    let (ascent, _) = niwoe_ui::ui_line_metrics(M.text);
    let baseline = (top + ascent).round() as i32;
    let x = x.round() as i32;
    if niwoe_ui::measure_text(s, M.text).0 as f32 <= room {
        niwoe_ui::paint_strong(out, s, x, baseline, M.text, ink);
    } else {
        let cut = niwoe_ui::truncate_to_fit(s, room as i32, M.text);
        niwoe_ui::paint_strong(out, &cut, x, baseline, M.text, ink);
    }
}

/// A field with its text, caret and selection while it has the keyboard.
pub fn field(
    out: &mut PixmapMut,
    p: Palette,
    field: &Field,
    hint: &str,
    area: Rect,
    on: bool,
    search: bool,
) {
    round_fill(out, area, M.radius as f32, FileDialog::fill(p));
    if on {
        focus_ring(out, p, area, M.radius as f32);
    }
    let r = App::field_text(area, search);
    if search {
        let x = area.x + M.place_pad as f32;
        symbol(out, Symbol::Search, p.text_dim, M.icon, x, r.middle());
    }
    let line = line_height(M.text);
    let top = r.middle() - line / 2.0;
    let from = field.first(r.w, M.text);
    let width = |s: &str| niwoe_ui::measure_text(s, M.text).0 as f32;
    if field.text.is_empty() {
        text_fit(out, hint, M.text, r.x, top, r.w, p.text_dim);
    }
    let (a, b) = field.selection();
    if on && a != b {
        let start = r.x + width(&field.text[from..a.max(from)]);
        let end = (r.x + width(&field.text[from..b.max(from)])).min(r.right());
        let mark = with_alpha(p.accent, Hub::DEFAULT.accent_alpha);
        round_fill(out, Rect::new(start, top, end - start, line), 0.0, mark);
    }
    text_fit(out, &field.text[from..], M.text, r.x, top, r.w, p.text);
    if on {
        let x = r.x + width(&field.text[from..field.caret.max(from)]);
        round_fill(out, Rect::new(x.round(), top, 1.0, line), 0.0, p.text);
    }
}

// ---- the menu ----

/// The ground of a menu or card over the files.
pub fn raised(out: &mut PixmapMut, r: Rect, style: &Style) {
    let p = style.palette;
    let radius = M.radius as f32;
    shadow(out, r, radius, Elevation::ISLAND, style.light);
    round_fill(out, r, radius, p.surface_alt);
    if let Some(edge) = rounded(r.x + 0.5, r.y + 0.5, r.w - 1.0, r.h - 1.0, radius) {
        stroke(out, &edge, FileDialog::selected(p), 1.0);
    }
}

fn menu(out: &mut PixmapMut, app: &App, menu: &Menu, style: &Style) {
    let p = style.palette;
    let radius = M.radius as f32;
    raised(out, menu.rect, style);
    let pad = M.place_pad as f32;
    let row = |out: &mut PixmapMut, r: Rect, (hover, pressed): (bool, bool)| {
        if let Some(color) = state_fill(p, false, hover, pressed) {
            round_fill(out, r, M.radius as f32, color);
        }
    };
    for part in &menu.parts {
        match *part {
            Part::Label(label, r) => {
                let top = top_in(r, M.small);
                text(out, label, M.small, r.x + pad, top, p.text_dim);
            }
            Part::Groove(r) => round_fill(out, r, radius, p.control().groove),
            Part::Segment(choice, label, r) => {
                let set = chosen(&app.settings, choice);
                let touch = touched(app, Target::Choice(choice));
                if set {
                    let skin = p.control();
                    round_fill(out, r, radius, skin.rest);
                    rim(out, r, radius, skin.rim);
                } else {
                    row(out, r, touch);
                }
                let ink = if set || touch.0 { p.text } else { p.text_dim };
                let top = top_in(r, M.text);
                text_centered(out, label, M.text, r.x + r.w / 2.0, top, ink);
            }
            Part::Switch(choice, label, r) => {
                row(out, r, touched(app, Target::Choice(choice)));
                text(out, label, M.text, r.x + pad, top_in(r, M.text), p.text);
                let x = r.right() - pad - FileDialog::DEFAULT.toggle_width as f32;
                switch(out, p, x, r.middle(), chosen(&app.settings, choice));
            }
            Part::Line(r) => round_fill(out, r, 0.0, FileDialog::selected(p)),
            Part::Entry(choice, label, key, r) => {
                row(out, r, touched(app, Target::Choice(choice)));
                let sign = match choice {
                    Choice::NewFolder => Symbol::FolderPlus,
                    Choice::Undo => Symbol::Undo,
                    Choice::Split => Symbol::Halves,
                    Choice::Connect => Symbol::NetworkWired,
                    _ => Symbol::Window,
                };
                symbol(out, sign, p.text, M.icon, r.x + pad, r.middle());
                let x = r.x + 2.0 * pad + M.icon as f32;
                text(out, label, M.text, x, top_in(r, M.text), p.text);
                right(out, key, r.right() - pad, r, p.text_dim);
            }
        }
    }
}

/// Small text ending at `end`.
pub fn right(out: &mut PixmapMut, s: &str, end: f32, r: Rect, ink: Color) {
    let w = niwoe_ui::measure_text(s, M.small).0 as f32;
    text(out, s, M.small, end - w, top_in(r, M.small), ink);
}
