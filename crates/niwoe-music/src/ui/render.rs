//! Drawing the window: the glass, the left column, the queue and the
//! player's bar. The middle is in `render_main.rs`.

use niwoe_scene::window;
use std::sync::Arc;

use niwoe_i18n::t;
use niwoe_scene::draw::{fill, line_height, rounded, symbol, text, text_centered, with_alpha};
use niwoe_scene::field::Field;
use niwoe_scene::kit::{
    button_ground, capsule_fill, clipped, focus_ring, rim, round_fill, state_fill, text_fit,
    text_in, Rect,
};
use niwoe_scene::Style;
use niwoe_tokens::{Color, FileDialog, Hub, Interaction, Music, Palette};
use niwoe_ui::effect::Symbol;
use tiny_skia::{
    FillRule, FilterQuality, Paint, Pattern, Pixmap, PixmapMut, SpreadMode, Transform,
};

use super::app::{App, View};
use super::layout::{Place, Target, KEYS, PLACES};
use crate::covers::Covers;
use crate::library::Song;

pub const M: Music = Music::DEFAULT;

/// What a picture is drawn with.
pub struct Frame<'a> {
    pub style: &'a Style,
    /// The ground of every window ([`niwoe_tokens::WindowBar::ground`]).
    pub ground: niwoe_tokens::Color,
    pub covers: &'a mut Covers,
    pub scratch: &'a mut Option<Pixmap>,
}

pub fn render(bytes: &mut [u8], width: u32, height: u32, app: &App, f: &mut Frame) {
    bytes.fill(0);
    let Some(mut out) = niwoe_ui::scale::canvas(bytes, width, height) else {
        return;
    };
    let out = &mut out;
    let p = f.style.palette;
    let all = Rect::new(0.0, 0.0, width as f32, height as f32);
    round_fill(out, all, 0.0, f.ground);
    side(out, app, p);
    super::render_main::middle(out, app, f);
    if app.layout.queue.w > 0.0 {
        queue(out, app, f);
    }
    bar(out, app, f);
    let l = &app.layout;
    for (button, r) in window::places(l.frame, l.width) {
        let touch = touched(app, Target::Frame(button));
        window::paint(out, p, (button, r), l.frame.filled, touch);
    }
    if let Some(menu) = &app.menu {
        super::render_main::menu(out, app, menu, f);
    }
    niwoe_scene::kit::swap_channels(bytes);
}

fn hairline(out: &mut PixmapMut, p: Palette, r: Rect) {
    round_fill(out, r, 0.0, FileDialog::selected(p));
}

/// How a control at `target` looks: under the pointer, pressed.
pub fn touched(app: &App, target: Target) -> (bool, bool) {
    let hover = app.hover == target;
    (hover, hover && app.pressed == target)
}

fn heading(out: &mut PixmapMut, p: Palette, s: &str, x: f32, top: f32) {
    let r = Rect::new(x, top, 0.0, M.row as f32);
    text_in(out, s, M.small, r, M.row_pad as f32, p.text_dim);
}

