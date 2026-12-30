//! Drawing the form of an entry, and the sheets before the window.

use niwoe_i18n::t;
use niwoe_scene::draw::{line_height, symbol, text, text_centered, with_alpha};
use niwoe_scene::field::Field;
use niwoe_scene::kit::{
    button_ground, capsule_fill, clipped, focus_ring, rim, round_fill, shadow, state_fill,
    text_fit, text_in, Rect,
};
use niwoe_scene::Style;
use niwoe_tokens::{Elevation, FileDialog, Hub, Palette};
use niwoe_ui::effect::Symbol;
use tiny_skia::{Pixmap, PixmapMut};

use super::app::{App, Open, Target, M};
use super::area;
use super::folders::name_field;
use super::form::{Form, Spot};
use super::render::{strong, top_in, touched};
use super::sheet::{words, Grade, Places, Recipe, Sheet, KINDS};

/// The text of a field in `r`, with caret and selection if it has the
/// keyboard.
pub fn contents(out: &mut PixmapMut, field: &Field, r: Rect, on: bool, empty: &str, p: Palette) {
    let line = line_height(M.text);
    let top = r.middle() - line / 2.0;
    // Without the keyboard it shows from the start.
    let from = match on {
        true => field.first(r.w, M.text),
        false => {
            field.hidden.set(0.0);
            0
        }
    };
    let width = |s: &str| niwoe_ui::measure_text(s, M.text).0 as f32;
    if field.text.is_empty() {
        text_fit(out, empty, M.text, r.x, top, r.w, p.text_dim);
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

fn ground(out: &mut PixmapMut, r: Rect, on: bool, p: Palette) {
    let radius = M.radius as f32;
    round_fill(out, r, radius, FileDialog::selected(p));
    if on {
        focus_ring(out, p, r, radius);
    }
}

/// A small button with a sign; whether what it does is on.
fn key(
    out: &mut PixmapMut,
    app: &App,
    target: Target,
    b: Rect,
    sign: Symbol,
    on: bool,
    p: Palette,
) {
    let (hover, pressed) = touched(app, target);
    if let Some(color) = state_fill(p, false, hover, pressed) {
        round_fill(out, b, M.radius as f32, color);
    }
    let x = b.x + (b.w - M.button_icon as f32) / 2.0;
    let ink = if on { p.accent } else { p.text };
    symbol(out, sign, ink, M.button_icon, x, b.middle());
}

/// A button with a word: the one that does it is in the accent.
pub fn word(
    out: &mut PixmapMut,
    r: Rect,
    s: &str,
    main: bool,
    on: bool,
    touch: (bool, bool),
    p: Palette,
) {
    let radius = r.h / 2.0;
    let ink = match (main, on) {
        (true, true) => {
            round_fill(out, r, radius, p.accent);
            if let Some(over) = state_fill(p, false, touch.0, touch.1) {
                round_fill(out, r, radius, over);
            }
            p.on_accent()
        }
        (true, false) => {
            round_fill(out, r, radius, FileDialog::fill(p));
            p.text_dim
        }
        _ => {
            button_ground(out, p, r, radius, touch);
            p.text
        }
    };
    text_centered(out, s, M.text, r.x + r.w / 2.0, top_in(r, M.text), ink);
}

/// The buttons in the head.
pub fn tools(out: &mut PixmapMut, app: &App, o: &Open, p: Palette) {
    for (target, r) in app.tools() {
        let sign = match target {
            Target::Form(Spot::Save) => {
                let s = super::edit::save_word(o);
                word(out, r, s, true, !o.busy, touched(app, target), p);
                continue;
            }
            Target::Form(_) => {
                word(out, r, t!("Discard"), false, true, touched(app, target), p);
                continue;
            }
            Target::Rekey if r.w > r.h => {
                let s = super::edit::rekey_word();
                word(out, r, s, false, true, touched(app, target), p);
                continue;
            }
            Target::Rekey => Symbol::Key,
            Target::New => Symbol::Plus,
            Target::Edit => Symbol::Pencil,
            Target::Restore => Symbol::Undo,
            _ => Symbol::Trash,
        };
        key(out, app, target, r, sign, false, p);
    }
}

pub fn form(out: &mut PixmapMut, app: &App, o: &Open, form: &Form, p: Palette) {
    let body = app.body();
    let at = |r: Rect| Rect {
        x: r.x - body.x,
        y: r.y - body.y - o.scroll,
        ..r
    };
    if let (Some(error), Some((_, first))) = (&form.error, form.captions.first()) {
        let r = at(*first);
        let y = M.side_pad as f32 - o.scroll;
        text_fit(out, error, M.text, r.x, y, r.w, p.error);
    }
    for (caption, r) in &form.captions {
        let r = at(*r);
        text(out, caption, M.small, r.x, r.y, p.text_dim);
    }
    for card in &form.cards {
        round_fill(out, at(*card), M.card_radius as f32, FileDialog::fill(p));
    }
    for (label, r) in &form.rows {
        let r = at(*r);
        let x = r.x + M.card_pad as f32;
        let end = match r.w < M.lines_min as f32 {
            true => M.label_small,
            false => M.label,
        };
        let room = (end - M.row_pad) as f32;
        text_fit(out, label, M.text, x, top_in(r, M.text), room, p.text_dim);
    }
    for (spot, r) in &form.places {
        let r = at(*r);
        if r.bottom() < 0.0 || r.y > body.h {
            continue;
        }
        let on = form.focus == *spot && !o.busy;
        let target = Target::Form(*spot);
        match *spot {
            Spot::Value(i) if i + 1 == form.slots.len() => {
                note(out, &form.slots[i].value, r, on, body.h, p);
            }
            Spot::Value(i) => {
                ground(out, r, on, p);
                let slot = &form.slots[i];
                if slot.is_hidden() {
                    let dots = slot.dots();
                    contents(out, &dots, Form::inner(r), on, "", p);
                    slot.value.hidden.set(dots.hidden.get());
                } else {
                    contents(out, &slot.value, Form::inner(r), on, "", p);
                }
            }
            Spot::Name(i) => {
                ground(out, r, on, p);
                let empty = match form.slots[i].secret {
                    true => t!("What for?"),
                    false => t!("Name##field"),
                };
                contents(out, &form.slots[i].name, Form::inner(r), on, empty, p);
            }
            Spot::Folder | Spot::Expires => {
                let (field, empty) = match spot {
                    Spot::Folder => (&form.folder, ""),
                    _ => (&form.expiry.field, t!("Never##expires")),
                };
                ground(out, r, on, p);
                let mut inner = Form::inner(r);
                let icon = M.icon as f32;
                let x = inner.right() - icon;
                symbol(out, Symbol::ChevronDown, p.text_dim, M.icon, x, r.middle());
                inner.w -= icon + M.row_pad as f32;
                contents(out, field, inner, on, empty, p);
            }
            Spot::Show(i) => key(out, app, target, r, Symbol::Eye, form.slots[i].shown, p),
            Spot::Make => key(out, app, target, r, Symbol::Refresh, false, p),
            Spot::Remove(_) => key(out, app, target, r, Symbol::Close, false, p),
            Spot::More(secret) => {
                let (hover, pressed) = touched(app, target);
                if let Some(color) = state_fill(p, false, hover, pressed) {
                    round_fill(out, r, M.radius as f32, color);
                }
                let pad = M.side_pad as f32;
                symbol(out, Symbol::Plus, p.accent, M.icon, r.x + pad, r.middle());
                let s = match secret {
                    true => t!("Password"),
                    false => t!("Other field"),
                };
                let x = r.x + pad + M.icon as f32 + M.row_pad as f32;
                let room = r.right() - x;
                text_fit(out, s, M.text, x, top_in(r, M.text), room, p.text);
            }
            _ => {}
        }
    }
    if let Some(list) = form.list() {
        choices(out, app, form, at(list), p);
    }
}

fn note(out: &mut PixmapMut, field: &Field, r: Rect, on: bool, height: f32, p: Palette) {
    let radius = M.card_radius as f32;
    round_fill(out, r, radius, FileDialog::fill(p));
    if on {
        focus_ring(out, p, r, radius);
    }
    let inner = Form::inner(r);
    let line = line_height(M.text);
    let top = r.y + M.row_pad as f32;
    let lines = area::lines(&field.text, inner.w);
    let width = |s: &str| niwoe_ui::measure_text(s, M.text).0 as f32;
    let (a, b) = field.selection();
    for (i, l) in lines.iter().enumerate() {
        let y = top + i as f32 * line;
        if y + line < 0.0 || y > height {
            continue;
        }
        let (from, to) = (a.clamp(l.start, l.end), b.clamp(l.start, l.end));
        if on && from != to {
            let x = inner.x + width(&field.text[l.start..from]);
            let w = width(&field.text[from..to]);
            let mark = with_alpha(p.accent, Hub::DEFAULT.accent_alpha);
            round_fill(out, Rect::new(x, y, w, line), 0.0, mark);
        }
        let s = &field.text[l.clone()];
        // A space at the break may hang over the edge.
        text(out, s.trim_end(), M.text, inner.x, y, p.text);
    }
    if on {
        let (i, x) = area::caret(&field.text, &lines, field.caret);
        let x = (inner.x + x.min(inner.w)).round();
        let y = top + i as f32 * line;
        round_fill(out, Rect::new(x, y, 1.0, line), 0.0, p.text);
    }
}

/// What there is to choose from, below the field.
fn choices(out: &mut PixmapMut, app: &App, form: &Form, list: Rect, p: Palette) {
    let radius = M.radius as f32;
    round_fill(out, list, radius, p.surface_alt);
    rim(out, list, radius, FileDialog::selected(p));
    for (i, (sign, s)) in form.offers().into_iter().enumerate() {
        let r = Form::list_row(list, i);
        let (hover, pressed) = touched(app, Target::Form(Spot::Choice(i)));
        if let Some(color) = state_fill(p, form.choice == Some(i), hover, pressed) {
            round_fill(out, r, radius, color);
        }
        let pad = M.side_pad as f32;
        symbol(out, sign, p.text_dim, M.icon, r.x + pad, r.middle());
        let x = r.x + 2.0 * pad + M.icon as f32;
        let room = r.right() - x - pad;
        text_fit(out, &s, M.text, x, top_in(r, M.text), room, p.text);
    }
}

pub fn sheet(
    out: &mut PixmapMut,
    app: &App,
    sheet: &Sheet,
    style: &Style,
    scratch: &mut Option<Pixmap>,
) {
    let p = style.palette;
    let all = Rect::new(0.0, 0.0, app.width as f32, app.height as f32);
    round_fill(out, all, 0.0, with_alpha(p.surface, M.veil));
    let places = sheet.places(app.width, app.height);
    let r = places.sheet;
    let radius = M.card_radius as f32;
    shadow(out, r, radius, Elevation::ISLAND, style.light);
    round_fill(out, r, radius, p.surface_alt);
    rim(out, r, radius, FileDialog::selected(p));
    let t = places.title;
    let title = match sheet {
        Sheet::Make(_) => t!("Make a password"),
        Sheet::Forget(_) | Sheet::ForgetFolder(_) => t!("Delete for ever?"),
        Sheet::Name(_) => t!("Rename folder"),
        Sheet::Renew => t!("Renew encryption?"),
        Sheet::Key(_) => t!("Change master password"),
        Sheet::SetUp(_) => t!("Set up YubiKey"),
    };
    strong(out, title, M.title, (t.x, t.y), t.w, p.text);
    match sheet {
        Sheet::Key(rekey) => return super::render_rekey::parts(out, app, rekey, &places, p),
        Sheet::SetUp(setup) => return super::render_setup::parts(out, app, setup, &places, p),
        Sheet::Make(recipe) => make(out, app, recipe, &places, p, scratch),
        Sheet::Name(naming) => {
            let r = name_field(places.text);
            ground(out, r, true, p);
            contents(out, &naming.field, Form::inner(r), true, "", p);
            if let Some(error) = naming.error {
                let y = r.bottom() + M.row_pad as f32;
                text_fit(out, error, M.text, r.x, y, r.w, p.error);
            }
        }
        Sheet::Forget(_) | Sheet::ForgetFolder(_) | Sheet::Renew => {
            let r = places.text;
            let said = match sheet {
                Sheet::Renew => [
                    t!("The file gets the strongest encryption phones can open."),
                    t!("Very old programs may no longer open it."),
                ],
                Sheet::ForgetFolder(_) => [
                    t!("The folder and everything in it goes."),
                    t!("This cannot be undone."),
                ],
                _ => [
                    t!("The entry and its earlier versions go."),
                    t!("This cannot be undone."),
                ],
            };
            for (i, s) in said.into_iter().enumerate() {
                let y = r.y + i as f32 * line_height(M.text);
                text_fit(out, s, M.text, r.x, y, r.w, p.text_dim);
            }
        }
    }
    let (back, does) = words(sheet);
    for (spot, r) in &places.spots {
        let touch = touched(app, Target::Form(*spot));
        match spot {
            Spot::Take | Spot::Do => word(out, *r, does, true, true, touch, p),
            Spot::Back => word(out, *r, back, false, true, touch, p),
            _ => {}
        }
    }
}

fn make(
    out: &mut PixmapMut,
    app: &App,
    recipe: &Recipe,
    places: &Places,
    p: Palette,
    scratch: &mut Option<Pixmap>,
) {
    let r = places.text;
    let radius = M.radius as f32;
    round_fill(out, r, radius, FileDialog::fill(p));
    // In two lines when it is long.
    let inner = Rect {
        w: r.w - (M.button + 3 * M.side_pad) as f32 - M.side_pad as f32,
        x: r.x + M.card_pad as f32,
        ..r
    };
    let line = line_height(M.text);
    clipped(out, scratch, inner, |out| {
        let lines = area::lines(&recipe.made, inner.w);
        let top = (inner.h - lines.len() as f32 * line) / 2.0;
        for (i, l) in lines.into_iter().enumerate() {
            let y = top + i as f32 * line;
            text(out, &recipe.made[l], M.text, 0.0, y, p.text);
        }
    });

    let g = places.grade;
    let (said, share, ink) = match recipe.grade() {
        Grade::Weak => (t!("Too weak"), 0.33, p.warning),
        Grade::Good => (t!("Good"), 0.66, p.accent),
        Grade::Strong => (t!("Very good"), 1.0, p.success),
    };
    text(out, said, M.text, g.x, g.y, p.text);
    let bits = t!("{bits} bits", bits = recipe.bits() as u32);
    let w = niwoe_ui::measure_text(&bits, M.small).0 as f32;
    text(out, &bits, M.small, g.right() - w, g.y, p.text_dim);
    let track = M.track as f32;
    let bar = Rect::new(g.x, g.bottom() - track, g.w, track);
    capsule_fill(out, bar, p.control().groove);
    capsule_fill(
        out,
        Rect {
            w: bar.w * share,
            ..bar
        },
        ink,
    );

    for (spot, r) in &places.spots {
        let target = Target::Form(*spot);
        match *spot {
            Spot::Again => key(out, app, target, *r, Symbol::Refresh, false, p),
            Spot::Length => {
                let y = r.y - line;
                text(out, t!("Length"), M.text, r.x, y, p.text);
                let n = recipe.taste.length.to_string();
                let w = niwoe_ui::measure_text(&n, M.text).0 as f32;
                text(out, &n, M.text, r.right() - w, y, p.text);
                let bar = Rect::new(r.x, (r.middle() - track / 2.0).round(), r.w, track);
                capsule_fill(out, bar, p.control().groove);
                let k = M.knob as f32;
                let x = r.x + (r.w - k) * recipe.share();
                capsule_fill(
                    out,
                    Rect {
                        w: x - r.x + k / 2.0,
                        ..bar
                    },
                    p.accent,
                );
                capsule_fill(out, Rect::new(x, bar.middle() - k / 2.0, k, k), p.accent);
            }
            Spot::Letters(i) => {
                let on = recipe.kinds()[i];
                let (hover, pressed) = touched(app, target);
                round_fill(out, *r, radius, FileDialog::fill(p));
                if on {
                    let ground = with_alpha(p.accent, Hub::DEFAULT.accent_alpha);
                    round_fill(out, *r, radius, ground);
                    rim(out, *r, radius, p.accent);
                }
                if let Some(over) = state_fill(p, false, hover, pressed) {
                    round_fill(out, *r, radius, over);
                }
                let w = niwoe_ui::measure_text(KINDS[i], M.text).0 as f32;
                let ink = if on { p.text } else { p.text_dim };
                text_in(out, KINDS[i], M.text, *r, (r.w - w) / 2.0, ink);
            }
            _ => {}
        }
    }
}
