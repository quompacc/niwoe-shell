//! Drawing the middle: covers, artists, songs, an album, the folders; and
//! the menu.

use niwoe_i18n::t;
use niwoe_scene::draw::{line_height, rounded, stroke, symbol, text, text_centered};
use niwoe_scene::kit::{
    clipped, focus_ring, round_fill, shadow, state_fill, text_fit, text_in, Rect,
};
use niwoe_tokens::{Elevation, FileDialog, Palette};
use niwoe_ui::effect::Symbol;
use tiny_skia::PixmapMut;

use super::app::{count_albums, count_songs, App, Line, Shown, View};
use super::layout::Target;
use super::menu::Menu;
use super::render::{
    icon_button, main_ground, picture, round_button, touched, two_lines, Frame, M,
};
use crate::covers::Covers;
use crate::tags;

pub fn middle(out: &mut PixmapMut, app: &App, f: &mut Frame) {
    if app.layout.body.w <= 0.0 {
        // The queue lies there.
        return;
    }
    let p = f.style.palette;
    head(out, app, p);
    if let View::Album(..) = app.view {
        album(out, app, f);
    }
    if app.shown.len() == 0 && !matches!(app.shown, Shown::Folders(_)) {
        empty(out, app, p);
        return;
    }
    let area = app.layout.body;
    let covers = &mut *f.covers;
    let grid = &app.grid;
    clipped(out, f.scratch, area, |out| {
        for i in grid.visible(app.scroll) {
            let mut r = grid.rect(i, app.scroll);
            r.x -= area.x;
            r.y -= area.y;
            match &app.shown {
                Shown::Albums(list) => cover(out, app, p, covers, list[i], i, r),
                Shown::Artists(list) => artist(out, app, p, covers, list[i], i, r),
                Shown::Songs(list) => song(out, app, p, &list[i], i, r),
                Shown::Folders(list) => folder(out, app, p, &list[i], i, r),
                Shown::Nothing => {}
            }
        }
    });
    if matches!(app.shown, Shown::Folders(_)) {
        let [add, again] = app.folder_buttons();
        labelled(out, app, p, Target::AddFolder, add, t!("Add a folder …"));
        labelled(out, app, p, Target::ReadAgain, again, t!("Read again"));
    }
    if let (Some([play, mix]), false) = (app.play_buttons(), matches!(app.view, View::Album(..))) {
        play_buttons(out, app, p, play, mix);
    }
    scrollbar(out, app, p);
}

fn head(out: &mut PixmapMut, app: &App, p: Palette) {
    let h = app.layout.head;
    let mut x = h.x;
    if let Some((from, _)) = &app.back {
        let name = match from {
            View::Artist(name) | View::List(name) => name,
            View::Artists => t!("Artists"),
            View::Songs => t!("Songs"),
            View::YouTube => "YouTube",
            View::Folders => t!("Music folders"),
            _ => t!("Albums"),
        };
        let ink = if app.hover == Target::Back {
            p.text
        } else {
            p.text_dim
        };
        let icon = M.icon_small;
        symbol(out, Symbol::ChevronLeft, ink, icon, x, h.middle());
        let r = Rect::new(x + icon as f32 + 6.0, h.y, h.w, h.h);
        text_fit(
            out,
            name,
            M.text,
            r.x,
            h.middle() - line_height(M.text) / 2.0,
            180.0,
            ink,
        );
        if matches!(app.view, View::Album(..)) {
            return;
        }
        x = r.x + (niwoe_ui::measure_text(name, M.text).0 as f32).min(180.0) + M.gap as f32;
    } else if matches!(app.view, View::Album(..)) {
        return;
    }
    let end = app
        .play_buttons()
        .map_or(h.right(), |[play, _]| play.x - M.gap as f32);
    let title = app.title();
    let top = h.middle() - line_height(M.heading) / 2.0;
    text_fit(out, title, M.heading, x, top, end - x, p.text);
    let x = x + niwoe_ui::measure_text(title, M.heading).0 as f32 + M.side_pad as f32;
    let ink = if app.failed { p.warning } else { p.text_dim };
    let top = h.middle() - line_height(M.text) / 2.0 + 1.0;
    text_fit(out, &app.subtitle(), M.text, x, top, end - x, ink);
}

