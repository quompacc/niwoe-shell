//! The store t!("Apps") in the wide Hub card (approved draft "NIWOE Store
//! im Hub"): the store's navigation on the left, the Hub's head with the
//! store's search, and below a glass panel with the page: Entdecken,
//! Installiert, a category, the hits of a search, a program's page, or
//! "Aktualisierungen" (the former settings page, moved here).
//!
//! Built from the shell's state for each draw and each hit test, like the
//! settings; the lists, tiles and pills are `niwoe_ui::widget::collection`.

#[path = "store_view/detail.rs"]
mod detail;
#[path = "store_view/detail_body.rs"]
mod detail_body;
pub(crate) use detail_body::homepage;
use niwoe_i18n::t;
#[path = "store_view/flathub.rs"]
mod flathub;
#[path = "store_view/ids.rs"]
pub(crate) mod ids;
#[path = "store_view/lists.rs"]
mod lists;
#[path = "store_view/updates.rs"]
mod updates;
#[path = "store_view/updates_parts.rs"]
mod updates_parts;

use crate::store::{Program, Section, StoreUi};
use niwoe_tokens::{Controls, Hub, Settings, Store};
use niwoe_ui::{
    effect::{paint_border, paint_fill, rounded_rect_path, symbol_icon, Symbol},
    style::Color,
    ui_length,
    widget::collection::{ActionButton, Mark, Status, Tone, Trailing},
    widget::{Container, Widget},
    FlexDirection, Rect, TaffyRect, Theme, UiSize, WidgetState, WidgetStyle,
};
use std::sync::Arc;
use tiny_skia::PixmapMut;

const C: Settings = Settings::DEFAULT;
const S: Store = Store::DEFAULT;
const H: Hub = Hub::DEFAULT;

/// Everything the store's pages show, borrowed from the shell for one
/// draw.
pub(crate) struct StoreState<'a> {
    pub(crate) ui: &'a StoreUi,
    pub(crate) updates: &'a crate::updates::View,
    pub(crate) icons: &'a crate::icons::IconCache,
    pub(crate) glass_border: Color,
}

impl StoreState<'_> {
    /// The program whose page is open.
    fn detail(&self) -> Option<&Program> {
        let package = self.ui.detail.as_deref()?;
        crate::store::programs::find(&self.ui.programs, package)
    }

    /// The store's job on `package`, while it runs.
    fn running_for(&self, package: &str) -> Option<&crate::updates::Running> {
        self.updates
            .running
            .as_ref()
            .filter(|r| r.job.package() == Some(package))
    }

    /// The package service is busy: a run, or a check for updates (it
    /// does one thing at a time).
    pub(crate) fn busy(&self) -> bool {
        self.updates.running.is_some() || self.updates.check == crate::updates::CheckState::Checking
    }

    fn update_count(&self) -> usize {
        match self.updates.check {
            crate::updates::CheckState::Ready => self.updates.count(),
            _ => 0,
        }
    }
}

/// The page in front, for the head and the sidebar.
fn page_titles(state: &StoreState<'_>) -> (String, String) {
    if let Some(program) = state.detail() {
        return (
            t!("Apps · {category}", category = program.category.label()),
            program.name.clone(),
        );
    }
    if !state.ui.query.trim().is_empty() {
        return (t!("Apps").into(), t!("Search").into());
    }
    (t!("Apps").into(), state.ui.section.label().into())
}

pub(crate) fn build_store_widget_tree(
    width: u32,
    height: u32,
    state: &StoreState<'_>,
    theme: &Theme,
) -> Box<dyn Widget> {
    let cc = niwoe_tokens::ControlCenter::DEFAULT;
    let content_w = width.saturating_sub(cc.sidebar_width as u32);
    let content_h = crate::settings_view::page_body_height(height);
    // A program's page marks its category, as the draft does.
    let section = state
        .detail()
        .map_or(state.ui.section, |p| Section::Category(p.category));
    let active = crate::control_center::Page::Store(section);
    let count = state.update_count();
    let sidebar = crate::control_center::Sidebar::with_badge(
        height,
        active,
        (count > 0).then_some((crate::control_center::Page::Store(Section::Updates), count)),
    );
    let sources = state.ui.scan.as_ref().map_or("", |s| {
        let flathub = s.flathub.source == crate::flathub::Source::On;
        crate::store::sources_line(&s.repositories, flathub)
    });
    let sidebar = Box::new(sidebar.with_footer(sources)) as Box<dyn Widget>;
    let (place, title) = page_titles(state);
    let hint_query = state.ui.query.as_str();
    let header = Box::new(crate::settings_view::SettingsHeader::with_search(
        content_w as i32,
        (&place, &title),
        (hint_query, t!("Search apps")),
        state.glass_border,
    )) as Box<dyn Widget>;
    let body = body(content_w, content_h, state, theme);
    let column = Box::new(Container::new(
        WidgetStyle {
            flex_direction: FlexDirection::Column,
            flex_shrink: 0.0,
            size: UiSize {
                width: ui_length(content_w as f32),
                height: ui_length(height as f32),
            },
            ..Default::default()
        },
        vec![header, body],
    )) as Box<dyn Widget>;
    Box::new(Container::new(
        WidgetStyle {
            flex_direction: FlexDirection::Row,
            size: UiSize {
                width: ui_length(width as f32),
                height: ui_length(height as f32),
            },
            ..Default::default()
        },
        vec![sidebar, column],
    ))
}

