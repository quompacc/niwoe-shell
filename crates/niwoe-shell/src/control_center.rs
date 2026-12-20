//! Shared Control Center frame: sidebar navigation for settings and the Leiste page.
//! Draw only on invalidation. Native symbols use the bounded shared artwork cache.
use niwoe_tokens::{ControlCenter, Controls, Spacing, Typography};
use niwoe_ui::{
    effect::{symbol_icon, truncate_to_fit, Symbol},
    ui_length, Position, Rect, TaffyRect, Theme, UiSize, Widget, WidgetState, WidgetStyle,
};
use tiny_skia::{PixmapMut, PixmapPaint, Transform};

#[path = "control_center/frame.rs"]
pub(crate) mod frame;
#[path = "control_center/panel_modules.rs"]
pub(crate) mod panel_modules;
#[path = "control_center/panel_page.rs"]
pub(crate) mod panel_page;
use crate::settings_view::SettingsCategory as Category;
use frame::fill;

const C: ControlCenter = ControlCenter::DEFAULT;
const S: Spacing = Spacing::DEFAULT;

/// One entry of the navigation: a settings page or the Leiste page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Page {
    Settings(Category),
    Panel,
}

/// The navigation's groups (heading, the pages' place line, pages),
/// in the order of the drafts.
pub(crate) const GROUPS: [(&str, &str, &[Page]); 4] = [
    (
        "DARSTELLUNG",
        "Einstellungen · Darstellung",
        &[
            Page::Settings(Category::Theme),
            Page::Settings(Category::Wallpaper),
            Page::Settings(Category::Cursor),
            Page::Panel,
        ],
    ),
    (
        "PROGRAMME",
        "Einstellungen · Programme",
        &[
            Page::Settings(Category::DefaultApps),
            Page::Settings(Category::Workspaces),
        ],
    ),
    (
        "GERÄTE",
        "Einstellungen · Geräte",
        &[
            Page::Settings(Category::Display),
            Page::Settings(Category::Network),
            Page::Settings(Category::Bluetooth),
            Page::Settings(Category::Sound),
            Page::Settings(Category::Input),
            Page::Settings(Category::Shortcuts),
            Page::Settings(Category::Printers),
        ],
    ),
    (
        "SYSTEM",
        "Einstellungen · System",
        &[
            Page::Settings(Category::Power),
            Page::Settings(Category::Users),
            Page::Settings(Category::Updates),
            Page::Settings(Category::SystemOverview),
        ],
    ),
];

#[derive(Default)]
pub(crate) struct Navigation {
    pub(crate) sidebar_focus: Option<usize>,
    pub(crate) widget_focus: Option<&'static str>,
}

impl Page {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Settings(category) => category.label(),
            Self::Panel => "Leiste",
        }
    }
    pub(crate) fn id(self) -> &'static str {
        match self {
            Self::Settings(category) => category.chip_id(),
            Self::Panel => "cc-panel",
        }
    }
    pub(crate) fn icon(self) -> Symbol {
        match self {
            Self::Panel => Symbol::Panel,
            Self::Settings(category) => match category {
                Category::Theme => Symbol::Palette,
                Category::Wallpaper => Symbol::Image,
                Category::Cursor => Symbol::Pointer,
                Category::DefaultApps | Category::PinnedApps => Symbol::Grid,
                Category::Workspaces => Symbol::Workspace,
                Category::Display => Symbol::Monitor,
                Category::Network => Symbol::NetworkWired,
                Category::Bluetooth => Symbol::Bluetooth,
                Category::Sound => Symbol::Speaker,
                Category::Input => Symbol::Keyboard,
                Category::Shortcuts => Symbol::Shortcut,
                Category::Printers => Symbol::Printer,
                Category::Power => Symbol::Battery,
                Category::Users => Symbol::User,
                Category::Updates => Symbol::Refresh,
                Category::SystemOverview => Symbol::Info,
            },
        }
    }
    /// Pages for hardware this machine lacks are left out.
    fn available(self) -> bool {
        match self {
            Self::Settings(category) => crate::settings_view::category_available(category),
            Self::Panel => true,
        }
    }
    pub(crate) fn for_settings(category: Category) -> Self {
        // Old requests for the pinned apps land on the apps page.
        match category {
            Category::PinnedApps => Self::Settings(Category::DefaultApps),
            category => Self::Settings(category),
        }
    }
}

