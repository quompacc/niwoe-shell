//! The menu behind the button with the three lines: everything about how
//! files are shown, and a new window.

use niwoe_i18n::t;
use niwoe_scene::kit::Rect;
use niwoe_tokens::Files;

use super::columns::Column;
use super::layout::Layout;
use crate::settings::{Order, Settings};

const M: Files = Files::DEFAULT;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    /// Rows (`true`) or tiles.
    List(bool),
    Tiles(usize),
    Order(Order),
    Hidden,
    Details,
    OneClick,
    NewFolder,
    Undo,
    NewWindow,
    /// Two folders side by side, or one again.
    Split,
    Connect,
    /// Opens the choice of columns.
    Columns,
    Column(Column),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Part {
    Label(&'static str, Rect),
    /// The groove segments lie in.
    Groove(Rect),
    Segment(Choice, &'static str, Rect),
    Switch(Choice, &'static str, Rect),
    Line(Rect),
    Entry(Choice, &'static str, &'static str, Rect),
}

pub struct Menu {
    pub rect: Rect,
    pub parts: Vec<Part>,
    /// The choice of columns, opened there.
    pub columns: Option<(f32, f32)>,
}

impl Menu {
    /// `folder`: a new one can be made here; `undo`: something can be taken
    /// back; `two`: two folders are open.
    pub fn new(layout: &Layout, settings: &Settings, folder: bool, undo: bool, two: bool) -> Menu {
        let f = |v: i32| v as f32;
        let button = layout.buttons[3];
        let w = f(M.menu);
        let x = (button.right() - w).max(f(M.side_pad));
        let top = button.bottom() + f(M.menu_pad);
        let pad = f(M.menu_pad);
        let (left, inner) = (x + pad, w - 2.0 * pad);
        let mut y = top + pad;
        let mut parts = Vec::new();
        let label = |parts: &mut Vec<Part>, y: &mut f32, text| {
            let r = Rect::new(left, *y, inner, f(M.menu_label));
            parts.push(Part::Label(text, r));
            *y = r.bottom();
        };
        let segments = |parts: &mut Vec<Part>, y: &mut f32, of: &[(Choice, &'static str)]| {
            let edge = f(M.place_pad);
            let groove = Rect::new(left + edge, *y, inner - 2.0 * edge, f(M.segment));
            parts.push(Part::Groove(groove));
            let gap = f(M.segment_pad);
            let one = (groove.w - 2.0 * gap) / of.len() as f32;
            for (i, &(choice, text)) in of.iter().enumerate() {
                let r = Rect::new(
                    groove.x + gap + i as f32 * one,
                    groove.y + gap,
                    one,
                    groove.h - 2.0 * gap,
                );
                parts.push(Part::Segment(choice, text, r));
            }
            *y = groove.bottom() + f(M.tile_gap);
        };
        label(&mut parts, &mut y, t!("View##files"));
        let ways = [
            (Choice::List(false), t!("Tiles")),
            (Choice::List(true), t!("List")),
        ];
        segments(&mut parts, &mut y, &ways);
        if !settings.list {
            let sizes = [
                (Choice::Tiles(0), t!("Small")),
                (Choice::Tiles(1), t!("Medium")),
                (Choice::Tiles(2), t!("Large")),
            ];
            segments(&mut parts, &mut y, &sizes);
        }
        label(&mut parts, &mut y, t!("Sort by"));
        let orders = [
            (Choice::Order(Order::Name), t!("Name")),
            (Choice::Order(Order::Changed), t!("Date")),
            (Choice::Order(Order::Kind), t!("Type")),
            (Choice::Order(Order::Size), t!("Size")),
        ];
        segments(&mut parts, &mut y, &orders);
        let row = |y: &mut f32| {
            let r = Rect::new(left, *y, inner, f(M.menu_row));
            *y = r.bottom();
            r
        };
        for (choice, text) in [
            (Choice::Hidden, t!("Hidden files")),
            (Choice::Details, t!("Preview beside the files")),
            (Choice::OneClick, t!("Open with one click")),
        ] {
            parts.push(Part::Switch(choice, text, row(&mut y)));
        }
        if settings.list {
            let r = row(&mut y);
            parts.push(Part::Entry(Choice::Columns, t!("Columns …"), "", r));
        }
        let gap = f(M.menu_pad);
        let edge = f(M.tile_gap);
        parts.push(Part::Line(Rect::new(
            left + edge,
            y + gap,
            inner - 2.0 * edge,
            1.0,
        )));
        y += 2.0 * gap + 1.0;
        for (on, choice, text, key) in [
            (
                folder,
                Choice::NewFolder,
                t!("New folder"),
                t!("Shift Ctrl N"),
            ),
            (true, Choice::NewWindow, t!("New window"), t!("Ctrl N")),
            (!two, Choice::Split, t!("Two folders side by side"), "F3"),
            (two, Choice::Split, t!("Only this folder"), "F3"),
            (true, Choice::Connect, t!("Connect to server …"), ""),
            (undo, Choice::Undo, t!("Undo##files"), t!("Ctrl Z")),
        ] {
            if on {
                parts.push(Part::Entry(choice, text, key, row(&mut y)));
            }
        }
        Menu {
            rect: Rect::new(x, top, w, y + pad - top),
            parts,
            columns: None,
        }
    }

    /// The columns of the list to turn on and off; its right upper corner
    /// lies at `at`, kept within a window of `size`.
    pub fn of_columns(at: (f32, f32), size: (f32, f32)) -> Menu {
        let f = |v: i32| v as f32;
        let (pad, w) = (f(M.menu_pad), f(M.menu));
        let (label, row) = (f(M.menu_label), f(M.menu_row));
        let h = 2.0 * pad + label + Column::ALL.len() as f32 * row;
        let x = (at.0.min(size.0 - pad) - w).max(pad).round();
        let y = at.1.min(size.1 - pad - h).max(pad).round();
        let (left, inner) = (x + pad, w - 2.0 * pad);
        let head = Rect::new(left, y + pad, inner, label);
        let mut parts = vec![Part::Label(t!("Columns"), head)];
        for (i, column) in Column::ALL.into_iter().enumerate() {
            let r = Rect::new(left, head.bottom() + i as f32 * row, inner, row);
            parts.push(Part::Switch(Choice::Column(column), column.label(), r));
        }
        Menu {
            rect: Rect::new(x, y, w, h),
            parts,
            columns: Some(at),
        }
    }

    pub fn at(&self, x: f64, y: f64) -> Option<Choice> {
        self.parts.iter().find_map(|part| match *part {
            Part::Segment(choice, _, r)
            | Part::Switch(choice, _, r)
            | Part::Entry(choice, _, _, r) => r.contains(x, y).then_some(choice),
            _ => None,
        })
    }
}

/// Whether `choice` is what is set.
pub fn chosen(settings: &Settings, choice: Choice) -> bool {
    match choice {
        Choice::List(list) => settings.list == list,
        Choice::Tiles(size) => settings.tiles == size,
        Choice::Order(order) => settings.order == order,
        Choice::Hidden => settings.hidden,
        Choice::Details => settings.details,
        Choice::OneClick => settings.one_click,
        Choice::Column(column) => settings.columns.contains(&column),
        Choice::Columns => false,
        Choice::NewFolder | Choice::Undo | Choice::NewWindow | Choice::Split | Choice::Connect => {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::layout::Part as Half;
    use super::*;

    #[test]
    fn the_menu_lies_in_the_smallest_window_and_every_entry_can_be_hit() {
        let frame = Default::default();
        let (w, h) = (M.min_width, M.min_height);
        let layout = Layout::new(w, h, false, false, false, Half::Whole, frame);
        let menu = Menu::new(&layout, &Settings::default(), true, true, false);
        assert!(menu.rect.x >= 0.0 && menu.rect.right() <= layout.width);
        assert!(menu.rect.bottom() <= layout.height, "{:?}", menu.rect);
        let mut found = 0;
        for part in &menu.parts {
            if let Part::Segment(c, _, r) | Part::Switch(c, _, r) | Part::Entry(c, _, _, r) = *part
            {
                let (x, y) = (f64::from(r.x + r.w / 2.0), f64::from(r.middle()));
                assert_eq!(menu.at(x, y), Some(c));
                found += 1;
            }
        }
        assert_eq!(found, 17);
        let list = Settings {
            list: true,
            ..Settings::default()
        };
        let menu = Menu::new(&layout, &list, true, true, false);
        assert!(menu.rect.bottom() <= layout.height, "{:?}", menu.rect);
        let size = (layout.width, layout.height);
        for at in [(0.0, 0.0), size, (300.0, 40.0)] {
            let r = Menu::of_columns(at, size).rect;
            assert!(r.x >= 0.0 && r.y >= 0.0 && r.right() <= size.0 && r.bottom() <= size.1);
        }
    }
}
