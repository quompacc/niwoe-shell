//! Drawing the folders, the list and the open mail.

use std::ops::Range;

use niwoe_i18n::t;
use niwoe_mail::clean::LinkVerdict;
use niwoe_mail::desk::Line;
use niwoe_mail::letter::Answer;
use niwoe_mail::sync::FetchError;
use niwoe_scene::area;
use niwoe_scene::draw::{line_height, symbol, text};
use niwoe_scene::input::{self, button, strong, top_in};
use niwoe_scene::kit::{
    capsule_fill, clipped, file_fit, hairline, raised, round_fill, scroll_handle, sign_in,
    state_fill, text_fit, text_in, Rect,
};
use niwoe_scene::{format, scroll, Style};
use niwoe_tokens::{Color, Palette};
use niwoe_ui::effect::Symbol;
use tiny_skia::{Pixmap, PixmapMut};

use super::app::{App, Target, M};
use super::art::link_word;
use super::mails::{shelf_word, Mails, Open};
use super::page::{keep_place, Look, Page, Piece};
use super::render_people::Faces;
use super::tools::{Do, Tool};

/// Canvases and pictures that are kept from one frame to the next.
#[derive(Default)]
pub struct Scratch {
    pub side: Option<Pixmap>,
    pub list: Option<Pixmap>,
    pub read: Option<Pixmap>,
    pub faces: Faces,
}

