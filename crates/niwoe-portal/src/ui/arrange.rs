//! Laying the dialog out after a change: the window's parts for its
//! purpose, the state or files in the card, the footer and the name row
//! with their measured buttons, the filter menu, the question.

use niwoe_i18n::tr;
use niwoe_tokens::FileDialog;

use super::content::{Columns, Content};
use super::crumbs::crumbs;
use super::dialog::{Dialog, Purpose, CANCEL, HIDDEN};
use super::hold::Hold;
use super::layout::{Layout, Rect};
use super::save::NEW_FOLDER;
use super::sidebar;
use crate::files::browser::View;

const D: FileDialog = FileDialog::DEFAULT;

fn measure(s: &str, size: f32) -> f32 {
    niwoe_ui::measure_text(s, size).0 as f32
}

/// A pill with a symbol, a name and a chevron, as drawn.
pub fn pill_width(name: &str) -> f32 {
    let rest = 2.0 * D.button_pad as f32 + (D.crumb_icon * 2 + 2) as f32 + 2.0 * D.card_pad as f32;
    (measure(name, D.body_size) + rest + 1.0).min(D.menu_width as f32)
}

/// "Neuer Ordner" with its symbol.
pub fn new_folder_width() -> f32 {
    measure(tr(NEW_FOLDER), D.body_size)
        + 2.0 * D.button_pad as f32
        + D.crumb_icon as f32
        + D.card_pad as f32
}

impl Dialog {
    /// Lay out everything that depends on the listing, size and texts.
    pub fn relayout(&mut self) {
        let _scale = niwoe_ui::scale::enter(self.scale);
        if let Some(c) = self.chooser.as_deref_mut() {
            c.write_lines(self.app.as_ref().map(|a| a.name.as_str()));
            c.place(self.layout.width, self.layout.height);
            return;
        }
        let save = self.purpose == Purpose::Save;
        let open = self.purpose == Purpose::Open;
        self.update_space();
        let folder_w = if self.purpose.makes_folders() && self.writable_here() {
            new_folder_width()
        } else if open {
            D.search_width as f32
        } else {
            0.0
        };
        let (w, h) = (self.layout.width as i32, self.layout.height as i32);
        self.layout = Layout::with(w, h, save, folder_w, open);
        self.hold = if self.new_folder.is_some() {
            None
        } else {
            Hold::of(&self.browser, &self.home)
        };
        self.trouble = self.find_trouble();
        self.refresh_texts();
        let note = !self.texts.note.is_empty() || self.trouble.is_some();
        let pill = |name: &str| {
            measure(name, D.small_size)
                + (2 * D.crumb_pad + 2 * D.row_gap) as f32
                + D.pill_icon as f32
                + D.card_pad as f32
        };
        self.content = Content::build(self.mode, self.layout.card, &self.browser, note, pill);
        if self.new_folder.is_some() {
            self.content.add_lead();
        }
        self.columns = Columns::new(self.content.viewport.w, self.browser.multiple, self.widths);
        self.scroll = self.scroll.clamp(0.0, self.content.max_scroll());
        let card = self.layout.card;
        if let Some(hold) = self.hold.as_mut() {
            hold.place(card);
        }
        if let Some(confirm) = self.confirm.as_mut() {
            confirm.place(card);
        }
        let filter_w = if self.browser.filters.is_empty() || save || self.browser.folders_only {
            0.0
        } else {
            pill_width(&self.texts.filter)
        };
        let toggle_w =
            D.toggle_width as f32 + D.card_pad as f32 * 1.5 + measure(tr(HIDDEN), D.body_size);
        let cancel_w = measure(tr(CANCEL), D.body_size) + 2.0 * D.button_pad as f32;
        let accept_w = measure(&self.texts.accept, D.body_size) + 2.0 * D.main_button_pad as f32;
        self.footer = self.layout.footer(filter_w, cancel_w, accept_w);
        self.footer.toggle.w = toggle_w;
        self.place_name_row();
        self.place_fix();
        let recent = self.searches();
        let app = self.app.is_some();
        let inner = self.layout.sidebar_inner;
        self.side = sidebar::rows(inner, app, recent, &self.places);
        self.side_most = sidebar::most(&self.side, inner);
        self.side_scroll = self.side_scroll.clamp(0.0, self.side_most);
        sidebar::shift(&mut self.side, self.side_scroll);
        self.crumbs = crumbs(&self.browser.dir, &self.home, self.layout.path);
        if self.browser.view == View::Recent {
            self.crumbs.truncate(1);
            if let Some(c) = self.crumbs.first_mut() {
                c.label = tr(sidebar::RECENT).into();
                c.rect.w = niwoe_ui::measure_text(tr(sidebar::RECENT), D.body_size).0 as f32
                    + 2.0 * D.crumb_pad as f32;
                c.path = self.home.clone();
            }
        }
        self.place_scope();
        if self.menu.is_some() {
            self.menu = Some(self.menu_rows());
        }
    }

    fn place_name_row(&mut self) {
        let row = self.layout.name_row;
        if row.h <= 0.0 {
            self.name_rect = Rect::default();
            self.kind_rect = Rect::default();
            return;
        }
        let gap = D.button_gap as f32;
        let pill_h = D.pill_height as f32;
        self.kind_rect = if self.browser.filters.is_empty() {
            Rect::new(row.right(), row.middle(), 0.0, 0.0)
        } else {
            let kw = pill_width(&self.texts.filter);
            Rect::new(row.right() - kw, row.middle() - pill_h / 2.0, kw, pill_h)
        };
        let x = row.x + D.name_label as f32;
        let right = if self.kind_rect.w > 0.0 {
            self.kind_rect.x - gap
        } else {
            row.right()
        };
        self.name_rect = Rect::new(x, row.y, right - x, row.h);
    }

    /// The fix of the trouble at the right end of the note.
    fn place_fix(&mut self) {
        let note = self.content.note;
        self.fix_rect = match self.trouble.as_ref().and_then(|t| t.fix.as_ref()) {
            Some((label, _)) if note.h > 0.0 => {
                let w = measure(label, D.small_size) + 2.0 * D.crumb_pad as f32;
                let h = note.h - 2.0 * D.row_gap as f32;
                Rect::new(note.right() - w, note.middle() - h / 2.0, w, h)
            }
            _ => Rect::default(),
        };
    }

    /// The rows of the filter menu: above the filter pill, or below the
    /// type pill when saving.
    pub(super) fn menu_rows(&self) -> Vec<Rect> {
        let h = D.menu_row as f32;
        let n = self.browser.filters.len();
        let pad = D.card_pad as f32;
        let w = D.menu_width as f32 - 2.0 * pad;
        let (x, top) = if self.purpose == Purpose::Save {
            let k = self.kind_rect;
            (
                k.right() - D.menu_width as f32 + pad,
                k.bottom() + pad + pad,
            )
        } else {
            let f = self.footer.filter;
            (f.x + pad, f.y - pad - n as f32 * h - pad)
        };
        (0..n)
            .map(|i| Rect::new(x, top + i as f32 * h, w, h))
            .collect()
    }
}
