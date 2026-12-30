//! Drawing the folders, the list and the open mail.

use niwoe_i18n::t;
use niwoe_mail::desk::Line;
use niwoe_mail::sync::FetchError;
use niwoe_scene::draw::{line_height, symbol, text};
use niwoe_scene::input::{strong, top_in};
use niwoe_scene::kit::{
    capsule_fill, clipped, hairline, raised, round_fill, scroll_handle, sign_in, state_fill,
    text_fit, text_in, Rect,
};
use niwoe_scene::{format, scroll, Style};
use niwoe_tokens::Palette;
use niwoe_ui::effect::Symbol;
use tiny_skia::{Pixmap, PixmapMut};

use super::app::{App, Target, M};
use super::mails::Open;
use super::page::{Look, Page};
use super::tools::{Do, Tool};

/// Canvases that are kept from one frame to the next.
#[derive(Default)]
pub struct Scratch {
    pub side: Option<Pixmap>,
    list: Option<Pixmap>,
    read: Option<Pixmap>,
}

pub fn mails(out: &mut PixmapMut, app: &App, p: Palette, scratch: &mut Scratch) {
    let panes = app.mails.panes(app.width, app.height);
    if let Some(pane) = panes.list {
        head(out, app, pane, p);
        list(out, app, pane, p, &mut scratch.list);
        if panes.read.is_some() {
            let edge = Rect::new(pane.right() - 1.0, 0.0, 1.0, app.height as f32);
            hairline(out, p, edge);
        }
    }
    if let Some(pane) = panes.read {
        if panes.list.is_none() {
            let r = app.back();
            let (hover, pressed) = app.touch.on(Target::Back);
            if let Some(color) = state_fill(p, false, hover, pressed) {
                round_fill(out, r, M.radius as f32, color);
            }
            sign_in(out, Symbol::ChevronLeft, p.text, M.icon, r);
        }
        tools(out, app, p);
        read(out, app, pane, p, &mut scratch.read);
    }
}

fn tools(out: &mut PixmapMut, app: &App, p: Palette) {
    let open = app.mails.chosen.and_then(|id| app.mails.known(id));
    for (tool, r) in app.tools() {
        let on = match tool {
            Tool::Unread => open.is_some_and(|l| l.unread),
            Tool::Flag => open.is_some_and(|l| l.flagged),
            Tool::Move | Tool::Delete => false,
        };
        let sign = match tool {
            Tool::Unread => Symbol::Mail,
            Tool::Flag => Symbol::Bookmark,
            Tool::Move => Symbol::Folder,
            Tool::Delete => Symbol::Trash,
        };
        let (hover, pressed) = app.touch.on(Target::Tool(tool));
        if let Some(color) = state_fill(p, false, hover, pressed) {
            round_fill(out, r, M.radius as f32, color);
        }
        sign_in(out, sign, if on { p.accent } else { p.text }, M.icon, r);
    }
}

/// What lies over the rest: the menu, and what the provider refused.
pub fn over(out: &mut PixmapMut, app: &App, style: &Style) {
    if let Some(note) = app.note {
        let p = style.palette;
        let pad = M.pad as f32;
        let sign = M.icon as f32 + M.row_pad as f32;
        let w = niwoe_ui::measure_text(note, M.text).0 as f32 + sign + 2.0 * pad;
        let h = M.mail as f32 - pad;
        let r = Rect::new(
            app.width as f32 - pad - w,
            app.height as f32 - pad - h,
            w,
            h,
        );
        raised(out, r, style);
        symbol(
            out,
            Symbol::Warning,
            p.warning,
            M.icon,
            r.x + pad,
            r.middle(),
        );
        text_in(out, note, M.text, r, pad + sign, p.text);
    }
    if let Some(doing) = &app.doing {
        let beside = doing.folders.is_some();
        let state = |what| {
            let (hover, pressed) = app.touch.on(Target::Do(what));
            (what == Do::Folders && beside, hover, pressed)
        };
        for menu in std::iter::once(&doing.menu).chain(&doing.folders) {
            menu.paint(out, style, state);
        }
    }
}

fn head(out: &mut PixmapMut, app: &App, pane: Rect, p: Palette) {
    let x = pane.x + (M.side_pad + M.row_pad) as f32;
    let r = Rect::new(x, 0.0, pane.right() - x, M.head as f32);
    let room = r.w - M.pad as f32;
    strong(
        out,
        app.mails.title(),
        M.text,
        (x, top_in(r, M.text)),
        room,
        p.text,
    );
}

fn list(out: &mut PixmapMut, app: &App, pane: Rect, p: Palette, scratch: &mut Option<Pixmap>) {
    let mails = &app.mails;
    let now = format::now();
    clipped(out, scratch, pane, |out| {
        let first = (mails.list.0 / M.mail as f32) as usize;
        for (i, line) in mails.lines.iter().enumerate().skip(first) {
            let mut r = mails.line(i, pane);
            r.x -= pane.x;
            r.y -= pane.y;
            if r.y > pane.h {
                break;
            }
            let here = mails.chosen == Some(line.id);
            let touch = app.touch.on(Target::Mail(line.id));
            if let Some(color) = state_fill(p, here, touch.0, touch.1) {
                round_fill(out, r, M.radius as f32, color);
            }
            entry(out, line, r, now, p);
        }
        if mails.waits_older() {
            let last = mails.line(mails.lines.len(), pane);
            let r = Rect::new(0.0, last.y - pane.y, pane.w, M.row as f32);
            let dx = (M.side_pad + M.row_pad) as f32;
            text_in(
                out,
                t!("Fetching older mails …"),
                M.small,
                r,
                dx,
                p.text_dim,
            );
        }
    });
    if mails.lines.is_empty() {
        let word = match (mails.listed, app.fetching()) {
            (_, Some(so_far)) => so_far,
            (true, None) => t!("No mails here").to_owned(),
            (false, None) => String::new(),
        };
        let r = Rect::new(pane.x, pane.y, pane.w, M.row as f32);
        let dx = (M.side_pad + M.row_pad) as f32;
        text_in(out, &word, M.text, r, dx, p.text_dim);
    }
    let pad = M.side_pad as f32;
    let lane = Rect::new(pane.right() - pad, pane.y, pad, pane.h);
    if let Some(r) = scroll::handle(lane, pane.h, mails.list_height(), mails.list.0) {
        scroll_handle(out, p, r, false);
    }
}

