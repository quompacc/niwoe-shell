use niwoe_i18n::t;
use std::cell::{Cell, RefCell};

use niwoe_config::ThemeConfig;
use niwoe_tokens::QuickSettings;

use crate::{
    audio::AudioSnapshot,
    glass_kit::{draw_symbol, fill, outline, section_label, text_at, Ink},
    network::{ConnectionKind, NetworkState},
    panel_view::status_symbols::Symbol as StatusSymbol,
    popup_card::draw_card_body,
    power_profile::PowerProfile,
    Painter, Rect, TextRenderer,
};
use niwoe_ui::{
    effect::{measure_text, truncate_to_fit, Symbol},
    paint::Rect as UiRect,
    style::Color,
};
use tiny_skia::PixmapMut;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuickSettingsHit {
    Card,
    Settings,
    Workspace,
    Logout,
    Network,
    Bluetooth,
    Display,
    AudioMute,
    Volume(u8),
    PowerProfile,
    Lock,
    Sleep,
    Restart,
    PowerOff,
}

const ZERO_RECT: Rect = Rect {
    x: 0,
    y: 0,
    w: 0,
    h: 0,
};

thread_local! {
    static SETTINGS: Cell<Rect> = const { Cell::new(ZERO_RECT) };
    static NETWORK: Cell<Rect> = const { Cell::new(ZERO_RECT) };
    static BLUETOOTH: Cell<Rect> = const { Cell::new(ZERO_RECT) };
    static DISPLAY: Cell<Rect> = const { Cell::new(ZERO_RECT) };
    static AUDIO_MUTE: Cell<Rect> = const { Cell::new(ZERO_RECT) };
    static VOLUME: Cell<Rect> = const { Cell::new(ZERO_RECT) };
    static WORKSPACE: Cell<Rect> = const { Cell::new(ZERO_RECT) };
    static POWER_PROFILE: Cell<Rect> = const { Cell::new(ZERO_RECT) };
    static LOCK: Cell<Rect> = const { Cell::new(ZERO_RECT) };
    static SLEEP: Cell<Rect> = const { Cell::new(ZERO_RECT) };
    static LOGOUT: Cell<Rect> = const { Cell::new(ZERO_RECT) };
    static RESTART: Cell<Rect> = const { Cell::new(ZERO_RECT) };
    static POWER_OFF: Cell<Rect> = const { Cell::new(ZERO_RECT) };
}

pub struct QuickSettingsState<'a> {
    /// The session menu of the bar's power button instead of the status menu.
    pub session: bool,
    pub network: &'a NetworkState,
    pub audio: &'a AudioSnapshot,
    pub bluetooth: &'a crate::bluetooth::BluetoothSnapshot,
    pub bluetooth_pending: bool,
    pub volume_preview: Option<u8>,
    pub audio_status: crate::deck_mutation::Status,
    pub power_status: crate::deck_mutation::Status,
    pub power_profile: Option<PowerProfile>,
    pub workspace_name: &'a str,
    /// The id of the session action chosen once (`SESSION_ACTIONS`).
    pub armed: Option<&'a str>,
    /// logind offers suspend.
    pub can_suspend: bool,
    /// A restart finishes an update.
    pub restart: Option<&'a crate::restart_required::RestartNeed>,
}

/// Forgets where the last menu's controls were: the other one has none of
/// them.
fn clear_slots() {
    for slot in [
        &SETTINGS,
        &NETWORK,
        &BLUETOOTH,
        &DISPLAY,
        &AUDIO_MUTE,
        &VOLUME,
        &WORKSPACE,
        &POWER_PROFILE,
        &LOCK,
        &SLEEP,
        &LOGOUT,
        &RESTART,
        &POWER_OFF,
    ] {
        slot.with(|slot| slot.set(ZERO_RECT));
    }
}