/// The pages shown on this machine, in navigation order.
pub(crate) fn pages() -> impl Iterator<Item = Page> {
    GROUPS
        .iter()
        .flat_map(|(_, _, pages)| pages.iter().copied())
        .filter(|page| page.available())
}

/// The place line above a page's title ("Einstellungen · Geräte").
pub(crate) fn place_line(page: Page) -> &'static str {
    GROUPS
        .iter()
        .find(|(_, _, pages)| pages.contains(&page))
        .map_or("", |(_, name, _)| name)
}

/// A heading or an entry of the navigation, with its place.
enum Slot {
    Heading(&'static str, i32),
    Entry(Page, Rect),
}

/// Lays the navigation out for a card `height` tall. Entries shrink a
/// little on short cards so every page stays reachable.
fn slots(height: u32) -> Vec<Slot> {
    let groups: Vec<(&'static str, Vec<Page>)> = GROUPS
        .iter()
        .map(|(label, _, pages)| {
            let shown: Vec<Page> = pages.iter().copied().filter(|p| p.available()).collect();
            (*label, shown)
        })
        .filter(|(_, pages)| !pages.is_empty())
        .collect();
    let count: i32 = groups.iter().map(|(_, pages)| pages.len() as i32).sum();
    let fixed = C.nav_pad_y * 2
        + groups.len() as i32 * C.nav_heading_height
        + (groups.len() as i32 - 1).max(0) * C.nav_group_gap
        + count * C.nav_item_gap;
    let item =
        ((height as i32 - fixed) / count.max(1)).clamp(C.nav_item_min_height, C.nav_item_height);
    let mut y = C.nav_pad_y;
    let mut out = Vec::new();
    for (label, pages) in groups {
        out.push(Slot::Heading(label, y));
        y += C.nav_heading_height;
        for page in pages {
            out.push(Slot::Entry(
                page,
                Rect {
                    x: C.nav_pad_x,
                    y,
                    width: C.sidebar_width - C.nav_pad_x - C.nav_divider_gap,
                    height: item,
                },
            ));
            y += item + C.nav_item_gap;
        }
        y += C.nav_group_gap;
    }
    out
}

fn entries(height: u32) -> impl Iterator<Item = (Page, Rect)> {
    slots(height).into_iter().filter_map(|slot| match slot {
        Slot::Entry(page, rect) => Some((page, rect)),
        Slot::Heading(..) => None,
    })
}

/// The `index`-th shown entry's place (keyboard focus ring).
pub(crate) fn entry_rect(height: u32, index: usize) -> Rect {
    entries(height).nth(index).map_or(
        Rect {
            x: 0,
            y: 0,
            width: 0,
            height: 0,
        },
        |(_, rect)| rect,
    )
}

pub(crate) fn hit(height: u32, x: i32, y: i32) -> Option<Page> {
    entries(height)
        .find(|(_, r)| x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height)
        .map(|(page, _)| page)
}

struct Entry {
    rect: Rect,
    page: Page,
    selected: bool,
}
impl Widget for Entry {
    fn id(&self) -> Option<&'static str> {
        Some(self.page.id())
    }
    fn style(&self) -> WidgetStyle {
        WidgetStyle {
            position: Position::Absolute,
            inset: TaffyRect {
                left: ui_length(self.rect.x as f32),
                top: ui_length(self.rect.y as f32),
                ..WidgetStyle::default().inset
            },
            size: UiSize {
                width: ui_length(self.rect.width as f32),
                height: ui_length(self.rect.height as f32),
            },
            ..Default::default()
        }
    }
    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, state: WidgetState) {
        let p = theme.palette;
        let ink = |alpha| niwoe_ui::style::Color { a: alpha, ..p.text };
        let hub = niwoe_tokens::Hub::DEFAULT;
        if self.selected || state == WidgetState::Pressed {
            fill(canvas, area, ink(hub.selected_alpha), C.nav_item_radius);
        } else if state != WidgetState::Idle {
            fill(canvas, area, ink(hub.fill_alpha), C.nav_item_radius);
        }
        let size = Controls::SYMBOL_SIZE as i32;
        let icon_color = if self.selected { p.accent } else { p.text_dim };
        if let Some(icon) = symbol_icon(self.page.icon(), icon_color, size as u32) {
            canvas.draw_pixmap(
                area.x + C.nav_item_pad,
                area.y + (area.height - size) / 2,
                icon.as_ref().as_ref(),
                &PixmapPaint::default(),
                Transform::identity(),
                None,
            );
        }
        let x = area.x + C.nav_item_pad + size + C.nav_item_pad;
        text(
            canvas,
            Rect {
                x,
                width: area.x + area.width - S.md - x,
                ..area
            },
            self.page.label(),
            p.text,
        );
        // Keyboard focus is painted by the common launcher overlay.
    }
}

