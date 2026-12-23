//! What lies on the picture while the pointer moves: its name and a close
//! button at the top, a bar with the steps, the zoom, the turn and the
//! whole screen at the bottom. Layout and drawing.

use niwoe_scene::draw::{fill, line_height, rounded, stroke, symbol, text, text_centered};
use niwoe_scene::Style;
use niwoe_tokens::{FileDialog, Viewer};
use niwoe_ui::effect::Symbol;
use tiny_skia::PixmapMut;

const V: Viewer = Viewer::DEFAULT;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    Close,
    Previous,
    Next,
    Smaller,
    /// The zoom itself: fits the window, or shows the picture's own size.
    Zoom,
    Larger,
    Turn,
    Fullscreen,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn holds(&self, x: f64, y: f64) -> bool {
        x >= f64::from(self.x)
            && y >= f64::from(self.y)
            && x < f64::from(self.x + self.w)
            && y < f64::from(self.y + self.h)
    }
}

/// What the controls say; drawn again only when it changes.
#[derive(Debug, Clone, PartialEq)]
pub struct Said {
    pub name: String,
    /// Which one of how many.
    pub place: Option<(usize, usize)>,
    /// `None` without a picture.
    pub percent: Option<u32>,
    pub window: (i32, i32),
    pub fullscreen: bool,
    pub hover: Option<Item>,
    pub pressed: bool,
}

/// The two surfaces and the buttons, all in the window's coordinates.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    pub title: Rect,
    pub bar: Rect,
    pub buttons: Vec<(Item, Rect)>,
    count: Option<Rect>,
    dividers: Vec<i32>,
}

impl Layout {
    pub fn new(said: &Said) -> Layout {
        let (w, h) = said.window;
        let close = Rect {
            x: w - V.margin - V.bar_height,
            y: V.margin,
            w: V.bar_height,
            h: V.bar_height,
        };
        let title = Rect {
            x: V.margin,
            y: V.margin,
            w: (w - 2 * V.margin).max(1),
            h: V.bar_height,
        };
        let mut buttons = vec![(Item::Close, close)];
        let mut x = V.bar_pad;
        let mut count = None;
        let mut dividers = Vec::new();
        let y = V.bar_pad;
        let mut place = |x: &mut i32, item, w| {
            let r = Rect {
                x: *x,
                y,
                w,
                h: V.button,
            };
            buttons.push((item, r));
            *x += w;
        };
        if let Some((_, all)) = said.place {
            place(&mut x, Item::Previous, V.button);
            let widest = format!("{all} / {all}");
            let w = niwoe_ui::measure_text(&widest, V.label_size).0 + V.label_pad;
            count = Some(Rect {
                x,
                y,
                w,
                h: V.button,
            });
            x += w;
            place(&mut x, Item::Next, V.button);
        }
        if said.percent.is_some() {
            if count.is_some() {
                dividers.push(x + V.divider / 2);
                x += V.divider;
            }
            place(&mut x, Item::Smaller, V.button);
            let w = niwoe_ui::measure_text("1600 %", V.label_size).0 + V.label_pad;
            place(&mut x, Item::Zoom, w);
            place(&mut x, Item::Larger, V.button);
            dividers.push(x + V.divider / 2);
            x += V.divider;
            place(&mut x, Item::Turn, V.button);
            place(&mut x, Item::Fullscreen, V.button);
        }
        let bar = Rect {
            x: (w - x - V.bar_pad) / 2,
            y: h - V.margin - V.bar_height,
            w: if x > V.bar_pad { x + V.bar_pad } else { 0 },
            h: V.bar_height,
        };
        for (_, r) in buttons.iter_mut().skip(1) {
            r.x += bar.x;
            r.y += bar.y;
        }
        for r in count.iter_mut() {
            r.x += bar.x;
            r.y += bar.y;
        }
        for d in &mut dividers {
            *d += bar.x;
        }
        Layout {
            title,
            bar,
            buttons,
            count,
            dividers,
        }
    }

    pub fn hit(&self, x: f64, y: f64) -> Option<Item> {
        let hit = |(item, r): &(Item, Rect)| r.holds(x, y).then_some(*item);
        self.buttons.iter().find_map(hit)
    }

    /// The pointer lies on the bar or the title, not only on a button.
    pub fn covers(&self, x: f64, y: f64) -> bool {
        self.hit(x, y).is_some() || self.bar.holds(x, y)
    }
}

