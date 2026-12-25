//! The bar over the text: the file's name and what one can do with it.

use niwoe_i18n::t;
use niwoe_scene::kit::Rect;

use crate::app::{App, Kind, M};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    Save,
    Bold,
    Slanted,
    Head,
    List,
    Search,
    /// The search field.
    Field,
    Before,
    Next,
    Wrap,
    View,
    Edit,
    Close,
}

#[derive(Debug, Default, PartialEq)]
pub struct Bar {
    pub area: Rect,
    /// Where the name stands.
    pub name: Rect,
    pub items: Vec<(Item, Rect)>,
    pub dividers: Vec<f32>,
    /// The ground of the switch between view and text.
    pub switch: Option<Rect>,
    /// The switch has no words.
    pub signs: bool,
}

impl Bar {
    pub fn at(&self, x: f64, y: f64) -> Option<Item> {
        let hit = |(item, r): &(Item, Rect)| r.contains(x, y).then_some(*item);
        self.items.iter().find_map(hit)
    }

    pub fn of(&self, item: Item) -> Option<Rect> {
        self.items.iter().find(|i| i.0 == item).map(|i| i.1)
    }
}

pub fn label(item: Item) -> &'static str {
    match item {
        Item::View => t!("View##the page, not its text"),
        Item::Edit => t!("Edit"),
        Item::Save => t!("Save"),
        Item::Bold => t!("B##letter on the button for bold"),
        Item::Slanted => t!("I##letter on the button for italic"),
        Item::Head => t!("H##letter on the button for headings"),
        _ => "",
    }
}

/// Places items from the right end to the left.
struct Placer {
    x: f32,
    y: f32,
    bar: Bar,
}

impl Placer {
    fn put(&mut self, item: Item, w: f32) {
        self.x -= w;
        let h = M.button as f32;
        let r = Rect::new(self.x, self.y - h / 2.0, w, h);
        self.bar.items.push((item, r));
        self.x -= M.button_gap as f32;
    }

    fn sign(&mut self, item: Item) {
        self.put(item, M.button as f32);
    }

    fn divider(&mut self) {
        self.x -= M.divider_room as f32 / 2.0 - M.button_gap as f32;
        self.bar.dividers.push(self.x.round());
        self.x -= M.divider_room as f32 / 2.0;
    }
}

/// The bar as it fits the window: what helps least goes first when it is
/// narrow.
pub fn layout(app: &App) -> Bar {
    let wants = niwoe_ui::measure_text(&app.name, M.label).0 as f32;
    let least = wants.min(M.name_room as f32);
    let mut bar = Bar::default();
    for level in 0..5 {
        bar = placed(app, level);
        if bar.name.w >= least {
            break;
        }
    }
    bar
}

fn placed(app: &App, level: u8) -> Bar {
    let margin = M.bar_margin as f32;
    let area = Rect::new(margin, margin, app.width - 2.0 * margin, M.bar as f32);
    let mut p = Placer {
        x: area.right() - M.bar_end as f32,
        y: area.middle(),
        bar: Bar {
            area,
            ..Bar::default()
        },
    };
    p.sign(Item::Close);
    let markdown = app.kind == Kind::Markdown;
    if app.ready() {
        p.divider();
        if markdown {
            switch(&mut p, level >= 1);
        } else if level < 4 {
            p.sign(Item::Wrap);
        }
        if markdown || level < 4 {
            p.divider();
        }
        if app.search.is_some() {
            p.sign(Item::Next);
            p.sign(Item::Before);
            let field = if level >= 3 { M.field / 2 } else { M.field };
            p.put(Item::Field, field as f32);
        } else {
            p.sign(Item::Search);
        }
        // Saving goes on with the keyboard when there is no room.
        let tools = markdown && !app.shown && level < 2;
        if tools {
            p.divider();
            p.sign(Item::List);
            p.sign(Item::Head);
            p.sign(Item::Slanted);
            p.sign(Item::Bold);
        }
        if app.dirty() && level < 4 {
            p.divider();
            let w = niwoe_ui::measure_text(label(Item::Save), M.label).0;
            p.put(Item::Save, (w + 2 * M.field_pad) as f32);
        }
    }
    let x = area.x + M.bar_start as f32;
    p.bar.name = Rect::new(x, area.y, p.x - M.field_pad as f32 - x, area.h);
    p.bar
}

fn switch(p: &mut Placer, signs: bool) {
    let pad = M.switch_pad as f32;
    let h = M.switch as f32;
    let end = p.x;
    p.x -= pad;
    for item in [Item::Edit, Item::View] {
        let text = match signs {
            true => 0,
            false => niwoe_ui::measure_text(label(item), M.label).0 + M.item_gap,
        };
        let w = (2 * M.switch_side + M.small_icon as i32 + text) as f32;
        p.x -= w;
        p.bar
            .items
            .push((item, Rect::new(p.x, p.y - h / 2.0, w, h)));
    }
    p.x -= pad;
    let area = Rect::new(p.x, p.y - h / 2.0 - pad, end - p.x, h + 2.0 * pad);
    p.bar.switch = Some(area);
    p.bar.signs = signs;
}
