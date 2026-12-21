//! Where the parts of the dialog are (draft "NIWOE Dateidialog", boards
//! 01 and 02): the sidebar on the left; on the right the title with the
//! close button, the toolbar (back, forward, path bar, list/grid), the
//! card with the files and the facts beside it, the key hints and the
//! footer (filter, hidden files, Abbrechen, Öffnen). Pure geometry.

use niwoe_tokens::FileDialog;

use crate::files::browser::Sort;

const D: FileDialog = FileDialog::DEFAULT;

/// A part of the window the pointer can be on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Target {
    #[default]
    None,
    /// The title row outside its buttons: drags the window.
    TitleBar,
    Close,
    Back,
    Forward,
    Crumb(usize),
    /// The path bar while Ctrl+L types a place.
    Location,
    List,
    Grid,
    Place(usize),
    Head(Sort),
    Item(usize),
    Filter,
    Menu(usize),
    Hidden,
    Cancel,
    Accept,
    /// Saving: the name field, the type pill, "Neuer Ordner".
    Name,
    Kind,
    NewFolder,
    /// The way out of a state (board 09) and the fix of a typed name.
    Fix(usize),
    Suggest,
    /// The buttons of the question before overwriting.
    Confirm(usize),
    /// Opening: the search field, its scope (`true`: the home folder),
    /// "Zuletzt verwendet" in the sidebar.
    Search,
    Scope(bool),
    Recent,
    /// The one action of the context menu (a bookmark).
    Context,
    /// "Öffnen mit": a program, the install pill of a store offer, "Alle
    /// Programme zeigen", a way to the store, "Immer … verwenden".
    App(usize),
    Offer(usize),
    ShowAll,
    StoreLink,
    Always,
}

/// A rectangle in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect {
            x,
            y,
            w: w.max(0.0),
            h: h.max(0.0),
        }
    }

    pub fn contains(&self, x: f64, y: f64) -> bool {
        let (x, y) = (x as f32, y as f32);
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    pub fn middle(&self) -> f32 {
        self.y + self.h / 2.0
    }
}

/// The fixed parts of a `width`×`height` window. Buttons whose width
/// follows their text are placed by [`Layout::footer`].
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Layout {
    pub width: f32,
    pub height: f32,
    pub sidebar: Rect,
    /// The rows of the sidebar start here.
    pub sidebar_inner: Rect,
    pub title: Rect,
    pub close: Rect,
    pub back: Rect,
    pub forward: Rect,
    pub path: Rect,
    /// Saving: the row with the name and the type (empty otherwise).
    pub name_row: Rect,
    /// "Neuer Ordner" in the toolbar (empty when the dialog cannot make
    /// folders).
    pub new_folder: Rect,
    /// Opening: the search field in the same place (board 03).
    pub search: Rect,
    pub list: Rect,
    pub grid: Rect,
    pub card: Rect,
    /// The facts beside the card (empty when the window is narrow).
    pub facts: Rect,
    pub hints: Rect,
    pub footer: Rect,
}

impl Layout {
    pub fn new(width: i32, height: i32) -> Layout {
        Layout::with(width, height, false, 0.0, false)
    }

    /// With the name row of saving and a part `new_folder_w` wide right of
    /// the path bar (0 = none): "Neuer Ordner", or with `search` the
    /// search field.
    pub fn with(
        width: i32,
        height: i32,
        name_row: bool,
        new_folder_w: f32,
        search: bool,
    ) -> Layout {
        let (w, h) = (width as f32, height as f32);
        let side = D.sidebar_width as f32;
        let pad = D.view_pad as f32;
        let sidebar = Rect::new(0.0, 0.0, side, h);
        let sidebar_inner = Rect::new(
            D.sidebar_pad_x as f32,
            D.sidebar_pad_y as f32,
            side - 2.0 * D.sidebar_pad_x as f32,
            h - 2.0 * D.sidebar_pad_y as f32,
        );
        let bar = D.title_bar_height as f32;
        let title = Rect::new(side, 0.0, w - side, bar);
        let close = D.close_size as f32;
        let close = Rect::new(
            w - D.close_margin as f32 - close,
            (bar - close) / 2.0,
            close,
            close,
        );
        let tool = D.toolbar_height as f32;
        let round = D.round_size as f32;
        let x0 = side + pad;
        let x1 = w - pad;
        let name_h = if name_row {
            D.name_height as f32 + D.content_gap as f32 / 2.0
        } else {
            0.0
        };
        let name_row = Rect::new(x0, bar, x1 - x0, name_h - D.content_gap as f32 / 2.0);
        let tool_y = bar + name_h;
        let ry = tool_y + (tool - round) / 2.0;
        let back = Rect::new(x0, ry, round, round);
        let forward = Rect::new(back.right() + D.switch_pad as f32, ry, round, round);
        let item = D.switch_item as f32;
        let sp = D.switch_pad as f32;
        let switch_w = 2.0 * item + 3.0 * sp;
        let grid = Rect::new(x1 - sp - item, tool_y + (tool - item) / 2.0, item, item);
        let list = Rect::new(grid.x - sp - item, grid.y, item, item);
        let gap = D.button_gap as f32;
        let folder_room = if new_folder_w > 0.0 {
            new_folder_w + gap
        } else {
            0.0
        };
        let path = Rect::new(
            forward.right() + gap,
            tool_y,
            x1 - switch_w - gap - forward.right() - gap - folder_room,
            tool,
        );
        let extra = if new_folder_w > 0.0 {
            Rect::new(path.right() + gap, ry, new_folder_w, round)
        } else {
            Rect::default()
        };
        let (new_folder, search) = if search {
            (Rect::default(), extra)
        } else {
            (extra, Rect::default())
        };
        let footer_h = D.footer_height as f32;
        let footer = Rect::new(side, h - footer_h, w - side, footer_h);
        let hints_h = D.hints_height as f32;
        let hints = Rect::new(x0, footer.y - hints_h, x1 - x0, hints_h);
        let top = tool_y + tool + D.content_gap as f32;
        let card_h = hints.y - top;
        let facts_w = D.facts_width as f32;
        let roomy = x1 - x0 > facts_w * 3.0;
        let (card, facts) = if roomy {
            let card_w = x1 - x0 - facts_w - D.content_gap as f32;
            (
                Rect::new(x0, top, card_w, card_h),
                Rect::new(x1 - facts_w, top, facts_w, card_h),
            )
        } else {
            (Rect::new(x0, top, x1 - x0, card_h), Rect::default())
        };
        Layout {
            width: w,
            height: h,
            sidebar,
            sidebar_inner,
            title,
            close,
            back,
            forward,
            path,
            name_row,
            new_folder,
            search,
            list,
            grid,
            card,
            facts,
            hints,
            footer,
        }
    }

