//! The start menu of the compact layout. Drawing and hit-testing share one
//! layout. The search field sits where the Hub draws it, so typing moves
//! nothing.

use niwoe_i18n::t;
use niwoe_tokens::{Controls, Hub, StartMenu as Size, Typography};
use niwoe_ui::{
    effect::{measure_text, truncate_to_fit, Symbol},
    paint::Rect,
};
use tiny_skia::PixmapMut;

use crate::glass_kit::{draw_symbol, fill, outline, section_label, text_at, Ink};
use crate::hub_view::draw_app_icon;
use crate::launcher::DesktopApp;
use crate::panel::PinnedApp;
use crate::start_menu::{Line, Order, Session, StartMenu, Stop};

const S: Size = Size::DEFAULT;
const H: Hub = Hub::DEFAULT;
const BODY: f32 = Typography::DEFAULT.body_size as f32;
const SMALL: f32 = BODY - 1.0;
const GAP: i32 = niwoe_tokens::Spacing::DEFAULT.md;

/// What the menu shows; borrowed for one draw.
pub(crate) struct Input<'a> {
    pub(crate) menu: &'a StartMenu,
    pub(crate) apps: &'a [DesktopApp],
    pub(crate) pinned: &'a [PinnedApp],
    pub(crate) icons: &'a crate::icons::IconCache,
    pub(crate) selected: Option<usize>,
    pub(crate) hovered: Option<usize>,
    pub(crate) user: &'a str,
    /// The session button that waits for the second click.
    pub(crate) armed: Option<&'a str>,
    /// Why a restart is due (it finishes an update).
    pub(crate) restart: Option<&'a str>,
}

pub(crate) struct Layout {
    pub(crate) order: Order,
    pub(crate) list: Rect,
    right: Rect,
    tiles_y: i32,
    recent_y: i32,
    store: Rect,
    footer: Rect,
}

pub(crate) fn layout(width: u32, height: u32, menu: &StartMenu, pinned: usize) -> Layout {
    let (width, height) = (width as i32, height as i32);
    let top = S.body_top();
    let footer = Rect {
        x: 0,
        y: height - S.footer_height,
        width,
        height: S.footer_height,
    };
    let list = Rect {
        x: 0,
        y: top,
        width: S.list_width,
        height: footer.y - top,
    };
    let x = list.width + S.gap;
    let right = Rect {
        x,
        y: top,
        // Ends where the search field ends.
        width: width - x - H.padding,
        height: list.height,
    };
    let store = Rect {
        y: footer.y - S.gap - S.store_height,
        height: S.store_height,
        ..right
    };
    let heading = H.label_height + H.label_gap;
    let tiles = pinned.min((S.tile_columns * S.max_tile_rows) as usize);
    // One row stays also without any: the note how to pin.
    let rows = (tiles as i32 + S.tile_columns - 1) / S.tile_columns;
    let tiles_y = top + heading;
    let recent_y = tiles_y + rows.max(1) * (S.tile_height + S.tile_gap) + S.gap + heading;
    let fitting = ((store.y - S.gap - recent_y) / S.row_height).max(0) as usize;
    Layout {
        order: Order {
            apps: menu.apps.len(),
            tiles,
            recent: menu.recent.len().min(fitting),
        },
        list,
        right,
        tiles_y,
        recent_y,
        store,
        footer,
    }
}

impl Layout {
    fn tile(&self, index: usize) -> Rect {
        let columns = S.tile_columns;
        let width = (self.right.width - (columns - 1) * S.tile_gap) / columns;
        let (column, row) = (index as i32 % columns, index as i32 / columns);
        Rect {
            x: self.right.x + column * (width + S.tile_gap),
            y: self.tiles_y + row * (S.tile_height + S.tile_gap),
            width,
            height: S.tile_height,
        }
    }

    fn recent(&self, index: usize) -> Rect {
        Rect {
            y: self.recent_y + index as i32 * S.row_height,
            height: S.row_height,
            ..self.right
        }
    }

