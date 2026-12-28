//! The bar over the text: the file's name and what one can do with it.

use niwoe_i18n::t;
use niwoe_scene::kit::Rect;
use niwoe_scene::window::{self, Button};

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
    /// The page of a PDF one is on; how large a body is.
    Pages,
    /// Look at the body as at the beginning.
    Again,
    Smaller,
    Larger,
    Print,
    /// Open it in LibreOffice.
    Office,
    /// A sheet of a table, at the lower edge.
    Tab(usize),
    /// A button of the window itself.
    Frame(Button),
    /// Offered for selected text.
    Copy,
    Find,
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
    /// How much had to be left out.
    pub level: u8,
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
        Item::Copy => t!("Copy"),
        Item::Find => t!("Search##button: look for the selected text"),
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
    }

    fn sign(&mut self, item: Item) {
        self.put(item, M.button as f32);
    }

    fn divider(&mut self) {
        self.x -= M.divider_room as f32 / 2.0;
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
    let area = Rect::new(0.0, 0.0, app.width, M.bar as f32);
    let own = window::places(app.frame, app.width).map(|(b, r)| (Item::Frame(b), r));
    let mut p = Placer {
        x: app.frame.start(app.width as i32) as f32,
        y: area.middle(),
        bar: Bar {
            area,
            items: own.collect(),
            ..Bar::default()
        },
    };
    if app.ready() && app.sheets.is_some() {
        sheet_tools(&mut p, app, level);
    }
    let markdown = app.kind == Kind::Markdown;
    if app.ready() && app.model.is_some() {
        solid_tools(&mut p, app, level);
    }
    if app.ready() && app.kind == Kind::Office {
        office_tools(&mut p, app, level);
    }
    if app.ready() && app.writable() {
        p.divider();
        if markdown {
            switch(&mut p, level >= 1);
        } else if level < 4 {
            p.sign(Item::Wrap);
        }
        if markdown || level < 4 {
            p.divider();
        }
        search(&mut p, app, level);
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

fn search(p: &mut Placer, app: &App, level: u8) {
    if app.search.is_none() {
        return p.sign(Item::Search);
    }
    p.sign(Item::Next);
    p.sign(Item::Before);
    let field = if level >= 3 { M.field / 2 } else { M.field };
    p.put(Item::Field, field as f32);
}

/// "3 of 12", or "80 × 40 × 22 mm".
pub fn pages(app: &App) -> String {
    if let Some(measures) = app.measures() {
        return measures;
    }
    let (page, pages) = app.leaves().unwrap_or_default();
    t!("{page} of {pages}", page = page, pages = pages)
}

fn sheet_tools(p: &mut Placer, app: &App, level: u8) {
    p.divider();
    if level < 4 {
        p.sign(Item::Print);
    }
    search(p, app, level);
    if level < 2 {
        p.divider();
        p.sign(Item::Larger);
        p.sign(Item::Smaller);
    }
    if level < 3 {
        p.divider();
        let w = niwoe_ui::measure_text(&pages(app), M.label).0;
        p.put(Item::Pages, (w + M.field_pad) as f32);
    }
}

/// What the button says that leads on to changing the file.
pub fn office_label(app: &App, level: u8) -> &'static str {
    match (app.office, level) {
        (true, 0..=1) => t!("Open in LibreOffice"),
        (false, 0..=1) => t!("Get LibreOffice"),
        _ => "LibreOffice",
    }
}

fn office_tools(p: &mut Placer, app: &App, level: u8) {
    p.divider();
    if level < 4 {
        let w = niwoe_ui::measure_text(office_label(app, level), M.label).0;
        p.put(Item::Office, (w + 2 * M.field_pad) as f32);
        p.bar.level = level;
        p.divider();
    }
    search(p, app, level);
}

fn solid_tools(p: &mut Placer, app: &App, level: u8) {
    p.divider();
    p.sign(Item::Again);
    if level < 2 {
        p.sign(Item::Larger);
        p.sign(Item::Smaller);
    }
    if level < 3 {
        p.divider();
        let w = niwoe_ui::measure_text(&pages(app), M.label).0;
        p.put(Item::Pages, (w + M.field_pad) as f32);
    }
}

/// What is offered for the selected text of a PDF.
pub struct Offer {
    pub area: Rect,
    pub items: [(Item, Rect); 2],
}

pub fn offer(app: &App) -> Option<Offer> {
    let sheets = app.sheets.as_ref().filter(|s| s.offered)?;
    let (from, to) = sheets.selection();
    let pad = M.switch_pad as f32;
    let wide = |item| {
        let text = niwoe_ui::measure_text(label(item), M.label).0;
        (2 * M.switch_side + M.small_icon as i32 + M.item_gap + text) as f32
    };
    let (copy, find) = (wide(Item::Copy), wide(Item::Find));
    let h = M.switch as f32;
    let (w, high) = (copy + find + 2.0 * pad, h + 2.0 * pad);
    let marks = sheets.marks(to.line, from, to);
    let (first, last) = (marks.first()?, marks.last()?);
    let margin = M.margin as f32;
    let gap = M.item_gap as f32;
    let mut y = last.bottom() + gap;
    if y + high > app.height - margin {
        y = first.y - gap - high;
    }
    let top = M.bar as f32 + margin;
    let y = y.clamp(top, (app.height - margin - high).max(top)).round();
    let x = last.x + (last.w - w) / 2.0;
    let x = x
        .clamp(margin, (app.width - margin - w).max(margin))
        .round();
    let copied = Rect::new(x + pad, y + pad, copy, h);
    Some(Offer {
        area: Rect::new(x, y, w, high),
        items: [
            (Item::Copy, copied),
            (Item::Find, Rect::new(copied.right(), y + pad, find, h)),
        ],
    })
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