fn empty(out: &mut PixmapMut, app: &App, p: Palette) {
    let b = app.layout.body;
    let (line, hint) = match app.view {
        View::YouTube if app.tube.busy || app.tube.failed || app.tube.asked.is_empty() => return,
        View::List(_) => (
            t!("This list is still empty"),
            t!("Add songs with the second mouse button"),
        ),
        _ if !app.query().is_empty() || app.view == View::YouTube => (t!("Nothing found"), ""),
        _ if app.reading => return,
        _ => (
            t!("No music here yet"),
            t!("Put music into your music folder, or choose another one at the bottom left"),
        ),
    };
    let middle = b.x + b.w / 2.0;
    let y = b.y + b.h * 0.3;
    let size = M.row as u32;
    symbol(
        out,
        Symbol::Music,
        p.text_dim,
        size,
        middle - size as f32 / 2.0,
        y,
    );
    let y = y + M.row as f32;
    text_centered(out, line, M.artist, middle, y, p.text);
    text_centered(
        out,
        hint,
        M.text,
        middle,
        y + M.row_pad as f32 * 2.4,
        p.text_dim,
    );
}

fn mark(out: &mut PixmapMut, app: &App, p: Palette, i: usize, r: Rect, radius: f32) {
    if app.cursor == Some(i) && !app.typing {
        focus_ring(out, p, r, radius);
    }
}

fn cover(
    out: &mut PixmapMut,
    app: &App,
    p: Palette,
    covers: &mut Covers,
    album: usize,
    i: usize,
    r: Rect,
) {
    let Some(a) = app.library.albums.get(album) else {
        return;
    };
    let first = a.songs.first().map(|&s| &app.library.songs[s]);
    let square = Rect::new(r.x, r.y, r.w, r.w);
    let radius = M.cover_radius as f32;
    picture(out, p, covers, first, square, radius);
    let hover = app.hover == Target::Item(i);
    if hover {
        round_fill(out, square, radius, FileDialog::selected(p));
    }
    mark(out, app, p, i, square, radius);
    let plays = app.player.song();
    let here = plays.is_some_and(|s| a.songs.iter().any(|&i| app.library.songs[i].path == s.path));
    let ink = if here { p.accent } else { p.text };
    let y = square.bottom() + M.tile_gap as f32;
    text_fit(out, &a.name, M.text, r.x, y, r.w, ink);
    let y = y + line_height(M.text) + 2.0;
    text_fit(out, &a.artist, M.small, r.x, y, r.w, p.text_dim);
}

fn artist(
    out: &mut PixmapMut,
    app: &App,
    p: Palette,
    covers: &mut Covers,
    artist: usize,
    i: usize,
    r: Rect,
) {
    let Some(a) = app.library.artists.get(artist) else {
        return;
    };
    let radius = M.tile_radius as f32;
    round_fill(out, r, radius, FileDialog::fill(p));
    let (hover, pressed) = touched(app, Target::Item(i));
    if let Some(color) = state_fill(p, false, hover, pressed) {
        round_fill(out, r, radius, color);
    }
    mark(out, app, p, i, r, radius);
    let album = a.albums.first().and_then(|&i| app.library.albums.get(i));
    let first = album.and_then(|a| a.songs.first());
    let side = M.tile_picture as f32;
    let c = Rect::new(r.x + M.tile_pad as f32, r.middle() - side / 2.0, side, side);
    picture(
        out,
        p,
        covers,
        first.map(|&s| &app.library.songs[s]),
        c,
        side / 2.0,
    );
    let x = c.right() + M.side_pad as f32;
    let room = r.right() - M.tile_pad as f32 - x;
    let below = count_albums(a.albums.len());
    two_lines(
        out,
        &a.name,
        &below,
        x,
        r.middle(),
        room,
        p.text,
        p.text_dim,
    );
}

