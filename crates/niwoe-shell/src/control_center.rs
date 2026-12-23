//! Shared Control Center frame: sidebar navigation for settings and the Leiste page.
//! Draw only on invalidation. Native symbols use the bounded shared artwork cache.
use niwoe_i18n::{mark, t, tr};
use niwoe_tokens::{ControlCenter, Controls, Spacing, Typography};
use niwoe_ui::{
    effect::{symbol_icon, truncate_to_fit, Symbol},
    ui_length, Position, Rect, TaffyRect, Theme, UiSize, Widget, WidgetState, WidgetStyle,
};
use tiny_skia::PixmapMut;

#[path = "control_center/frame.rs"]
pub(crate) mod frame;
#[path = "control_center/panel_modules.rs"]
pub(crate) mod panel_modules;
#[path = "control_center/panel_page.rs"]
pub(crate) mod panel_page;
use crate::settings_view::SettingsCategory as Category;
use crate::store::Section;
use frame::fill;
use niwoe_catalog::Category as StoreCategory;

const C: ControlCenter = ControlCenter::DEFAULT;
const S: Spacing = Spacing::DEFAULT;

/// One entry of the navigation: a settings page, the Leiste page or a
/// part of the store.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Page {
    Settings(Category),
    Panel,
    Store(Section),
}

/// The two areas of the wide card, each with its own navigation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Area {
    Settings,
    Store,
}