pub(crate) struct Sidebar {
    height: u32,
    children: Vec<Box<dyn Widget>>,
}
impl Sidebar {
    pub(crate) fn new(height: u32, active: Page) -> Self {
        let children = entries(height)
            .map(|(page, rect)| {
                Box::new(Entry {
                    rect,
                    page,
                    selected: page == active,
                }) as Box<dyn Widget>
            })
            .collect();
        Self { height, children }
    }
}
impl Widget for Sidebar {
    fn style(&self) -> WidgetStyle {
        WidgetStyle {
            flex_shrink: 0.0,
            size: UiSize {
                width: ui_length(C.sidebar_width as f32),
                height: ui_length(self.height as f32),
            },
            ..Default::default()
        }
    }
    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, _: WidgetState) {
        let p = theme.palette;
        // The divider between navigation and page.
        fill(
            canvas,
            Rect {
                x: area.x + area.width - 1,
                width: 1,
                ..area
            },
            niwoe_ui::style::Color {
                a: niwoe_tokens::Hub::DEFAULT.fill_alpha,
                ..p.text
            },
            0,
        );
        let size = Typography::DEFAULT.caption_size as f32;
        for slot in slots(self.height) {
            if let Slot::Heading(label, y) = slot {
                let row = Rect {
                    x: area.x + C.nav_pad_x + C.nav_item_pad,
                    y: area.y + y,
                    width: C.sidebar_width,
                    height: C.nav_heading_height - S.xs,
                };
                frame::paint_text_left_centered(canvas, label, row.x, row, size, p.text_dim);
            }
        }
    }
    fn children(&self) -> &[Box<dyn Widget>] {
        &self.children
    }
}

pub(crate) fn draw_sidebar(canvas: &mut PixmapMut<'_>, height: u32, active: Page, theme: &Theme) {
    let sidebar = Sidebar::new(height, active);
    if let Ok(layout) = niwoe_ui::compute_layout(
        &sidebar,
        niwoe_ui::PixelSize {
            width: C.sidebar_width as u32,
            height,
        },
    ) {
        let _ = niwoe_ui::render(&sidebar, &layout, canvas, theme, &|_| WidgetState::Idle);
    }
}

fn text(canvas: &mut PixmapMut<'_>, area: Rect, label: &str, color: niwoe_tokens::Color) {
    let size = Typography::DEFAULT.body_size as f32;
    frame::paint_text_left_centered(
        canvas,
        &truncate_to_fit(label, area.width, size),
        area.x,
        area,
        size,
        color,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shown_page_has_a_row_and_is_hit_where_it_is_drawn() {
        // Full HD, and the card on a 1280 x 800 screen (the smallest canvas).
        for height in [820, 700] {
            let shown: Vec<Page> = pages().collect();
            let tree = Sidebar::new(height, Page::Panel);
            let layout = niwoe_ui::compute_layout(
                &tree,
                niwoe_ui::PixelSize {
                    width: C.sidebar_width as u32,
                    height,
                },
            )
            .unwrap();
            assert_eq!(layout.root.children.len(), shown.len());
            for (index, node) in layout.root.children.iter().enumerate() {
                let r = node.rect;
                assert_eq!(r, entry_rect(height, index));
                assert_eq!(
                    hit(height, r.x + r.width / 2, r.y + r.height / 2),
                    Some(shown[index])
                );
                assert!(
                    r.y + r.height <= height as i32,
                    "row {index} below the card"
                );
            }
        }
    }

    #[test]
    fn the_navigation_follows_the_draft() {
        let labels: Vec<&str> = GROUPS
            .iter()
            .flat_map(|(_, _, pages)| pages.iter().map(|p| p.label()))
            .collect();
        assert_eq!(
            labels,
            [
                "Design",
                "Hintergrund",
                "Mauszeiger",
                "Leiste",
                "Standard-Apps",
                "Arbeitsbereiche",
                "Anzeige",
                "Netzwerk",
                "Bluetooth",
                "Audio",
                "Eingabe",
                "Tastenkürzel",
                "Drucker",
                "Energie",
                "Benutzer",
                "Updates",
                "Übersicht",
            ]
        );
        assert_eq!(
            Page::for_settings(Category::PinnedApps),
            Page::Settings(Category::DefaultApps)
        );
    }
}