fn entry(out: &mut PixmapMut, line: &Line, r: Rect, now: Option<format::Local>, p: Palette) {
    let pad = M.row_pad as f32;
    let (h, low) = (line_height(M.text), line_height(M.small));
    let gap = M.line_gap as f32;
    let top = (r.middle() - (2.0 * h + low) / 2.0 - gap).round();
    let step = (h + gap).round();
    let dot = M.dot as f32;
    if line.unread {
        let at = Rect::new(r.x + pad, top + (h - dot) / 2.0, dot, dot);
        capsule_fill(out, at, p.accent);
    }
    let x = r.x + 2.0 * pad + dot;
    let mut end = r.right() - pad;
    let when = format::short(format::local(line.date), now);
    end -= niwoe_ui::measure_text(&when, M.small).0 as f32;
    let first = Rect::new(x, top, 0.0, h);
    text(out, &when, M.small, end, top_in(first, M.small), p.text_dim);
    end -= pad;
    let signs = [
        (line.flagged, Symbol::Bookmark, p.accent),
        (line.attachment, Symbol::Document, p.text_dim),
        (line.doubtful, Symbol::Warning, p.warning),
    ];
    for (_, sign, ink) in signs.into_iter().filter(|s| s.0) {
        end -= M.icon as f32;
        symbol(out, sign, ink, M.icon, end, first.middle());
        end -= pad / 2.0;
    }
    let who = match line.who.is_empty() {
        true => t!("Unknown sender"),
        false => &line.who,
    };
    match line.unread {
        true => strong(out, who, M.text, (x, top), end - x, p.text),
        false => text_fit(out, who, M.text, x, top, end - x, p.text),
    }
    let room = r.right() - pad - x;
    let subject = match line.subject.is_empty() {
        true => t!("(no subject)"),
        false => &line.subject,
    };
    text_fit(out, subject, M.text, x, top + step, room, p.text);
    text_fit(
        out,
        &line.snippet,
        M.small,
        x,
        top + 2.0 * step,
        room,
        p.text_dim,
    );
}

fn read(out: &mut PixmapMut, app: &App, pane: Rect, p: Palette, scratch: &mut Option<Pixmap>) {
    let mails = &app.mails;
    let word = match &mails.open {
        Some(Open::Here(_, page)) => {
            clipped(out, scratch, pane, |out| {
                self::page(out, page, mails.read.0, pane.h, p)
            });
            let pad = M.pad as f32;
            let lane = Rect::new(pane.right() - pad, pane.y, pad, pane.h);
            if let Some(r) = scroll::handle(lane, pane.h, page.height, mails.read.0) {
                scroll_handle(out, p, r, false);
            }
            return;
        }
        Some(Open::Waits) => t!("Fetching the mail …"),
        Some(Open::Failed(FetchError::Offline)) => {
            t!("This mail is not on this computer yet, and there is no connection.")
        }
        Some(Open::Failed(FetchError::TooLarge)) => t!("This mail is larger than 25 MB."),
        Some(Open::Failed(FetchError::NotFound)) => t!("This mail is not there any more."),
        Some(Open::Failed(FetchError::Failed)) => t!("The mail could not be fetched."),
        None if mails.lines.is_empty() => return,
        None => t!("Choose a mail to read it."),
    };
    let pad = M.pad as f32;
    for (i, line) in niwoe_scene::input::wrap(word, M.text, pane.w - 2.0 * pad)
        .iter()
        .enumerate()
    {
        let y = pane.y + i as f32 * line_height(M.text);
        text(out, line, M.text, pane.x + pad, y, p.text_dim);
    }
}

fn page(out: &mut PixmapMut, page: &Page, scrolled: f32, view: f32, p: Palette) {
    let edge = Rect::new(
        M.pad as f32,
        page.edge - scrolled,
        page.width - 2.0 * M.pad as f32,
        1.0,
    );
    hairline(out, p, edge);
    let sign = M.icon as f32 + M.row_pad as f32;
    for piece in &page.pieces {
        let r = Rect {
            y: (piece.at.y - scrolled).round(),
            ..piece.at
        };
        if r.bottom() < 0.0 || r.y > view {
            continue;
        }
        let s = piece.text.as_str();
        let mut fit = |size, dx: f32, ink| text_fit(out, s, size, r.x + dx, r.y, r.w - dx, ink);
        match piece.look {
            Look::Subject => strong(out, s, M.title, (r.x, r.y), r.w, p.text),
            Look::Sender => strong(out, s, M.text, (r.x, r.y), r.w, p.text),
            Look::Dim => fit(M.small, 0.0, p.text_dim),
            Look::Quoted => fit(M.text, 0.0, p.text_dim),
            Look::Text => fit(M.text, 0.0, p.text),
            Look::Warning => {
                fit(M.text, sign, p.warning);
                symbol(out, Symbol::Warning, p.warning, M.icon, r.x, r.middle());
            }
            Look::Attachment => {
                fit(M.text, sign, p.text);
                symbol(out, Symbol::Document, p.text_dim, M.icon, r.x, r.middle());
            }
        }
    }
}