/// The page body below the head.
fn body(content_w: u32, content_h: u32, state: &StoreState<'_>, theme: &Theme) -> Box<dyn Widget> {
    let searching = !state.ui.query.trim().is_empty();
    let inner = Inner::new(content_w, content_h);
    let content = match state.detail() {
        Some(program) => detail::build(program, inner, state, theme),
        None if state.ui.section == Section::Updates && !searching => {
            updates::build(inner, state, theme)
        }
        None if state.ui.section == Section::Flathub && !searching => {
            flathub::build(inner, state, theme)
        }
        None => lists::build(inner, state, theme),
    };
    panel(content_w, content_h, content)
}

/// The room inside the page's panel.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Inner {
    pub(crate) width: i32,
    pub(crate) height: i32,
}

impl Inner {
    pub(crate) fn new(content_w: u32, content_h: u32) -> Self {
        Self {
            width: content_w as i32 - C.content_pad * 2 - C.group_pad * 2,
            height: content_h as i32 - C.content_pad - C.group_pad * 2,
        }
    }
}

/// The glass panel the page sits on, as wide and tall as a settings
/// group (the whole body, the same distance to every edge).
fn panel(content_w: u32, content_h: u32, content: Vec<Box<dyn Widget>>) -> Box<dyn Widget> {
    let group = Box::new(Panel {
        width: content_w as i32 - C.content_pad * 2,
        height: (content_h as i32 - C.content_pad).max(0),
        children: vec![Box::new(Container::column(0, content))],
    }) as Box<dyn Widget>;
    Box::new(Container::top_viewport(
        content_w,
        content_h,
        0,
        C.content_pad,
        0,
        vec![group],
    ))
}

struct Panel {
    width: i32,
    height: i32,
    children: Vec<Box<dyn Widget>>,
}

impl Widget for Panel {
    fn style(&self) -> WidgetStyle {
        let pad = ui_length(C.group_pad as f32);
        WidgetStyle {
            flex_direction: FlexDirection::Column,
            padding: TaffyRect {
                left: pad,
                right: pad,
                top: pad,
                bottom: pad,
            },
            size: UiSize {
                width: ui_length(self.width as f32),
                height: ui_length(self.height as f32),
            },
            ..Default::default()
        }
    }
    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, _: WidgetState) {
        if let Some(path) = rounded_rect_path(area, theme.radius.lg) {
            paint_fill(canvas, &path, theme.palette.surface_alt);
            paint_border(canvas, &path, theme.palette.border, 1.0);
        }
    }
    fn children(&self) -> &[Box<dyn Widget>] {
        &self.children
    }
}

/// A gap of `height` in a column.
pub(crate) fn spacer(height: i32) -> Box<dyn Widget> {
    Box::new(Container::new(
        WidgetStyle {
            flex_shrink: 0.0,
            size: UiSize {
                width: ui_length(1.0_f32),
                height: ui_length(height.max(0) as f32),
            },
            ..Default::default()
        },
        Vec::new(),
    ))
}

/// The program's icon: the theme's when it is installed and the theme has
/// it, else the catalogue's (rastered in the background, `store::art`),
/// else its initial.
pub(crate) fn mark(program: &Program, icons: &crate::icons::IconCache, size: u32) -> Mark {
    program
        .icon
        .as_deref()
        .filter(|_| program.is_installed())
        .and_then(|name| crate::output_scale::icon(icons, name, size))
        .map(Arc::new)
        .or_else(|| crate::store::art::get(&program.package, size))
        .map_or_else(|| Mark::letter(&program.name), Mark::Image)
}

pub(crate) fn symbol(symbol: Symbol, color: Color) -> Option<Arc<tiny_skia::Pixmap>> {
    symbol_icon(symbol, color, Controls::SYMBOL_SIZE)
}

/// What an item shows on the right in a list: its progress while the
/// store works on it, "✓ Installiert", or t!("Install").
pub(crate) fn trailing(
    program: &Program,
    act: Option<&'static str>,
    state: &StoreState<'_>,
    theme: &Theme,
) -> Trailing {
    let p = theme.palette;
    if let Some(running) = state.running_for(&program.package) {
        let label = crate::updates::text::phase_label(&running.phase);
        return Trailing::Progress(
            running.fraction as f32,
            Status {
                label: label.into(),
                symbol: None,
                tone: Tone::Plain,
            },
        );
    }
    if program.is_installed() {
        return Trailing::Status(Status {
            label: t!("Installed").into(),
            symbol: symbol(Symbol::CheckCircle, p.success),
            tone: Tone::Good,
        });
    }
    if program.flathub {
        // Its page first: there it says what it may access.
        return Trailing::Action(ActionButton::new(act, t!("View"), false));
    }
    // While another run goes on, the pill waits (no id).
    let id = act.filter(|_| !state.busy());
    Trailing::Action(ActionButton::new(id, t!("Install"), false))
}

/// Rows that fit into `height` with `S.row_gap` between them.
pub(crate) fn rows_fitting(height: i32) -> usize {
    ((height + S.row_gap) / (S.row_height + S.row_gap)).max(0) as usize
}

/// Draws the store into the launcher's canvas.
pub(crate) fn draw_store(
    canvas: &mut [u8],
    (width, height): (u32, u32),
    state: &StoreState<'_>,
    focused_widget: Option<&'static str>,
    theme_config: &niwoe_config::ThemeConfig,
    state_fn: &dyn Fn(&[usize]) -> WidgetState,
) {
    let theme = crate::glass_kit::glass_theme(theme_config);
    let root = build_store_widget_tree(width, height, state, &theme);
    crate::settings_view::draw_widget_page(
        canvas,
        (width, height),
        root.as_ref(),
        focused_widget,
        theme_config,
        state_fn,
    );
}

/// The row height of the Hub's icon box, so list rows line up with it.
pub(crate) const ICON_SIZE: u32 = H.app_icon_size as u32;

#[cfg(test)]
#[path = "store_view/tests.rs"]
mod tests;
#[cfg(test)]
#[path = "store_view/updates_tests.rs"]
mod updates_tests;