    fn session(&self, index: usize) -> Rect {
        let from_right = Session::ALL.len() - index;
        let size = S.button_size;
        // The last drawing, not its square, ends with the search field.
        let edge = H.padding - (size - niwoe_tokens::Controls::SYMBOL_SIZE as i32) / 2;
        Rect {
            x: self.footer.x + self.footer.width - edge - from_right as i32 * size,
            y: self.footer.y + (self.footer.height - size) / 2,
            width: size,
            height: size,
        }
    }

    /// The lines of the program list in view, with their places.
    fn lines<'a>(&self, menu: &'a StartMenu) -> impl Iterator<Item = (Line, Rect)> + 'a {
        let list = self.list;
        let mut y = list.y;
        menu.lines[menu.scroll.min(menu.lines.len())..]
            .iter()
            .map_while(move |line| {
                let rect = Rect {
                    y,
                    height: line.height(),
                    ..list
                };
                y += rect.height;
                (y <= list.y + list.height).then_some((*line, rect))
            })
    }

    /// Where a stop is; `None` for a program out of view.
    pub(crate) fn rect(&self, menu: &StartMenu, index: usize) -> Option<Rect> {
        Some(match self.order.stop(index)? {
            Stop::App(app) => {
                let found = |(line, rect)| (line == Line::App(app)).then_some(rect);
                self.lines(menu).find_map(found)?
            }
            Stop::Tile(at) => self.tile(at),
            Stop::Recent(at) => self.recent(at),
            Stop::Store => self.store,
            Stop::Session(_) => self.session(index - self.order.session(0)),
        })
    }

    /// The first program in view.
    pub(crate) fn first_shown(&self, menu: &StartMenu) -> usize {
        self.lines(menu)
            .find_map(|(line, _)| match line {
                Line::App(at) => Some(at),
                Line::Letter(_) => None,
            })
            .unwrap_or(0)
    }

    /// The stop at a point.
    pub(crate) fn hit(&self, menu: &StartMenu, x: i32, y: i32) -> Option<usize> {
        let inside = |r: Rect| x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height;
        let order = self.order;
        if inside(self.list) {
            return self.lines(menu).find_map(|(line, rect)| match line {
                Line::App(at) if inside(rect) => Some(at),
                _ => None,
            });
        }
        if inside(self.store) {
            return Some(order.store());
        }
        (0..order.tiles)
            .find(|&i| inside(self.tile(i)))
            .map(|i| order.tile(i))
            .or_else(|| {
                (0..order.recent)
                    .find(|&i| inside(self.recent(i)))
                    .map(|i| order.recent(i))
            })
            .or_else(|| {
                (0..Session::ALL.len())
                    .find(|&i| inside(self.session(i)))
                    .map(|i| order.session(i))
            })
    }
}