    /// The footer's parts: the filter pill (`filter_w` wide, 0 = none),
    /// the switch for hidden files, Abbrechen and the main button.
    pub fn footer(&self, filter_w: f32, cancel_w: f32, accept_w: f32) -> Footer {
        let f = self.footer;
        let pad = D.view_pad as f32;
        let gap = D.button_gap as f32;
        let pill_h = D.pill_height as f32;
        let filter = if filter_w > 0.0 {
            Rect::new(f.x + pad, f.middle() - pill_h / 2.0, filter_w, pill_h)
        } else {
            Rect::new(f.x + pad, f.middle(), 0.0, 0.0)
        };
        let toggle_x = if filter_w > 0.0 {
            filter.right() + gap
        } else {
            filter.x
        };
        let toggle = Rect::new(
            toggle_x,
            f.middle() - pill_h / 2.0,
            cancel_w.max(0.0),
            pill_h,
        );
        let button_h = D.button_height as f32;
        let accept = Rect::new(
            f.right() - pad - accept_w,
            f.middle() - button_h / 2.0,
            accept_w,
            button_h,
        );
        let cancel = Rect::new(accept.x - gap - cancel_w, accept.y, cancel_w, button_h);
        Footer {
            filter,
            toggle,
            cancel,
            accept,
        }
    }
}

/// The footer's parts; `toggle` is the switch with its label.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Footer {
    pub filter: Rect,
    pub toggle: Rect,
    pub cancel: Rect,
    pub accept: Rect,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_parts_follow_the_draft() {
        let l = Layout::new(1200, 820);
        assert_eq!(l.sidebar.w, D.sidebar_width as f32);
        assert_eq!(l.title.h, D.title_bar_height as f32);
        assert!(l.close.right() <= 1200.0);
        assert!(l.back.x > l.sidebar.right());
        assert!(l.path.x > l.forward.right() && l.path.right() < l.list.x);
        assert!(l.list.right() < l.grid.x);
        assert!(l.card.y > l.path.bottom());
        assert_eq!(l.facts.w, D.facts_width as f32);
        assert!(l.card.right() < l.facts.x);
        assert!(l.hints.bottom() <= l.footer.y);
        assert_eq!(l.footer.bottom(), 820.0);
        let f = l.footer(160.0, 120.0, 100.0);
        assert!(f.filter.right() < f.toggle.x);
        assert!(f.cancel.right() < f.accept.x);
        assert!(f.accept.right() < 1200.0);
    }

    #[test]
    fn saving_adds_a_name_row_and_a_folder_button() {
        let open = Layout::new(1200, 820);
        let save = Layout::with(1200, 820, true, 150.0, false);
        assert!(save.name_row.h > 0.0 && save.name_row.y >= save.title.bottom());
        assert!(save.path.y >= save.name_row.bottom());
        assert!(save.card.y > open.card.y);
        assert!(save.new_folder.x > save.path.right() && save.new_folder.right() < save.list.x);
        assert_eq!(open.new_folder, Rect::default());
    }

    #[test]
    fn a_narrow_window_drops_the_facts() {
        let l = Layout::new(D.min_width, D.min_height);
        assert_eq!(l.facts, Rect::default());
        assert!(l.card.w > 0.0 && l.card.h > 0.0);
    }
}