fn song(out: &mut PixmapMut, app: &App, p: Palette, line: &Line, i: usize, r: Rect) {
    let plays = app.plays(&line.song);
    let (hover, pressed) = touched(app, Target::Item(i));
    let radius = M.row_radius as f32;
    if let Some(color) = state_fill(p, plays, hover, pressed) {
        round_fill(out, r, radius, color);
    }
    mark(out, app, p, i, r, radius);
    let number = Rect::new(r.x, r.y, M.number as f32, r.h);
    let middle = number.x + number.w / 2.0;
    let small = r.middle() - line_height(M.small) / 2.0;
    if plays || hover {
        let size = M.icon_small - 2;
        let ink = if plays { p.accent } else { p.text };
        symbol(
            out,
            Symbol::Start,
            ink,
            size,
            middle - size as f32 / 2.0,
            r.middle(),
        );
    } else {
        let album = matches!(app.view, View::Album(..));
        let own = line.song.tags.number as usize;
        let n = if album && own > 0 { own } else { i + 1 };
        text_centered(out, &n.to_string(), M.small, middle, small, p.text_dim);
    }
    let end = r.right() - M.side_pad as f32;
    let room = end - M.length as f32 - number.right();
    let ink = if plays { p.accent } else { p.text };
    let top = r.middle() - line_height(M.text) / 2.0;
    // Beside a small cover the name of the album's artist goes first.
    let same = room < M.album as f32 && app.album().is_some_and(|a| a.artist == line.from);
    let title = if same {
        room
    } else {
        // Names on YouTube are long and say who plays.
        let share = if app.view == View::YouTube {
            0.7
        } else {
            5.0 / 9.0
        };
        (room * share).round()
    };
    let x = number.right();
    let gap = M.side_pad as f32;
    text_fit(out, &line.song.tags.title, M.text, x, top, title - gap, ink);
    text_fit(
        out,
        &line.from,
        M.text,
        x + title,
        top,
        room - title - gap,
        p.text_dim,
    );
    let w = niwoe_ui::measure_text(&line.length, M.text).0 as f32;
    text(out, &line.length, M.text, end - w, top, p.text_dim);
}

fn album(out: &mut PixmapMut, app: &App, f: &mut Frame) {
    let p = f.style.palette;
    let Some(a) = app.album() else { return };
    let b = app.layout.body;
    let side = app.album_side();
    let first = a.songs.first().map(|&s| &app.library.songs[s]);
    let square = Rect::new(b.x, b.y, side, side);
    picture(out, p, f.covers, first, square, M.album_radius as f32);
    let mut y = square.bottom() + M.gap as f32;
    text_fit(out, &a.name, M.heading, b.x, y, side, p.text);
    y += line_height(M.heading) + 2.0;
    text_fit(out, &a.artist, M.artist, b.x, y, side, p.text);
    y += line_height(M.artist) + 4.0;
    let mut about = String::new();
    if a.year > 0 {
        about = format!("{} · ", a.year);
    }
    about += &count_songs(a.songs.len());
    let format = first.map_or("", |s| tags::format(&s.path));
    if !format.is_empty() {
        about = format!("{about} · {format}");
    }
    text_fit(out, &about, M.small, b.x, y, side, p.text_dim);
    if let Some([play, mix]) = app.play_buttons() {
        play_buttons(out, app, p, play, mix);
    }
}

fn play_buttons(out: &mut PixmapMut, app: &App, p: Palette, play: Rect, mix: Rect) {
    main_ground(out, app, p, Target::PlayAll, play);
    let label = t!("Play##music");
    let icon = M.icon_small - 2;
    let gap = M.tile_gap as f32;
    let w = niwoe_ui::measure_text(label, M.text).0 as f32 + icon as f32 + gap;
    let x = play.x + (play.w - w) / 2.0;
    symbol(out, Symbol::Start, p.on_accent(), icon, x, play.middle());
    text_in(
        out,
        label,
        M.text,
        play,
        x - play.x + icon as f32 + gap,
        p.on_accent(),
    );
    round_button(out, app, p, Target::ShuffleAll, mix, Symbol::Shuffle);
}

fn labelled(out: &mut PixmapMut, app: &App, p: Palette, target: Target, r: Rect, label: &str) {
    niwoe_scene::kit::button_ground(out, p, r, r.h / 2.0, touched(app, target));
    let top = r.middle() - line_height(M.text) / 2.0;
    text_centered(out, label, M.text, r.x + r.w / 2.0, top, p.text);
}