pub fn mails(out: &mut PixmapMut, app: &App, p: Palette, scratch: &mut Scratch) {
    let panes = app.mails.panes(app.width, app.height);
    if let Some(pane) = panes.list {
        head(out, app, pane, p);
        if let Some(r) = app.mails.search_place(app.width, app.height) {
            let search = &app.mails.search;
            let hint = t!("Search##field");
            input::search(out, &search.field, (r, M.radius as f32), search.on, hint, p);
        }
        list(out, app, pane, p, &mut scratch.list);
        if panes.read.is_some() {
            let edge = Rect::new(pane.right() - 1.0, 0.0, 1.0, app.height as f32);
            hairline(out, p, edge);
        }
    }
    if let Some(pane) = panes.read.filter(|_| app.desk.writing.is_none()) {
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
            Tool::Answer(_) | Tool::Move | Tool::Delete => false,
        };
        let sign = match tool {
            Tool::Answer(Answer::Reply) => Symbol::Reply,
            Tool::Answer(Answer::ReplyAll) => Symbol::ReplyAll,
            Tool::Answer(Answer::Forward) => Symbol::Forward,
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

/// A card at the lower edge, `at` the left or the right end of `room`.
fn card(out: &mut PixmapMut, room: Rect, right: bool, lines: &[(Symbol, &str)], style: &Style) {
    let p = style.palette;
    let pad = M.pad as f32;
    let sign = M.icon as f32 + M.row_pad as f32;
    let widths = lines
        .iter()
        .map(|(_, line)| niwoe_ui::measure_text(line, M.text).0 as f32);
    // The letters are measured in whole pixels.
    let w = widths.fold(0.0, f32::max) + sign + 2.0 * pad + 1.0;
    let w = w.min(room.w - 2.0 * pad);
    let row = M.row as f32;
    let h = row * lines.len() as f32 + pad;
    let x = if right {
        room.right() - pad - w
    } else {
        room.x + pad
    };
    let r = Rect::new(x, room.bottom() - pad - h, w, h);
    raised(out, r, style);
    for (i, (symbol_, line)) in lines.iter().enumerate() {
        let r = Rect::new(
            r.x + pad,
            r.y + pad / 2.0 + i as f32 * row,
            w - 2.0 * pad,
            row,
        );
        let ink = match symbol_ {
            Symbol::Warning => p.warning,
            _ => p.text_dim,
        };
        symbol(out, *symbol_, ink, M.icon, r.x, r.middle());
        let y = top_in(r, M.text);
        text_fit(out, line, M.text, r.x + sign, y, r.w - sign, p.text);
    }
}

/// What lies over the rest: the menu, what the provider refused, where a
/// link goes.
pub fn over(out: &mut PixmapMut, app: &App, style: &Style) {
    let whole = Rect::new(0.0, 0.0, app.width as f32, app.height as f32);
    if let Some(note) = app.note {
        card(out, whole, true, &[(Symbol::Warning, note)], style);
    }
    let link = match app.touch.over {
        Target::Link(n) if app.note.is_none() => app.mails.link(n),
        _ => None,
    };
    let pane = app.mails.panes(app.width, app.height).read;
    if let (Some(link), Some(pane)) = (link, pane) {
        let mut lines = vec![(Symbol::Globe, link.href.as_str())];
        if let LinkVerdict::Suspicious(why) = &link.verdict {
            lines.extend(why.iter().map(|w| (Symbol::Warning, link_word(*w))));
        }
        card(out, pane, false, &lines, style);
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
            let place = mails.search.finds().then(|| mails.shelf(line.folder));
            let place = place.flatten().map(|s| shelf_word(s).0);
            entry(out, line, place, r, now, p);
        }
        let below = Rect::new(0.0, 0.0, pane.w, pane.h);
        if let Some(r) = mails.further_place(below) {
            let goes = mails.goes_further();
            let touch = app.touch.on(Target::Further);
            if let Some(color) = state_fill(p, false, touch.0, touch.1).filter(|_| goes) {
                round_fill(out, r, M.radius as f32, color);
            }
            let ink = if goes { p.accent } else { p.text_dim };
            text_in(out, mails.further_word(), M.text, r, M.row_pad as f32, ink);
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
            _ if mails.search.finds() => match mails.listed {
                true => t!("Nothing found").to_owned(),
                false => String::new(),
            },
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

/// `place`: the folder it lies in, when the list has mails of several.
fn entry(
    out: &mut PixmapMut,
    line: &Line,
    place: Option<&str>,
    r: Rect,
    now: Option<format::Local>,
    p: Palette,
) {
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
    let below = match place {
        Some(place) if line.snippet.is_empty() => place.into(),
        Some(place) => format!("{place} · {}", line.snippet).into(),
        None => std::borrow::Cow::from(&line.snippet),
    };
    text_fit(out, &below, M.small, x, top + 2.0 * step, room, p.text_dim);
}

fn read(out: &mut PixmapMut, app: &App, pane: Rect, p: Palette, scratch: &mut Option<Pixmap>) {
    let mails = &app.mails;
    let word = match &mails.open {
        Some(Open::Here(_, page)) => {
            clipped(out, scratch, pane, |out| {
                self::page(out, app, page, mails.read.0, pane.h, p);
                if let Some(top) = page.web {
                    self::picture(out, mails, top - mails.read.0, p);
                }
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

/// The picture of a mail with a design, pixel for pixel.
fn picture(out: &mut PixmapMut, mails: &Mails, top: f32, p: Palette) {
    let x = M.pad;
    let Some((drawn, _)) = &mails.art.drawn else {
        let word = t!("Drawing the mail …");
        return text(out, word, M.small, x as f32, top, p.text_dim);
    };
    out.draw_pixmap(
        niwoe_ui::scale::px(x),
        niwoe_ui::scale::px(top.round() as i32),
        drawn.picture.as_ref(),
        &tiny_skia::PixmapPaint::default(),
        tiny_skia::Transform::identity(),
        None,
    );
}

fn page(out: &mut PixmapMut, app: &App, page: &Page, scrolled: f32, view: f32, p: Palette) {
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
            Look::Quoted => written(out, app, piece, r, p.text_dim, p),
            Look::Text => written(out, app, piece, r, p.text, p),
            Look::Warning => {
                fit(M.text, sign, p.warning);
                symbol(out, Symbol::Warning, p.warning, M.icon, r.x, r.middle());
            }
            Look::Load => {
                let word = match app.mails.loading {
                    true => t!("Loading …"),
                    false => s,
                };
                let touch = app.touch.on(Target::Pictures);
                button(out, r, word, (false, !app.mails.loading), touch, p);
            }
            Look::Turn => {
                let touch = app.touch.on(Target::Design);
                button(out, r, s, (false, true), touch, p);
            }
            Look::Attachment(i) => file(out, app, i, s, r, p),
        }
    }
}

/// A line of the mail's text, with what is marked and the links in it.
fn written(out: &mut PixmapMut, app: &App, piece: &Piece, r: Rect, ink: Color, p: Palette) {
    let Some(Open::Here(mail, _)) = &app.mails.open else {
        return;
    };
    let (text_, line) = (&mail.text, &piece.range);
    let (from, to) = app.mails.marked();
    area::mark(out, text_, line, &(from..to), (r.x, r.y), p);
    let mut at = line.start;
    let say = |out: &mut PixmapMut, part: Range<usize>, ink| {
        let place = area::part(text_, line, &part);
        if let Some((x, w)) = place {
            text(out, &text_[part], M.text, r.x + x, r.y, ink);
            return Rect::new(r.x + x, r.bottom() - 2.0, w, 1.0);
        }
        Rect::default()
    };
    let first = mail.links.partition_point(|(l, _)| l.end <= line.start);
    for (i, (link, _)) in mail.links.iter().enumerate().skip(first) {
        if link.start >= line.end {
            break;
        }
        let (start, end) = (link.start.max(at), link.end.min(line.end));
        say(out, at..start, ink);
        let under = say(out, start..end, p.accent);
        if app.touch.over == Target::Link(i) {
            round_fill(out, under, 0.0, p.accent);
        }
        at = end;
    }
    say(out, at..line.end, ink);
}

/// A file of the mail: the row opens it, the button at its end keeps it.
fn file(out: &mut PixmapMut, app: &App, i: usize, name: &str, r: Rect, p: Palette) {
    let radius = M.radius as f32;
    let button = keep_place(r);
    for (target, r) in [(Target::File(i), r), (Target::KeepFile(i), button)] {
        let (hover, pressed) = app.touch.on(target);
        if let Some(color) = state_fill(p, false, hover, pressed) {
            round_fill(out, r, radius, color);
        }
    }
    let x = r.x + M.gap_small as f32;
    symbol(out, Symbol::Paperclip, p.text_dim, M.icon, x, r.middle());
    let x = x + M.icon as f32 + M.row_pad as f32;
    let size = match &app.mails.open {
        Some(Open::Here(mail, _)) => mail.attachments.get(i).map_or(0, |a| a.size),
        _ => 0,
    };
    let size = format!(" · {}", format::size(size));
    let at = (x, top_in(r, M.text));
    file_fit(out, name, &size, M.text, at, button.x - x, p.text);
    sign_in(out, Symbol::Download, p.text_dim, M.icon, button);
}