fn side(out: &mut PixmapMut, app: &App, p: Palette) {
    let l = &app.layout;
    round_fill(out, l.side, 0.0, FileDialog::sidebar(p));
    hairline(out, p, Rect::new(l.side.right() - 1.0, 0.0, 1.0, l.side.h));

    let radius = l.search.h / 2.0;
    round_fill(out, l.search, radius, FileDialog::fill(p));
    if app.typing && app.naming.is_none() {
        focus_ring(out, p, l.search, radius);
    }
    let pad = M.row_pad as f32;
    let icon = M.icon_small;
    symbol(
        out,
        Symbol::Search,
        p.text_dim,
        icon,
        l.search.x + pad,
        l.search.middle(),
    );
    let (x, room) = app.search_text();
    let hint = if app.view == View::YouTube {
        t!("Search YouTube")
    } else {
        t!("Search##field")
    };
    let typing = app.typing && app.naming.is_none();
    field(
        out,
        p,
        &app.search,
        hint,
        Rect::new(x, l.search.y, room, l.search.h),
        typing,
    );

    heading(out, p, t!("COLLECTION"), l.search.x, l.collection);
    let names = [
        (Symbol::Disc, t!("Albums")),
        (Symbol::User, t!("Artists")),
        (Symbol::Music, t!("Songs")),
        (Symbol::Globe, "YouTube"),
    ];
    for (i, (sign, name)) in names.into_iter().enumerate() {
        let count = app.hits.get(i).copied();
        place(out, app, p, PLACES[i], l.place(i), sign, name, count);
    }

    heading(out, p, t!("PLAYLISTS"), l.search.x, l.lists);
    for row in 0..l.list_rows {
        let r = l.list(row);
        let i = row + app.list_scroll;
        if let Some(list) = app.lists.get(i) {
            let count = Some(list.songs.len());
            place(
                out,
                app,
                p,
                Place::List(i),
                r,
                Symbol::List,
                &list.name,
                count,
            );
        } else if i == app.lists.len() {
            new_list(out, app, p, r);
        }
    }
    folders(out, app, p);
}

#[allow(clippy::too_many_arguments)]
fn place(
    out: &mut PixmapMut,
    app: &App,
    p: Palette,
    place: Place,
    r: Rect,
    sign: Symbol,
    name: &str,
    count: Option<usize>,
) {
    let (hover, pressed) = touched(app, Target::Place(place));
    if let Some(color) = state_fill(p, app.place_shown(place), hover, pressed) {
        round_fill(out, r, M.row_radius as f32, color);
    }
    let pad = M.row_pad as f32;
    symbol(out, sign, p.text, M.icon, r.x + pad, r.middle());
    let mut end = r.right() - pad;
    if let Some(count) = count {
        let mut digits = [0u8; 20];
        let s = number(count, &mut digits);
        let w = niwoe_ui::measure_text(s, M.small).0 as f32;
        end -= w;
        text(
            out,
            s,
            M.small,
            end,
            r.middle() - line_height(M.small) / 2.0,
            p.text_dim,
        );
        end -= pad;
    }
    let x = r.x + 2.0 * pad + M.icon as f32;
    let top = r.middle() - line_height(M.text) / 2.0;
    text_fit(out, name, M.text, x, top, end - x, p.text);
}

fn new_list(out: &mut PixmapMut, app: &App, p: Palette, r: Rect) {
    let pad = M.row_pad as f32;
    let x = r.x + 2.0 * pad + M.icon as f32;
    if let Some((name, _)) = &app.naming {
        round_fill(out, r, M.row_radius as f32, FileDialog::fill(p));
        focus_ring(out, p, r, M.row_radius as f32);
        symbol(out, Symbol::List, p.text, M.icon, r.x + pad, r.middle());
        let area = Rect::new(x, r.y, r.right() - pad - x, r.h);
        field(out, p, name, t!("Name of the list"), area, true);
        return;
    }
    let (hover, pressed) = touched(app, Target::NewList);
    if let Some(color) = state_fill(p, false, hover, pressed) {
        round_fill(out, r, M.row_radius as f32, color);
    }
    symbol(out, Symbol::Plus, p.text_dim, M.icon, r.x + pad, r.middle());
    text_in(out, t!("New list"), M.text, r, x - r.x, p.text_dim);
}