/// The status menu (approved draft, round 5): sound, connections and the
/// workspace, as tiles on the glass card like the Hub's. The session has its
/// own card, opened by the bar's power button.
pub fn draw(
    painter: &mut Painter<'_>,
    _font: &RefCell<Option<TextRenderer>>,
    theme: &ThemeConfig,
    state: QuickSettingsState<'_>,
) {
    let q = QuickSettings::DEFAULT;
    draw_card_body(painter, theme);
    let ink = Ink::new(&crate::ui::tokens::glass_theme_from_config(theme), theme).bgra();
    let Some(mut pm) = painter.pixmap() else {
        return;
    };
    let pm = &mut pm;
    let x = q.padding;
    let w = q.width - 2 * q.padding;
    let mut y = q.padding;
    clear_slots();
    if state.session {
        y = heading(pm, &ink, x, y, w, t!("Session"), None);
        deck_session::draw(pm, &ink, x, y, w, &state);
        draw_keyboard_focus(painter, theme);
        return;
    }

    // Sound: heading with the device (or what is happening), then the pill.
    let device = state.audio.default_output.as_ref();
    let muted = device.is_none_or(|d| d.muted);
    let audio_ready =
        device.is_some() && state.audio_status != crate::deck_mutation::Status::Pending;
    let detail = match state.audio_status {
        _ if state.volume_preview.is_some() => t!("Release to apply").to_string(),
        crate::deck_mutation::Status::Pending => t!("Changing …##volume").into(),
        crate::deck_mutation::Status::Failed => t!("Not applied – try again").into(),
        crate::deck_mutation::Status::Idle => device
            .map(|d| d.name.clone())
            .unwrap_or_else(|| t!("Unavailable").into()),
    };
    y = heading(
        pm,
        &ink,
        x,
        y,
        w,
        t!("Sound##heading"),
        Some((&detail, ink.dim)),
    );
    let pill = rect(x, y, w, q.slider_row_height);
    fill(pm, pill, ink.fill, pill.height / 2);
    outline(pm, pill, ink.border, pill.height / 2, BORDER);
    let mute = rect(x, y, q.slider_row_height, q.slider_row_height);
    status_icon(
        pm,
        StatusSymbol::Audio(muted),
        mute,
        if audio_ready { ink.text } else { ink.dim },
    );
    AUDIO_MUTE.with(|slot| slot.set(if audio_ready { hit(mute) } else { ZERO_RECT }));
    let volume = state
        .volume_preview
        .or_else(|| device.and_then(|d| d.volume_percent));
    let value = volume.map_or_else(|| "—".to_string(), |v| format!("{v} %"));
    let value_w = q.slider_row_height;
    let slider = rect(
        mute.x + mute.width,
        y,
        w - mute.width - value_w - q.tile_padding,
        q.slider_row_height,
    );
    draw_slider(pm, &ink, slider, volume.unwrap_or(0), muted);
    VOLUME.with(|slot| {
        slot.set(if volume.is_some() {
            hit(slider)
        } else {
            ZERO_RECT
        })
    });
    let value_x = x + w - q.tile_padding - measure_text(&value, CAPTION).0;
    text_at(pm, &value, value_x, pill, CAPTION, ink.text);
    y += q.slider_row_height + q.section_gap;

    // Connections with the settings link beside them: two tiles per row.
    let link = t!("All settings ›");
    let link_w = measure_text(link, CAPTION).0;
    let link_rect = rect(x + w - link_w, y, link_w, q.label_height);
    SETTINGS.with(|slot| slot.set(hit(link_rect)));
    y = heading(
        pm,
        &ink,
        x,
        y,
        w,
        t!("Connections"),
        Some((link, ink.accent)),
    );
    y = deck_controls::draw(pm, &ink, rect(x, y, w, 0), &state) + q.section_gap;

    // The workspace.
    let row = rect(x, y, w, q.row_height);
    tile(pm, &ink, row, false);
    let icon = icon_box(pm, &ink, row, false);
    draw_symbol(
        pm,
        Symbol::Workspace,
        icon.x + (icon.width - q.icon_size) / 2,
        icon.y + (icon.height - q.icon_size) / 2,
        q.icon_size,
        ink.dim,
    );
    let label_x = icon.x + icon.width + q.tile_padding;
    two_lines(
        pm,
        &ink,
        label_x,
        row,
        x + w - label_x - q.tile_padding * 2,
        t!("Workspace"),
        state.workspace_name,
    );
    text_at(
        pm,
        "›",
        x + w - q.tile_padding - measure_text("›", BODY).0,
        row,
        BODY,
        ink.dim,
    );
    WORKSPACE.with(|slot| slot.set(hit(row)));
    draw_keyboard_focus(painter, theme);
}