/// The body below the search field, which the Hub drew.
pub(crate) fn draw(pm: &mut PixmapMut<'_>, size: (u32, u32), input: &Input<'_>, ink: &Ink) {
    let l = layout(size.0, size.1, input.menu, input.pinned.len());
    let order = l.order;
    let marked = |index: usize| input.selected == Some(index) || input.hovered == Some(index);
    draw_list(pm, &l, input, &marked, ink);

    let label = |y: i32| Rect {
        y: y - H.label_gap - H.label_height,
        height: H.label_height,
        ..l.right
    };
    section_label(pm, label(l.tiles_y), t!("Pinned"), ink);
    if order.tiles == 0 {
        let note = t!("Right click on a program pins it here.");
        let row = Rect {
            height: S.row_height,
            ..l.tile(0)
        };
        let note = truncate_to_fit(note, l.right.width, SMALL);
        text_at(pm, &note, l.right.x, row, SMALL, ink.dim);
    }
    for (index, app) in input.pinned.iter().take(order.tiles).enumerate() {
        let tile = l.tile(index);
        if marked(order.tile(index)) {
            fill(pm, tile, ink.selected, 0);
        }
        let text_h = H.label_height;
        let icon = Rect {
            y: tile.y + GAP / 2,
            height: tile.height - text_h - GAP,
            ..tile
        };
        let name = app.icon_name.as_deref();
        let size = H.tile_icon_size;
        draw_app_icon(pm, input.icons, name, icon, size, Symbol::App, ink.accent);
        let text = truncate_to_fit(&app.label, tile.width - GAP / 2, SMALL);
        let x = tile.x + (tile.width - measure_text(&text, SMALL).0) / 2;
        let line = Rect {
            y: tile.y + tile.height - text_h - GAP / 2,
            height: text_h,
            ..tile
        };
        text_at(pm, &text, x, line, SMALL, ink.text);
    }

    if order.recent > 0 {
        section_label(pm, label(l.recent_y), t!("Recently used"), ink);
    }
    for (index, file) in input.menu.recent.iter().take(order.recent).enumerate() {
        let row = l.recent(index);
        let at = marked(order.recent(index));
        symbol_row(pm, row, file_symbol(&file.name), &file.name, at, ink);
    }

    fill(pm, l.store, ink.control, 0);
    outline(
        pm,
        l.store,
        ink.rim,
        0,
        niwoe_tokens::Controls::BORDER as f32,
    );
    let store = t!("Store: find new apps");
    symbol_row(
        pm,
        l.store,
        Symbol::Store,
        store,
        marked(order.store()),
        ink,
    );

    draw_footer(pm, &l, input, &marked, ink);
}

fn draw_list(
    pm: &mut PixmapMut<'_>,
    l: &Layout,
    input: &Input<'_>,
    marked: &dyn Fn(usize) -> bool,
    ink: &Ink,
) {
    let menu = input.menu;
    for (line, rect) in l.lines(menu) {
        match line {
            Line::Letter(letter) => {
                let mut text = [0; 4];
                let text = letter.encode_utf8(&mut text);
                let row = Rect {
                    x: rect.x + H.padding,
                    ..rect
                };
                text_at(pm, text, row.x, row, SMALL, ink.accent);
            }
            Line::App(at) => {
                let Some(app) = menu.apps.get(at).and_then(|&i| input.apps.get(i)) else {
                    continue;
                };
                if marked(at) {
                    fill(pm, rect, ink.selected, 0);
                }
                let size = H.app_icon_size;
                let icon = Rect {
                    x: rect.x + H.padding,
                    width: size,
                    ..rect
                };
                let name = app.icon_name.as_deref();
                draw_app_icon(pm, input.icons, name, icon, size, Symbol::App, ink.accent);
                let x = icon.x + size + GAP;
                let text = truncate_to_fit(&app.name, rect.x + rect.width - GAP - x, BODY);
                text_at(pm, &text, x, rect, BODY, ink.text);
            }
        }
    }
    // A fine line ends the column; on it, where in the list this is.
    let line = Rect {
        x: l.list.x + l.list.width - 1,
        width: 1,
        ..l.list
    };
    fill(pm, line, ink.border, 0);
    let last = crate::start_menu::last_scroll(&menu.lines, l.list.height);
    if last > 0 {
        let total: i32 = menu.lines.iter().map(|line| line.height()).sum();
        let height = (l.list.height * l.list.height / total).max(S.row_height);
        let way = l.list.height - height;
        let thumb = Rect {
            x: line.x - S.scrollbar_width + 1,
            y: l.list.y + way * menu.scroll.min(last) as i32 / last as i32,
            width: S.scrollbar_width,
            height,
        };
        fill(pm, thumb, ink.selected, 0);
    }
}

/// A symbol and a line of text over the whole row.
fn symbol_row(
    pm: &mut PixmapMut<'_>,
    row: Rect,
    symbol: Symbol,
    text: &str,
    marked: bool,
    ink: &Ink,
) {
    if marked {
        fill(pm, row, ink.selected, 0);
    }
    let icon = Controls::SYMBOL_SIZE as i32;
    let y = row.y + (row.height - icon) / 2;
    draw_symbol(pm, symbol, row.x + GAP, y, icon, ink.accent);
    let x = row.x + 2 * GAP + icon;
    let text = truncate_to_fit(text, row.x + row.width - GAP - x, BODY);
    text_at(pm, &text, x, row, BODY, ink.text);
}