fn folder(
    out: &mut PixmapMut,
    app: &App,
    p: Palette,
    (path, about): &(std::path::PathBuf, String),
    i: usize,
    r: Rect,
) {
    let away = app.away.contains(path);
    let (sign, ink) = if away {
        (Symbol::Warning, p.warning)
    } else {
        (Symbol::Folder, p.text)
    };
    symbol(out, sign, ink, M.icon, r.x, r.middle());
    let x = r.x + M.icon as f32 + M.side_pad as f32;
    let close = Rect::new(
        r.right() - M.button as f32,
        r.middle() - M.button as f32 / 2.0,
        M.button as f32,
        M.button as f32,
    );
    let room = close.x - x - M.row_pad as f32;
    two_lines(
        out,
        &shown_path(path),
        about,
        x,
        r.middle(),
        room,
        p.text,
        p.text_dim,
    );
    icon_button(
        out,
        app,
        p,
        Target::Remove(i),
        close,
        Symbol::Close,
        p.text_dim,
    );
}

/// A folder as people know it: "~/Musik", "nas › Musik".
fn shown_path(path: &std::path::Path) -> String {
    let text = path.to_string_lossy();
    if let Some((_, share)) = text.split_once("/gvfs/") {
        let (mount, rest) = share.split_once('/').unwrap_or((share, ""));
        let part = |key: &str| {
            let mut pairs = mount.split([':', ',']);
            pairs.find_map(|pair| pair.strip_prefix(key)).unwrap_or("")
        };
        let host = [part("server="), part("host=")].concat();
        let names = [host.as_str(), part("share=")]
            .into_iter()
            .chain(rest.split('/'));
        return names
            .filter(|n| !n.is_empty())
            .collect::<Vec<_>>()
            .join(" › ");
    }
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
    match home.and_then(|h| path.strip_prefix(h).ok().map(|r| r.to_path_buf())) {
        Some(rest) => format!("~/{}", rest.display()),
        None => text.into_owned(),
    }
}

fn scrollbar(out: &mut PixmapMut, app: &App, p: Palette) {
    let most = app.grid.most();
    if most <= 0.0 {
        return;
    }
    let b = app.layout.body;
    let w = FileDialog::DEFAULT.scrollbar_width as f32;
    let h = (b.h * b.h / (b.h + most)).max(M.row as f32);
    let y = b.y + (b.h - h) * app.scroll / most;
    let x = b.right() + (M.pad_x as f32 - w) / 2.0;
    round_fill(out, Rect::new(x, y, w, h), w / 2.0, FileDialog::selected(p));
}

pub fn menu(out: &mut PixmapMut, app: &App, menu: &Menu, f: &Frame) {
    let p = f.style.palette;
    let r = menu.rect;
    let radius = M.tile_radius as f32;
    shadow(out, r, radius, Elevation::ISLAND, f.style.light);
    round_fill(out, r, radius, p.surface_alt);
    if let Some(edge) = rounded(r.x + 0.5, r.y + 0.5, r.w - 1.0, r.h - 1.0, radius) {
        stroke(out, &edge, FileDialog::selected(p), 1.0);
    }
    for (i, (_, label)) in menu.entries.iter().enumerate() {
        let row = menu.row(i);
        let (hover, pressed) = touched(app, Target::Menu(i));
        if let Some(color) = state_fill(p, false, hover, pressed) {
            round_fill(out, row, M.row_radius as f32, color);
        }
        let x = row.x + M.row_pad as f32;
        let top = row.middle() - line_height(M.text) / 2.0;
        text_fit(
            out,
            label,
            M.text,
            x,
            top,
            row.right() - M.row_pad as f32 - x,
            p.text,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_share_reads_like_a_place() {
        let path = "/run/user/1000/gvfs/smb-share:server=nas,share=ablage/Musik/Neu";
        assert_eq!(shown_path(path.as_ref()), "nas › ablage › Musik › Neu");
        assert_eq!(shown_path("/srv/musik".as_ref()), "/srv/musik");
    }
}