fn folders(out: &mut PixmapMut, app: &App, p: Palette) {
    let r = app.layout.folders;
    let (hover, pressed) = touched(app, Target::Place(Place::Folders));
    let here = app.place_shown(Place::Folders);
    if let Some(color) = state_fill(p, here, hover, pressed) {
        round_fill(out, r, M.row_radius as f32, color);
    }
    let pad = M.row_pad as f32;
    let sign = if app.away.is_empty() {
        (Symbol::Folder, p.text)
    } else {
        (Symbol::Warning, p.warning)
    };
    symbol(out, sign.0, sign.1, M.icon, r.x + pad, r.middle());
    let x = r.x + 2.0 * pad + M.icon as f32;
    let room = r.right() - pad - x;
    let below = if !app.away.is_empty() {
        t!("One is not reachable")
    } else if app.reading {
        t!("Reading …")
    } else {
        match app.settings.folders.as_slice() {
            [] => t!("None chosen"),
            [one] => one.file_name().and_then(|n| n.to_str()).unwrap_or("/"),
            _ => t!("Several places"),
        }
    };
    two_lines(
        out,
        t!("Music folders"),
        below,
        x,
        r.middle(),
        room,
        p.text,
        p.text_dim,
    );
}

/// A name over a quieter line, both centred on `middle`.
#[allow(clippy::too_many_arguments)]
pub fn two_lines(
    out: &mut PixmapMut,
    name: &str,
    below: &str,
    x: f32,
    middle: f32,
    room: f32,
    ink: Color,
    dim: Color,
) {
    let (a, b) = (line_height(M.text), line_height(M.small));
    let top = (middle - (a + b + 2.0) / 2.0).round();
    if below.is_empty() {
        text_fit(out, name, M.text, x, middle - a / 2.0, room, ink);
        return;
    }
    text_fit(out, name, M.text, x, top, room, ink);
    text_fit(out, below, M.small, x, top + a + 2.0, room, dim);
}

/// The text of `field` in `r`, with caret and selection while it has the
/// keyboard.
fn field(out: &mut PixmapMut, p: Palette, field: &Field, hint: &str, r: Rect, on: bool) {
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
        round_fill(out, Rect::new(start, top, end - start, line), 2.0, mark);
    }
    text_fit(out, &field.text[from..], M.text, r.x, top, r.w, p.text);
    if on {
        let x = r.x + width(&field.text[from..field.caret.max(from)]);
        round_fill(out, Rect::new(x.round(), top, 1.0, line), 0.0, p.text);
    }
}

fn queue(out: &mut PixmapMut, app: &App, f: &mut Frame) {
    let p = f.style.palette;
    let l = &app.layout;
    hairline(out, p, Rect::new(l.queue.x, 0.0, 1.0, l.queue.h));
    heading(out, p, t!("UP NEXT"), l.queue_body.x, l.head.y);
    let grid = app.queue_grid();
    if grid.count == 0 {
        let r = Rect::new(l.queue_body.x, l.queue_body.y, l.queue_body.w, M.row as f32);
        text_in(
            out,
            t!("Nothing more"),
            M.text,
            r,
            M.row_pad as f32,
            p.text_dim,
        );
        return;
    }
    let covers = &mut *f.covers;
    let area = l.queue_body;
    clipped(out, f.scratch, area, |out| {
        for i in grid.visible(app.queue_scroll) {
            let mut r = grid.rect(i, app.queue_scroll);
            r.x -= area.x;
            r.y -= area.y;
            let (hover, pressed) = touched(app, Target::Queued(i));
            if let Some(color) = state_fill(p, false, hover, pressed) {
                round_fill(out, r, M.row_radius as f32, color);
            }
            let song = &app.upcoming()[i];
            let side = M.queued_cover as f32;
            let pad = M.row_pad as f32;
            let c = Rect::new(r.x + pad, r.middle() - side / 2.0, side, side);
            picture(out, p, covers, Some(song), c, M.queued_radius as f32);
            let x = c.right() + pad;
            let t = &song.tags;
            two_lines(
                out,
                &t.title,
                &t.artist,
                x,
                r.middle(),
                r.right() - pad - x,
                p.text,
                p.text_dim,
            );
        }
    });
}