fn file_symbol(name: &str) -> Symbol {
    let end = name.rsplit_once('.').map(|(_, end)| end.to_lowercase());
    match end.as_deref() {
        Some("png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "avif" | "heic") => Symbol::Image,
        Some("mp4" | "mkv" | "webm" | "mov" | "avi") => Symbol::Video,
        Some("mp3" | "flac" | "ogg" | "opus" | "wav" | "m4a") => Symbol::Music,
        Some("zip" | "tar" | "gz" | "xz" | "zst" | "7z" | "rar") => Symbol::Archive,
        Some("txt" | "md" | "log" | "toml" | "json") => Symbol::TextLines,
        _ => Symbol::Document,
    }
}

/// Who is logged in, and the session's buttons. The name of the button
/// that is marked stands beside them; one that asks again says so.
fn draw_footer(
    pm: &mut PixmapMut<'_>,
    l: &Layout,
    input: &Input<'_>,
    marked: &dyn Fn(usize) -> bool,
    ink: &Ink,
) {
    let edge = Rect {
        height: 1,
        ..l.footer
    };
    fill(pm, l.footer, ink.fill, 0);
    fill(pm, edge, ink.border, 0);
    let icon = Controls::SYMBOL_SIZE as i32;
    let y = l.footer.y + (l.footer.height - icon) / 2;
    draw_symbol(pm, Symbol::User, H.padding, y, icon, ink.accent);
    let user_x = H.padding + icon + GAP;
    let first = l.session(0).x;
    let mut note: Option<(String, bool)> = None;
    for (index, session) in Session::ALL.into_iter().enumerate() {
        let button = l.session(index);
        let marked = marked(l.order.session(index));
        let armed = session
            .action()
            .is_some_and(|(_, id)| input.armed == Some(id));
        if marked || armed {
            fill(pm, button, ink.selected, 0);
        }
        let color = if armed {
            ink.error
        } else if session == Session::Restart && input.restart.is_some() {
            ink.accent
        } else {
            ink.text
        };
        let (x, y) = (
            button.x + (button.width - icon) / 2,
            button.y + (button.height - icon) / 2,
        );
        draw_symbol(pm, session.symbol(), x, y, icon, color);
        if armed {
            let again = t!("Select again to confirm");
            note = Some((format!("{}: {again}", session.label()), true));
        } else if marked && note.is_none() {
            note = Some((session.label().to_string(), false));
        }
    }
    let note = note.or_else(|| input.restart.map(|why| (why.to_string(), false)));
    let note_w = note.as_ref().map_or(0, |(note, armed)| {
        let color = if *armed { ink.error } else { ink.dim };
        let width = measure_text(note, SMALL).0;
        text_at(pm, note, first - GAP - width, l.footer, SMALL, color);
        width + GAP
    });
    let room = first - GAP - note_w - user_x;
    let user = truncate_to_fit(input.user, room, BODY);
    text_at(pm, &user, user_x, l.footer, BODY, ink.text);
}

/// The program a menu can be opened for at stop `index`: how to start it
/// and its place among the pinned ones.
pub(crate) fn program_at(
    menu: &StartMenu,
    stop: Stop,
    apps: &[DesktopApp],
    pinned: &[PinnedApp],
) -> Option<(PinnedApp, Option<usize>)> {
    match stop {
        Stop::Tile(at) => Some((pinned.get(at)?.clone(), Some(at))),
        Stop::App(at) => {
            let app = apps.get(*menu.apps.get(at)?)?;
            let pin = pinned
                .iter()
                .position(|pin| crate::tasks::same_program(pin, &app.program, &app.args));
            Some((crate::tasks::pin_of(app), pin))
        }
        _ => None,
    }
}

#[cfg(test)]
#[path = "start_view_tests.rs"]
mod tests;