const BORDER: f32 = niwoe_tokens::Controls::BORDER as f32;
const BODY: f32 = niwoe_tokens::Typography::DEFAULT.body_size as f32;
const CAPTION: f32 = niwoe_tokens::Typography::DEFAULT.caption_size as f32;
const TILE_RADIUS: i32 = niwoe_tokens::Hub::DEFAULT.tile_radius;

fn rect(x: i32, y: i32, width: i32, height: i32) -> UiRect {
    UiRect {
        x,
        y,
        width,
        height,
    }
}

/// The hit slot for a drawn rectangle.
fn hit(r: UiRect) -> Rect {
    Rect {
        x: r.x,
        y: r.y,
        w: r.width,
        h: r.height,
    }
}

/// A section heading ("TON"), optionally with a detail on the right.
/// Returns where the section's content starts.
fn heading(
    pm: &mut PixmapMut<'_>,
    ink: &Ink,
    x: i32,
    y: i32,
    w: i32,
    title: &str,
    detail: Option<(&str, Color)>,
) -> i32 {
    let q = QuickSettings::DEFAULT;
    let label = rect(x, y, w, q.label_height);
    section_label(pm, label, title, ink);
    if let Some((detail, color)) = detail {
        let title_w = measure_text(&title.to_uppercase(), CAPTION).0 + q.tile_padding;
        let room = w - title_w;
        let shown = truncate_to_fit(detail, room, CAPTION);
        let detail_x = x + w - measure_text(&shown, CAPTION).0;
        text_at(pm, &shown, detail_x, label, CAPTION, color);
    }
    y + q.label_height + q.label_gap
}

/// A tile on the glass, a button: control fill and rim; marked tiles are
/// lit.
fn tile(pm: &mut PixmapMut<'_>, ink: &Ink, r: UiRect, marked: bool) {
    fill(
        pm,
        r,
        if marked { ink.accent_soft } else { ink.control },
        TILE_RADIUS,
    );
    outline(pm, r, ink.rim, TILE_RADIUS, BORDER);
}

/// The square behind a tile's symbol, at the tile's left; lit when on.
fn icon_box(pm: &mut PixmapMut<'_>, ink: &Ink, tile: UiRect, on: bool) -> UiRect {
    let q = QuickSettings::DEFAULT;
    let size = q.icon_box_size;
    let r = rect(
        tile.x + q.tile_padding,
        tile.y + (tile.height - size) / 2,
        size,
        size,
    );
    fill(
        pm,
        r,
        if on { ink.accent_soft } else { ink.fill },
        q.icon_box_radius,
    );
    r
}

/// Label over detail, the pair centred in `row`.
fn two_lines(
    pm: &mut PixmapMut<'_>,
    ink: &Ink,
    x: i32,
    row: UiRect,
    room: i32,
    label: &str,
    detail: &str,
) {
    let q = QuickSettings::DEFAULT;
    let line = q.label_height + niwoe_tokens::Spacing::DEFAULT.xs;
    let top = row.y + (row.height - 2 * line) / 2;
    let label = truncate_to_fit(label, room, BODY);
    let detail = truncate_to_fit(detail, room, CAPTION);
    text_at(pm, &label, x, rect(x, top, room, line), BODY, ink.text);
    text_at(
        pm,
        &detail,
        x,
        rect(x, top + line, room, line),
        CAPTION,
        ink.dim,
    );
}