/// A group of the navigation: heading, the pages' place line, pages.
pub(crate) type Group = (&'static str, &'static str, &'static [Page]);

/// The store's navigation (approved draft "NIWOE Store im Hub").
pub(crate) const STORE_GROUPS: [Group; 2] = [
    (
        mark!("APPS"),
        mark!("Apps"),
        &[
            Page::Store(Section::Discover),
            Page::Store(Section::Installed),
            Page::Store(Section::Updates),
            Page::Store(Section::Flathub),
        ],
    ),
    (
        mark!("CATEGORIES"),
        mark!("Apps"),
        &[
            Page::Store(Section::Category(StoreCategory::Internet)),
            Page::Store(Section::Category(StoreCategory::Office)),
            Page::Store(Section::Category(StoreCategory::Multimedia)),
            Page::Store(Section::Category(StoreCategory::Graphics)),
            Page::Store(Section::Category(StoreCategory::Development)),
            Page::Store(Section::Category(StoreCategory::Games)),
            Page::Store(Section::Category(StoreCategory::System)),
            Page::Store(Section::Category(StoreCategory::Accessories)),
        ],
    ),
];

/// The settings' navigation groups, in the order of the drafts.
pub(crate) const GROUPS: [Group; 4] = [
    (
        mark!("PERSONAL"),
        mark!("Settings · Personal"),
        &[
            Page::Settings(Category::Theme),
            Page::Settings(Category::Layout),
            Page::Panel,
            Page::Settings(Category::Workspaces),
            Page::Settings(Category::DefaultApps),
            Page::Settings(Category::Language),
        ],
    ),
    (
        mark!("DEVICES"),
        mark!("Settings · Devices"),
        &[
            Page::Settings(Category::Display),
            Page::Settings(Category::Sound),
            Page::Settings(Category::Input),
            Page::Settings(Category::Shortcuts),
            Page::Settings(Category::Cursor),
            Page::Settings(Category::Printers),
        ],
    ),
    (
        mark!("CONNECTIONS"),
        mark!("Settings · Connections"),
        &[
            Page::Settings(Category::Network),
            Page::Settings(Category::Bluetooth),
        ],
    ),
    (
        mark!("SYSTEM"),
        mark!("Settings · System"),
        &[
            Page::Settings(Category::Accessibility),
            Page::Settings(Category::Power),
            Page::Settings(Category::Users),
            Page::Settings(Category::Restore),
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
            Self::Panel => t!("Panel"),
            Self::Store(section) => section.label(),
        }
    }
    pub(crate) fn id(self) -> &'static str {
        match self {
            Self::Settings(category) => category.chip_id(),
            Self::Panel => "cc-panel",
            Self::Store(section) => section.id(),
        }
    }
    pub(crate) fn area(self) -> Area {
        match self {
            Self::Store(_) => Area::Store,
            Self::Settings(_) | Self::Panel => Area::Settings,
        }
    }
    pub(crate) fn icon(self) -> Symbol {
        match self {
            Self::Panel => Symbol::Panel,
            Self::Store(section) => section.symbol(),
            Self::Settings(category) => match category {
                Category::Theme => Symbol::Palette,
                Category::Cursor => Symbol::Pointer,
                Category::Layout => Symbol::Window,
                Category::Accessibility => Symbol::Eye,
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
                Category::Restore => Symbol::History,
                Category::Language => Symbol::Globe,
                Category::SystemOverview => Symbol::Info,
            },
        }
    }
    /// Pages for hardware this machine lacks are left out.
    fn available(self) -> bool {
        match self {
            Self::Settings(category) => crate::settings_view::category_available(category),
            Self::Panel | Self::Store(_) => true,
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

fn groups(area: Area) -> &'static [Group] {
    match area {
        Area::Settings => &GROUPS,
        Area::Store => &STORE_GROUPS,
    }
}

/// The pages of an area shown on this machine, in navigation order.
pub(crate) fn pages(area: Area) -> impl Iterator<Item = Page> {
    groups(area)
        .iter()
        .flat_map(|(_, _, pages)| pages.iter().copied())
        .filter(|page| page.available())
}

/// Every page of both areas (to find a page by its id).
pub(crate) fn all_pages() -> impl Iterator<Item = Page> {
    pages(Area::Settings).chain(pages(Area::Store))
}

/// The place line above a page's title ("Einstellungen · Geräte").
pub(crate) fn place_line(page: Page) -> &'static str {
    groups(page.area())
        .iter()
        .find(|(_, _, pages)| pages.contains(&page))
        .map_or("", |(_, name, _)| tr(name))
}

/// A heading or an entry of the navigation, with its place.
enum Slot {
    Heading(&'static str, i32),
    Entry(Page, Rect),
}

/// Lays the navigation out for a card `height` tall. Entries shrink a
/// little on short cards so every page stays reachable.
fn slots(height: u32, area: Area) -> Vec<Slot> {
    let groups: Vec<(&'static str, Vec<Page>)> = groups(area)
        .iter()
        .map(|(label, _, pages)| {
            let shown: Vec<Page> = pages.iter().copied().filter(|p| p.available()).collect();
            (tr(label), shown)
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

fn entries(height: u32, area: Area) -> impl Iterator<Item = (Page, Rect)> {
    slots(height, area)
        .into_iter()
        .filter_map(|slot| match slot {
            Slot::Entry(page, rect) => Some((page, rect)),
            Slot::Heading(..) => None,
        })
}

/// The `index`-th shown entry's place (keyboard focus ring).
pub(crate) fn entry_rect(height: u32, area: Area, index: usize) -> Rect {
    entries(height, area).nth(index).map_or(
        Rect {
            x: 0,
            y: 0,
            width: 0,
            height: 0,
        },
        |(_, rect)| rect,
    )
}

pub(crate) fn hit(height: u32, area: Area, x: i32, y: i32) -> Option<Page> {
    entries(height, area)
        .find(|(_, r)| x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height)
        .map(|(page, _)| page)
}

struct Entry {
    rect: Rect,
    page: Page,
    selected: bool,
    /// A count on the right ("3" updates).
    badge: Option<Box<str>>,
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
            let at = Rect {
                x: area.x + C.nav_item_pad,
                width: size,
                ..area
            };
            niwoe_ui::effect::paint_icon(canvas, &icon, at, size as u32);
        }
        let x = area.x + C.nav_item_pad + size + C.nav_item_pad;
        let mut right = area.x + area.width - S.md;
        if let Some(badge) = &self.badge {
            let store = niwoe_tokens::Store::DEFAULT;
            let caption = Typography::DEFAULT.caption_size as f32;
            let w = niwoe_ui::effect::measure_text(badge, caption)
                .0
                .max(store.badge_size - S.sm)
                + S.sm;
            let pill = Rect {
                x: right - w,
                y: area.y + (area.height - store.badge_size) / 2,
                width: w,
                height: store.badge_size,
            };
            fill(canvas, pill, p.accent, store.badge_size / 2);
            frame::paint_text_centered(canvas, badge, pill, caption, p.on_accent());
            right = pill.x - S.sm;
        }
        text(
            canvas,
            Rect {
                x,
                width: right - x,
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
    headings: Vec<(&'static str, i32)>,
    /// A dim line at the bottom ("Quelle: …").
    footer: Option<Box<str>>,
    children: Vec<Box<dyn Widget>>,
}
impl Sidebar {
    /// The navigation of `active`'s area, `active` marked.
    pub(crate) fn new(height: u32, active: Page) -> Self {
        Self::with_badge(height, active, None)
    }

    /// Like [`Sidebar::new`]; `badge` puts a count beside one entry.
    pub(crate) fn with_badge(height: u32, active: Page, badge: Option<(Page, usize)>) -> Self {
        let area = active.area();
        let children = entries(height, area)
            .map(|(page, rect)| {
                Box::new(Entry {
                    rect,
                    page,
                    selected: page == active,
                    badge: badge
                        .filter(|(marked, _)| *marked == page)
                        .map(|(_, count)| count.to_string().into()),
                }) as Box<dyn Widget>
            })
            .collect();
        let headings = slots(height, area)
            .into_iter()
            .filter_map(|slot| match slot {
                Slot::Heading(label, y) => Some((label, y)),
                Slot::Entry(..) => None,
            })
            .collect();
        Self {
            height,
            headings,
            footer: None,
            children,
        }
    }

    pub(crate) fn with_footer(mut self, text: &str) -> Self {
        self.footer = Some(text.into());
        self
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
        for &(label, y) in &self.headings {
            let row = Rect {
                x: area.x + C.nav_pad_x + C.nav_item_pad,
                y: area.y + y,
                width: C.sidebar_width,
                height: C.nav_heading_height - S.xs,
            };
            frame::paint_text_left_centered(canvas, label, row.x, row, size, p.text_dim);
        }
        if let Some(footer) = &self.footer {
            let row = Rect {
                x: area.x + C.nav_pad_x + C.nav_item_pad,
                y: area.y + area.height - C.nav_pad_y - C.nav_heading_height,
                width: C.sidebar_width - C.nav_pad_x * 2,
                height: C.nav_heading_height,
            };
            frame::paint_text_left_centered(canvas, footer, row.x, row, size, p.text_dim);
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
        for (height, area, active) in [
            (820, Area::Settings, Page::Panel),
            (700, Area::Settings, Page::Panel),
            (820, Area::Store, Page::Store(Section::Installed)),
            (700, Area::Store, Page::Store(Section::Installed)),
        ] {
            let shown: Vec<Page> = pages(area).collect();
            let tree = Sidebar::new(height, active);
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
                assert_eq!(r, entry_rect(height, area, index));
                assert_eq!(
                    hit(height, area, r.x + r.width / 2, r.y + r.height / 2),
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
                "Aussehen",
                "Schreibtisch",
                "Leiste",
                "Arbeitsbereiche",
                "Standard-Apps",
                "Sprache",
                "Anzeige",
                "Ton",
                "Tastatur",
                "Tastenkürzel",
                "Maus und Touchpad",
                "Drucker",
                "Netzwerk",
                "Bluetooth",
                "Barrierefreiheit",
                "Energie",
                "Benutzer",
                "Snapshots",
                "Über dieses Gerät",
            ]
        );
        assert_eq!(
            Page::for_settings(Category::PinnedApps),
            Page::Settings(Category::DefaultApps)
        );
    }
}