/// The cover of `song`; until it is there, or without one, a note.
pub fn picture(
    out: &mut PixmapMut,
    p: Palette,
    covers: &mut Covers,
    song: Option<&Arc<Song>>,
    r: Rect,
    radius: f32,
) {
    let Some(path) = rounded(r.x, r.y, r.w, r.h, radius) else {
        return;
    };
    let factor = niwoe_ui::scale::current().factor();
    let side = niwoe_ui::scale::len(r.w.round() as u32);
    let Some(image) = song.and_then(|s| covers.get(s, side)) else {
        fill(out, &path, FileDialog::selected(p));
        let size = ((r.w * 0.36) as u32).clamp(14, 64);
        let x = r.x + (r.w - size as f32) / 2.0;
        symbol(out, Symbol::Music, p.text_dim, size, x, r.middle());
        return;
    };
    // Pixel for pixel: the picture was made for this size.
    let snap = |v: f32| (v * factor).round() / factor;
    let place = Transform::from_row(1.0 / factor, 0.0, 0.0, 1.0 / factor, snap(r.x), snap(r.y));
    let paint = Paint {
        shader: Pattern::new(
            (*image).as_ref(),
            SpreadMode::Pad,
            FilterQuality::Nearest,
            1.0,
            place,
        ),
        anti_alias: true,
        ..Paint::default()
    };
    out.fill_path(
        &path,
        &paint,
        FillRule::Winding,
        niwoe_ui::scale::transform(),
        None,
    );
}

pub fn icon_button(
    out: &mut PixmapMut,
    app: &App,
    p: Palette,
    target: Target,
    r: Rect,
    sign: Symbol,
    ink: Color,
) {
    let (hover, pressed) = touched(app, target);
    if let Some(color) = state_fill(p, false, hover, pressed) {
        round_fill(out, r, r.h / 2.0, color);
    }
    let size = M.button_icon;
    symbol(
        out,
        sign,
        ink,
        size,
        r.x + (r.w - size as f32) / 2.0,
        r.middle(),
    );
}

/// The main button's ground: the accent.
pub fn main_ground(out: &mut PixmapMut, app: &App, p: Palette, target: Target, r: Rect) {
    let i = Interaction::DEFAULT;
    let color = match touched(app, target) {
        (_, true) => i.pressed(p.accent),
        (true, false) => i.hover(p.accent),
        _ => p.accent,
    };
    round_fill(out, r, r.h / 2.0, color);
    rim(out, r, r.h / 2.0, p.control().main_rim);
}

/// A round button on a ground of its own.
pub fn round_button(
    out: &mut PixmapMut,
    app: &App,
    p: Palette,
    target: Target,
    r: Rect,
    sign: Symbol,
) {
    button_ground(out, p, r, r.h / 2.0, touched(app, target));
    let size = M.icon;
    symbol(
        out,
        sign,
        p.text,
        size,
        r.x + (r.w - size as f32) / 2.0,
        r.middle(),
    );
}

