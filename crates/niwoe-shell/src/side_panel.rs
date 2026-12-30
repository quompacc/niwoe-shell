//! The side panel behind the bar's status button (DESIGN.md,
//! "Seitenleiste"): the quick settings and the sound on top, the
//! notifications below them. The network and Bluetooth tiles open a page
//! in the same place.
//!
//! Drawing collects the click targets; pointer and keyboard use the same
//! ones.

use std::time::Instant;

use niwoe_config::{ThemeConfig, ThemeSurface};
use niwoe_tokens::SidePanel;
use niwoe_ui::{effect::paint_focus, Theme};
use tiny_skia::PixmapMut;

use crate::{
    audio::{AudioSnapshot, Flow},
    bluetooth::BluetoothSnapshot,
    card_parts::{hit, neighbour, rect, slider_value, Direction, TILE_RADIUS},
    deck_mutation::Status,
    glass_kit::{fill, Ink},
    network::{NetworkState, WifiNetwork},
    notification_view::NoteHit,
    notifications::NotificationCenter,
    power_profile::PowerProfile,
    Rect,
};

mod home;
mod notes;
mod pages;

const P: SidePanel = SidePanel::DEFAULT;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Page {
    #[default]
    Home,
    Network,
    Bluetooth,
}

/// What a click or Enter does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PanelHit {
    Settings,
    Back,
    Open(Page),
    BluetoothPower,
    DarkMode,
    DoNotDisturb,
    Screenshot,
    PowerProfile,
    Mute(Flow),
    Volume,
    /// Shows or hides the list of outputs or microphones.
    Devices(Flow),
    /// Uses the device with this id, one of the shown list.
    Use(u32),
    /// Rows of the shown lists, by place.
    Wifi(usize),
    Device(usize),
    Search,
    /// The settings page about what is shown.
    PageSettings,
    ClearNotes,
    Note(NoteHit),
}

/// What the panel shows and where its targets are.
#[derive(Default)]
pub(crate) struct PanelUi {
    pub(crate) page: Page,
    /// The list of devices that is open.
    pub(crate) list: Option<Flow>,
    /// The Bluetooth device something was asked of.
    pub(crate) busy: Option<String>,
    /// The first notification shown; the wheel moves it.
    pub(crate) first_note: usize,
    pub(crate) more_notes: bool,
    pub(crate) hover: Option<PanelHit>,
    pub(crate) focus: Option<PanelHit>,
    hits: Vec<(Rect, PanelHit)>,
    /// Scratch for the notifications' own targets.
    note_hits: Vec<(Rect, NoteHit)>,
}

/// The state drawn.
pub(crate) struct View<'a> {
    pub(crate) date: &'a str,
    pub(crate) network: &'a NetworkState,
    pub(crate) wifi: &'a [WifiNetwork],
    pub(crate) wifi_pending: bool,
    pub(crate) audio: &'a AudioSnapshot,
    pub(crate) volume_preview: Option<u8>,
    pub(crate) audio_status: Status,
    pub(crate) bluetooth: &'a BluetoothSnapshot,
    pub(crate) bluetooth_pending: bool,
    pub(crate) power_profile: Option<PowerProfile>,
    pub(crate) power_status: Status,
    pub(crate) dark: bool,
    pub(crate) recording: bool,
    pub(crate) center: &'a NotificationCenter,
    pub(crate) now: Instant,
}

/// The canvas with what every part draws with.
struct Pen<'c, 'p> {
    pm: &'c mut PixmapMut<'p>,
    ink: Ink,
    theme: Theme,
}

impl PanelUi {
    /// As it opens: the first page, nothing chosen.
    pub(crate) fn reset(&mut self) {
        self.show(Page::Home);
        self.first_note = 0;
        self.busy = None;
    }

    pub(crate) fn show(&mut self, page: Page) {
        self.page = page;
        self.list = None;
        self.focus = None;
        self.hover = None;
    }

    /// Escape: closes the list, then the page. False when there is nothing
    /// left but the panel itself.
    pub(crate) fn step_back(&mut self) -> bool {
        if self.page != Page::Home {
            self.show(Page::Home);
        } else {
            return self.list.take().is_some();
        }
        true
    }

    fn push(&mut self, area: niwoe_ui::paint::Rect, target: PanelHit) {
        self.hits.push((hit(area), target));
    }