/// A bar symbol (sound, network, power …) centred in `r`, in `color`
/// (already in the canvas's channel order).
fn status_icon(pm: &mut PixmapMut<'_>, symbol: StatusSymbol, r: UiRect, color: Color) {
    let Some(icon) = crate::panel_view::status_symbols::icon(symbol, color) else {
        return;
    };
    let size = niwoe_tokens::Panel::DEFAULT.status_icon_size as u32;
    niwoe_ui::effect::paint_icon(pm, &icon, r, size);
}

fn draw_slider(pm: &mut PixmapMut<'_>, ink: &Ink, area: UiRect, volume: u8, muted: bool) {
    let q = QuickSettings::DEFAULT;
    let track = rect(
        area.x,
        area.y + (area.height - q.slider_height) / 2,
        area.width,
        q.slider_height,
    );
    fill(pm, track, ink.border, q.slider_height / 2);
    let share = i32::from(volume.min(100));
    let done = rect(track.x, track.y, track.width * share / 100, track.height);
    if done.width > 0 {
        fill(
            pm,
            done,
            if muted { ink.dim } else { ink.accent },
            q.slider_height / 2,
        );
    }
    let thumb = q.slider_thumb_size;
    let centre = track.x + track.width * share / 100;
    let knob = rect(
        (centre - thumb / 2).clamp(track.x - thumb / 2, track.x + track.width - thumb / 2),
        area.y + (area.height - thumb) / 2,
        thumb,
        thumb,
    );
    fill(pm, knob, if muted { ink.dim } else { ink.text }, thumb / 2);
}

pub fn hit_test(width: u32, height: u32, x: f64, y: f64) -> Option<QuickSettingsHit> {
    if !(Rect {
        x: 0,
        y: 0,
        w: width as i32,
        h: height as i32,
    })
    .contains(x, y)
    {
        return None;
    }
    for (slot, hit) in [
        (&SETTINGS, QuickSettingsHit::Settings),
        (&WORKSPACE, QuickSettingsHit::Workspace),
        (&NETWORK, QuickSettingsHit::Network),
        (&BLUETOOTH, QuickSettingsHit::Bluetooth),
        (&DISPLAY, QuickSettingsHit::Display),
        (&AUDIO_MUTE, QuickSettingsHit::AudioMute),
        (&POWER_PROFILE, QuickSettingsHit::PowerProfile),
        (&LOCK, QuickSettingsHit::Lock),
        (&SLEEP, QuickSettingsHit::Sleep),
        (&LOGOUT, QuickSettingsHit::Logout),
        (&RESTART, QuickSettingsHit::Restart),
        (&POWER_OFF, QuickSettingsHit::PowerOff),
    ] {
        if slot.with(Cell::get).contains(x, y) {
            return Some(hit);
        }
    }
    let volume = VOLUME.with(Cell::get);
    if volume.contains(x, y) {
        return Some(QuickSettingsHit::Volume(volume_from_slider_x(volume, x)));
    }
    Some(QuickSettingsHit::Card)
}

/// Map a card-local pointer x to the current slider value. During a drag the
/// pointer may leave the bar horizontally, so the value is clamped at 0/100.
pub fn volume_from_x(x: f64) -> Option<u8> {
    let volume = VOLUME.with(Cell::get);
    (volume.w > 0).then(|| volume_from_slider_x(volume, x))
}

fn volume_from_slider_x(volume: Rect, x: f64) -> u8 {
    let fraction = ((x - f64::from(volume.x)) / f64::from(volume.w)).clamp(0.0, 1.0);
    (fraction * 100.0).round() as u8
}

include!("deck_keyboard.rs");

#[path = "deck_controls.rs"]
mod deck_controls;
pub(crate) use deck_controls::card_height;

#[path = "deck_session.rs"]
mod deck_session;
pub(crate) use deck_session::restart_note;

#[cfg(test)]
#[path = "deck_session_tests.rs"]
mod session_tests;

include!("deck_tests.rs");