fn bar(out: &mut PixmapMut, app: &App, f: &mut Frame) {
    let p = f.style.palette;
    let l = &app.layout;
    round_fill(out, l.bar, 0.0, FileDialog::fill(p));
    hairline(out, p, Rect::new(0.0, l.bar.y, l.bar.w, 1.0));
    let song = app.player.song();
    if let Some(song) = song {
        let side = M.bar_cover as f32;
        let c = Rect::new(l.now.x, l.now.middle() - side / 2.0, side, side);
        picture(out, p, f.covers, Some(song), c, M.cover_radius as f32);
        let x = c.right() + M.side_pad as f32;
        let tags = &song.tags;
        let ink = if app.hover == Target::Now {
            p.accent
        } else {
            p.text
        };
        let below = if song.is_stream() && app.player.loading() {
            t!("Loading …")
        } else {
            tags.artist.as_str()
        };
        two_lines(
            out,
            &tags.title,
            below,
            x,
            l.now.middle(),
            l.now.right() - x,
            ink,
            p.text_dim,
        );
    }
    let on = |yes: bool| if yes { p.accent } else { p.text };
    let quiet = with_alpha(p.text, p.text.a / 2);
    for (target, r) in KEYS.into_iter().zip(l.buttons) {
        let step = if song.is_some() { p.text } else { quiet };
        let (sign, ink) = match target {
            Target::Shuffle => (Symbol::Shuffle, on(app.player.shuffle)),
            Target::Previous => (Symbol::Previous, step),
            Target::Next if app.upcoming().is_empty() => (Symbol::Next, quiet),
            Target::Next => (Symbol::Next, step),
            Target::Queue => (Symbol::Queue, on(app.queue_open)),
            _ => {
                main_ground(out, app, p, target, r);
                let playing = song.is_some() && !app.player.paused;
                let sign = if playing {
                    Symbol::Pause
                } else {
                    Symbol::Start
                };
                let size = M.button_icon;
                let x = r.x + (r.w - size as f32) / 2.0;
                symbol(out, sign, p.on_accent(), size, x, r.middle());
                continue;
            }
        };
        icon_button(out, app, p, target, r, sign, ink);
    }

    let length = app.player.length;
    let time = match app.seeking {
        Some(share) => share * length,
        None => app.player.time(),
    };
    let share = if length > 0.0 { time / length } else { 0.0 };
    slider(
        out,
        app,
        p,
        Target::Seek,
        l.seek,
        share as f32,
        song.is_some(),
    );
    if song.is_some() {
        let top = l.seek.middle() - line_height(M.small) / 2.0;
        let gap = M.time as f32 / 2.0;
        let mut digits = [0u8; 20];
        let s = clock(time as u32, &mut digits);
        text_centered(out, s, M.small, l.seek.x - gap, top, p.text_dim);
        let s = clock(length as u32, &mut digits);
        text_centered(out, s, M.small, l.seek.right() + gap, top, p.text_dim);
    }
    let v = l.volume;
    let x = v.x - M.row_pad as f32 - M.icon as f32;
    symbol(out, Symbol::Speaker, p.text, M.icon, x, v.middle());
    let share = f32::from(app.player.volume) / 100.0;
    slider(out, app, p, Target::Volume, v, share, true);
}

fn slider(
    out: &mut PixmapMut,
    app: &App,
    p: Palette,
    target: Target,
    r: Rect,
    share: f32,
    on: bool,
) {
    let h = M.track as f32;
    let track = Rect::new(r.x, (r.middle() - h / 2.0).round(), r.w, h);
    capsule_fill(out, track, p.control().groove);
    if !on {
        return;
    }
    let end = r.w * share.clamp(0.0, 1.0);
    if end >= 1.0 {
        capsule_fill(out, Rect::new(track.x, track.y, end, h), p.accent);
    }
    let k = M.knob as f32 + if app.pressed == target { 2.0 } else { 0.0 };
    let x = (r.x + end).clamp(r.x + k / 2.0, r.right() - k / 2.0) - k / 2.0;
    let knob = Rect::new(x, track.middle() - k / 2.0, k, k);
    capsule_fill(out, knob, p.accent);
}

/// Text into `buf` without an allocation.
fn put<'a>(buf: &'a mut [u8; 20], args: std::fmt::Arguments) -> &'a str {
    use std::io::Write;
    let mut rest = &mut buf[..];
    let _ = rest.write_fmt(args);
    let left = rest.len();
    let end = buf.len() - left;
    std::str::from_utf8(&buf[..end]).unwrap_or_default()
}

fn number(n: usize, buf: &mut [u8; 20]) -> &str {
    put(buf, format_args!("{n}"))
}

fn clock(seconds: u32, buf: &mut [u8; 20]) -> &str {
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if h > 0 {
        put(buf, format_args!("{h}:{m:02}:{s:02}"))
    } else {
        put(buf, format_args!("{m}:{s:02}"))
    }
}