    fn hovered(&self, target: PanelHit) -> bool {
        self.hover == Some(target)
    }

    pub(crate) fn at(&self, x: f64, y: f64) -> Option<PanelHit> {
        let mut found = self.hits.iter().rev();
        found.find(|(r, _)| r.contains(x, y)).map(|(_, hit)| *hit)
    }

    /// The volume under a pointer at `x`, also beside the slider while it
    /// is dragged.
    pub(crate) fn volume_at(&self, x: f64) -> Option<u8> {
        let (slider, _) = self.hits.iter().find(|(_, h)| *h == PanelHit::Volume)?;
        Some(slider_value(*slider, x))
    }

    fn focused(&self) -> Option<usize> {
        let focus = self.focus?;
        self.hits.iter().position(|(_, hit)| *hit == focus)
    }

    /// Tab and Shift+Tab, in reading order.
    pub(crate) fn focus_next(&mut self, back: bool) {
        let count = self.hits.len();
        if count == 0 {
            return;
        }
        let next = match (self.focused(), back) {
            (None, false) => 0,
            (None, true) => count - 1,
            (Some(at), false) => (at + 1) % count,
            (Some(at), true) => (at + count - 1) % count,
        };
        self.focus = Some(self.hits[next].1);
    }

    /// An arrow key: to the target drawn next to the focused one. False
    /// when there is none.
    pub(crate) fn focus_towards(&mut self, direction: Direction) -> bool {
        let Some(from) = self.focused() else {
            self.focus_next(matches!(direction, Direction::Left | Direction::Up));
            return true;
        };
        let rects: Vec<Rect> = self.hits.iter().map(|(rect, _)| *rect).collect();
        let next = neighbour(&rects, from, direction);
        if let Some(next) = next {
            self.focus = Some(self.hits[next].1);
        }
        next.is_some()
    }

    /// Moves the notifications by one; true when that changes the picture.
    pub(crate) fn scroll_notes(&mut self, down: bool) -> bool {
        if self.page != Page::Home || (down && !self.more_notes) || (!down && self.first_note == 0)
        {
            return false;
        }
        self.first_note = if down {
            self.first_note + 1
        } else {
            self.first_note - 1
        };
        true
    }
}

/// Paint the panel over the whole canvas of `width` x `height`; `radius` is
/// 0 where it lies flush against the edges of the monitor and the bar.
pub(crate) fn draw(
    canvas: &mut PixmapMut<'_>,
    (width, height): (i32, i32),
    radius: i32,
    config: &ThemeConfig,
    view: &View<'_>,
    ui: &mut PanelUi,
) {
    let theme = crate::ui::tokens::glass_theme_from_config(config);
    ground(canvas, (width, height), radius, config);
    let mut pen = Pen {
        pm: canvas,
        ink: crate::glass_kit::ink(&theme, config),
        theme,
    };
    ui.hits.clear();
    ui.more_notes = false;
    let area = rect(P.padding, 0, width - 2 * P.padding, height);
    match ui.page {
        Page::Home => home::draw(&mut pen, area, view, ui),
        Page::Network => pages::network(&mut pen, area, view, ui),
        Page::Bluetooth => pages::bluetooth(&mut pen, area, view, ui),
    }
    if let Some(at) = ui.focused() {
        let r = ui.hits[at].0;
        let ring = rect(r.x, r.y, r.w, r.h);
        paint_focus(pen.pm, ring, pen.theme.palette.border_focus(), TILE_RADIUS);
    }
}

/// The glass of the panel. Flush, only the side to the windows has a line.
fn ground(
    canvas: &mut PixmapMut<'_>,
    (width, height): (i32, i32),
    radius: i32,
    config: &ThemeConfig,
) {
    let area = rect(0, 0, width, height);
    if radius > 0 {
        crate::glass_card::paint_glass(canvas, area, radius, config, ThemeSurface::Popup);
        return;
    }
    let alpha = config
        .decorations
        .shell_surface_fill_alpha(ThemeSurface::Popup);
    let tint = crate::glass_kit::with_alpha(config.glass_tint_color(), alpha);
    fill(canvas, area, tint, 0);
    let line = rect(0, 0, niwoe_tokens::Controls::BORDER, height);
    let border = crate::ui::tokens::glass_border_from_config(config);
    fill(canvas, line, border, 0);
}

#[cfg(test)]
#[path = "side_panel_tests.rs"]
mod tests;