/// The pen for one of the surfaces: `at` is its place in the window.
pub struct Pen<'a> {
    pub style: &'a Style,
    /// Square corners (compact layout).
    pub square: bool,
    pub at: Rect,
}

impl Pen<'_> {
    fn radius(&self, radius: i32) -> f32 {
        if self.square {
            0.0
        } else {
            radius as f32
        }
    }

    fn ground(&self, out: &mut PixmapMut, r: Rect) {
        let p = self.style.palette;
        let cover = FileDialog::cover(p, false);
        let (x, y) = ((r.x - self.at.x) as f32, (r.y - self.at.y) as f32);
        let (w, h) = (r.w as f32, r.h as f32);
        let radius = self.radius(V.radius);
        if let Some(path) = rounded(x, y, w, h, radius) {
            let ground = niwoe_scene::draw::with_alpha(p.surface, cover);
            fill(out, &path, ground);
        }
        if let Some(path) = rounded(x + 0.5, y + 0.5, w - 1.0, h - 1.0, radius) {
            stroke(out, &path, self.style.frame, 1.0);
        }
    }

    fn button(&self, out: &mut PixmapMut, r: Rect, sign: Symbol, said: &Said, item: Item) {
        self.state(out, r, said, item);
        let p = self.style.palette;
        let icon = V.icon as i32;
        symbol(
            out,
            sign,
            p.text,
            V.icon,
            (r.x - self.at.x + (r.w - icon) / 2) as f32,
            (r.y - self.at.y) as f32 + r.h as f32 / 2.0,
        );
    }

    fn state(&self, out: &mut PixmapMut, r: Rect, said: &Said, item: Item) {
        if said.hover != Some(item) {
            return;
        }
        let p = self.style.palette;
        let color = if said.pressed {
            FileDialog::selected(p)
        } else {
            FileDialog::fill(p)
        };
        let (x, y) = ((r.x - self.at.x) as f32, (r.y - self.at.y) as f32);
        let radius = self.radius(V.button_radius);
        if let Some(path) = rounded(x, y, r.w as f32, r.h as f32, radius) {
            fill(out, &path, color);
        }
    }

    /// Name and close button.
    pub fn title(&self, out: &mut PixmapMut, layout: &Layout, said: &Said) {
        let p = self.style.palette;
        let room = layout.title.w - V.bar_height - V.margin;
        let inside = room - 2 * V.margin;
        if inside > V.bar_height {
            let name = niwoe_ui::truncate_to_fit(&said.name, inside, V.label_size);
            let w = niwoe_ui::measure_text(&name, V.label_size).0 + 2 * V.margin;
            self.ground(out, Rect { w, ..layout.title });
            let top = (V.bar_height as f32 - line_height(V.label_size)) / 2.0;
            text(out, &name, V.label_size, V.margin as f32, top, p.text);
        }
        for (item, r) in &layout.buttons {
            if *item == Item::Close {
                self.ground(out, *r);
                let inset = (V.bar_height - V.button) / 2;
                let button = Rect {
                    x: r.x + inset,
                    y: r.y + inset,
                    w: V.button,
                    h: V.button,
                };
                self.button(out, button, Symbol::Close, said, Item::Close);
            }
        }
    }

    /// The bar at the bottom.
    pub fn bar(&self, out: &mut PixmapMut, layout: &Layout, said: &Said) {
        let p = self.style.palette;
        self.ground(out, layout.bar);
        let label = |out: &mut PixmapMut, r: Rect, s: &str, color| {
            let middle = (r.x - self.at.x) as f32 + r.w as f32 / 2.0;
            let top = (r.y - self.at.y) as f32 + (r.h as f32 - line_height(V.label_size)) / 2.0;
            text_centered(out, s, V.label_size, middle, top, color);
        };
        if let (Some(r), Some((at, all))) = (layout.count, said.place) {
            label(out, r, &format!("{at} / {all}"), p.text_dim);
        }
        for x in &layout.dividers {
            let r = V.bar_height as f32;
            if let Some(path) = rounded((x - self.at.x) as f32, r * 0.3, 1.0, r * 0.4, 0.0) {
                fill(out, &path, FileDialog::selected(p));
            }
        }
        for (item, r) in &layout.buttons {
            let sign = match item {
                Item::Close => continue,
                Item::Zoom => {
                    self.state(out, *r, said, *item);
                    label(out, *r, &format!("{} %", said.percent.unwrap_or(0)), p.text);
                    continue;
                }
                Item::Previous => Symbol::ChevronLeft,
                Item::Next => Symbol::ChevronRight,
                Item::Smaller => Symbol::Minus,
                Item::Larger => Symbol::Plus,
                Item::Turn => Symbol::Turn,
                Item::Fullscreen => Symbol::Fullscreen,
            };
            self.button(out, *r, sign, said, *item);
        }
    }

    /// The window without a picture: what is wrong.
    pub fn note(&self, out: &mut PixmapMut, said: &str) {
        let p = self.style.palette;
        let (w, h) = (self.at.w as f32, self.at.h as f32);
        if let Some(path) = rounded(0.0, 0.0, w, h, 0.0) {
            fill(out, &path, p.background);
        }
        let size = V.note_size;
        let line = line_height(size);
        let icon = 2 * V.icon;
        let top = (h - line - V.margin as f32 - icon as f32) / 2.0;
        symbol(
            out,
            Symbol::Image,
            p.text_dim,
            icon,
            (w - icon as f32) / 2.0,
            top + icon as f32 / 2.0,
        );
        let said = niwoe_ui::truncate_to_fit(said, self.at.w - 2 * V.margin, size);
        let top = top + icon as f32 + V.margin as f32;
        text_centered(out, &said, size, w / 2.0, top, p.text_dim);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(window: (i32, i32)) -> Said {
        Said {
            name: "Bergsee am Morgen.jpg".into(),
            place: Some((3, 128)),
            percent: Some(42),
            window,
            fullscreen: false,
            hover: Some(Item::Turn),
            pressed: false,
        }
    }

    #[test]
    fn the_controls_fit_on_the_smallest_window() {
        let l = Layout::new(&said((V.min_width, V.min_height)));
        assert!(l.bar.x >= V.margin, "{l:?}");
        assert!(l.title.y + l.title.h < l.bar.y);
        for (item, r) in &l.buttons {
            let (x, y) = (f64::from(r.x + r.w / 2), f64::from(r.y + r.h / 2));
            assert_eq!(l.hit(x, y), Some(*item));
            assert!(r.x >= 0 && r.x + r.w <= V.min_width);
        }
        for pair in l.buttons[1..].windows(2) {
            assert!(pair[0].1.x + pair[0].1.w <= pair[1].1.x);
        }
    }

    #[test]
    fn a_single_picture_has_no_steps_and_a_message_no_bar() {
        let one = Said {
            place: None,
            ..said((800, 600))
        };
        let l = Layout::new(&one);
        assert!(!l.buttons.iter().any(|b| b.0 == Item::Next));
        let none = Said {
            percent: None,
            ..one
        };
        assert_eq!(Layout::new(&none).bar.w, 0);
    }

    /// `NIWOE_VIEWER_PREVIEW=<dir>` writes the controls in both modes.
    #[test]
    fn previews() {
        let Ok(dir) = std::env::var("NIWOE_VIEWER_PREVIEW") else {
            return;
        };
        let _scale = niwoe_ui::scale::enter(niwoe_ui::Scale::whole(2));
        for mode in ["dark", "light"] {
            let style = Style::load(mode);
            let said = said((640, 400));
            let layout = Layout::new(&said);
            let mut all = tiny_skia::Pixmap::new(1280, 800).unwrap();
            all.fill(tiny_skia::Color::from_rgba8(70, 110, 130, 255));
            for (at, bar) in [(layout.title, false), (layout.bar, true)] {
                let size = |v: i32| (v * 2) as u32;
                let mut part = tiny_skia::Pixmap::new(size(at.w), size(at.h)).unwrap();
                let pen = Pen {
                    style: &style,
                    square: mode == "light",
                    at,
                };
                if bar {
                    pen.bar(&mut part.as_mut(), &layout, &said);
                } else {
                    pen.title(&mut part.as_mut(), &layout, &said);
                }
                all.draw_pixmap(
                    at.x * 2,
                    at.y * 2,
                    part.as_ref(),
                    &tiny_skia::PixmapPaint::default(),
                    tiny_skia::Transform::identity(),
                    None,
                );
            }
            all.save_png(format!("{dir}/viewer-{mode}.png")).unwrap();
        }
    }
}
