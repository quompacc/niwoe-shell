//! Drawing the sheet that sets up a YubiKey.

use niwoe_i18n::t;
use niwoe_scene::draw::line_height;
use niwoe_scene::kit::{focus_ring, round_fill, text_fit};
use niwoe_tokens::{FileDialog, Palette};
use niwoe_ui::effect::Symbol;
use tiny_skia::PixmapMut;
use zeroize::Zeroizing;

use super::app::{App, Target, M};
use super::form::Spot;
use super::rekey::Tone;
use super::render::{extra, strong, touched};
use super::render_form;
use super::setup::{Setup, Stage};
use super::sheet::Places;

pub fn parts(out: &mut PixmapMut, app: &App, setup: &Setup, places: &Places, p: Palette) {
    let r = places.text;
    let (said, tone) = match setup.busy && app.touch {
        true => ([t!("Touch the YubiKey now"), ""], Tone::Plain),
        false => setup.text(app.finding),
    };
    let ink = match tone {
        Tone::Plain => p.text_dim,
        Tone::Warning => p.warning,
        Tone::Error => p.error,
    };
    let line = line_height(M.text);
    for (i, s) in said.into_iter().enumerate() {
        text_fit(out, s, M.text, r.x, r.y + i as f32 * line, r.w, ink);
    }
    // Once more at the end, to compare it with the paper.
    if setup.stage != Stage::Slot {
        secret(out, setup, places, p);
    }
    let (back, next) = setup.words();
    for (spot, r) in &places.spots {
        let touch = touched(app, Target::Form(*spot));
        match *spot {
            Spot::Place(i) => {
                let name = [t!("Slot 1 · short touch"), t!("Slot 2 · long touch")][i];
                let on = setup.slot == Some(i);
                extra(
                    out,
                    *r,
                    (Symbol::Shield, name, setup.state(i)),
                    on,
                    touch,
                    p,
                );
            }
            Spot::Touch => {
                let words = (
                    Symbol::Lock,
                    t!("Touch it every time"),
                    t!("For opening and for every saving"),
                );
                extra(out, *r, words, setup.touch, touch, p);
            }
            Spot::Own => {
                let words = (
                    Symbol::Pencil,
                    t!("Use a secret I have"),
                    t!("For a spare YubiKey, from your paper"),
                );
                extra(out, *r, words, setup.typed.is_some(), touch, p);
            }
            Spot::Back => render_form::word(out, *r, back, false, true, touch, p),
            _ => {
                let on = setup.ready(app.finding);
                render_form::word(out, *r, &next, true, on, touch, p);
            }
        }
    }
}

/// The secret in two lines, to write down or as it is typed.
fn secret(out: &mut PixmapMut, setup: &Setup, places: &Places, p: Palette) {
    let r = places.grade;
    let radius = M.card_radius as f32;
    round_fill(out, r, radius, FileDialog::fill(p));
    let typed = setup
        .typed
        .as_ref()
        .filter(|_| setup.stage == Stage::Secret);
    let lines = match typed {
        None => setup.secret(),
        Some(typed) => {
            focus_ring(out, p, r, radius);
            grouped(typed)
        }
    };
    let step = line_height(M.code) + M.row_pad as f32;
    let top = r.middle() - step + M.row_pad as f32 / 2.0;
    let x = r.x + M.card_pad as f32;
    let room = r.w - 2.0 * M.card_pad as f32;
    for (i, s) in lines.iter().enumerate() {
        strong(out, s, M.code, (x, top + i as f32 * step), room, p.text);
    }
}

/// What was typed so far, as the secret is shown.
fn grouped(typed: &str) -> [Zeroizing<String>; 2] {
    let line = |from: usize, end: usize| {
        let mut out = Zeroizing::new(String::with_capacity(typed.len() * 2 + 1));
        for (i, c) in typed.chars().enumerate().take(end).skip(from) {
            if i > from && i % 4 == 0 {
                out.push(' ');
            }
            out.push(c);
        }
        out
    };
    let mut lines = [line(0, 20), line(20, usize::MAX)];
    // Where the next one goes.
    lines[usize::from(typed.chars().count() > 20)].push('|');
    lines
}
