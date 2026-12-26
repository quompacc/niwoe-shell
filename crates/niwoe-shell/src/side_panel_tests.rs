//! The panel's targets in both modes and layouts, its list of outputs, the
//! pages, the notifications that move, and the keys.

use std::time::Duration;

use super::*;
use crate::{
    audio::{AudioDevice, AudioServiceState},
    bluetooth::BluetoothDevice,
    network::ConnectionKind,
    notifications::Notification,
};

const SIZE: (i32, i32) = (P.width, 900);

fn theme(p: niwoe_tokens::Palette) -> ThemeConfig {
    ThemeConfig {
        colors: niwoe_config::ThemeColors {
            background: p.background,
            surface: p.surface,
            surface_alt: p.surface_alt,
            accent: p.accent,
            accent_alt: p.accent_alt,
            text: p.text,
            text_dim: p.text_dim,
            border: p.border,
            error: p.error,
            warning: p.warning,
            success: p.success,
        },
        ..ThemeConfig::default()
    }
}

fn output(id: u32, name: &str, is_default: bool) -> AudioDevice {
    AudioDevice {
        id,
        name: name.into(),
        volume_percent: Some(50),
        muted: false,
        is_default,
    }
}

fn device(address: &str, name: &str, paired: bool, connected: bool) -> BluetoothDevice {
    BluetoothDevice {
        address: address.into(),
        name: name.into(),
        paired,
        connected,
        battery: connected.then_some(80),
    }
}

/// Everything there is, owned.
struct State {
    network: NetworkState,
    wifi: Vec<WifiNetwork>,
    audio: AudioSnapshot,
    bluetooth: BluetoothSnapshot,
    profile: Option<PowerProfile>,
    center: NotificationCenter,
    now: Instant,
}

impl State {
    fn full() -> Self {
        let now = Instant::now();
        let mut center = NotificationCenter::default();
        for id in 1..=12 {
            let body = "Alle Dateien liegen auf dem Netzlaufwerk und sind lesbar.";
            center.push(Notification {
                created_at: now,
                ..Notification::new(
                    id,
                    "Sicherung",
                    &format!("Meldung {id}"),
                    if id % 2 == 0 { body } else { "" },
                    Some(Duration::from_secs(6)),
                )
            });
        }
        let headphones = output(7, "Nothing Headphone (1)", true);
        Self {
            network: NetworkState::Connected {
                kind: ConnectionKind::Ethernet,
                connection_name: "Kabelgebundene Verbindung 1".into(),
            },
            wifi: vec![WifiNetwork {
                ssid: "Zuhause".into(),
                signal: 80,
                secured: true,
                in_use: true,
                bssid: String::new(),
            }],
            audio: AudioSnapshot {
                service: AudioServiceState::Running,
                default_output: Some(headphones.clone()),
                mic_test: Default::default(),
                default_input: Some(output(9, "Nothing Headphone (1)", true)),
                outputs: vec![output(3, "LG ULTRAFINE", false), headphones],
                inputs: vec![
                    output(8, "Webcam", false),
                    output(9, "Nothing Headphone (1)", true),
                ],
                listening: Vec::new(),
            },
            bluetooth: BluetoothSnapshot {
                adapter_present: true,
                powered: true,
                scanning: false,
                device_status_available: true,
                devices: vec![
                    device("AA:BB:CC:DD:EE:01", "Nothing Headphone (1)", true, true),
                    device("AA:BB:CC:DD:EE:02", "Tastatur", true, false),
                    device("AA:BB:CC:DD:EE:03", "", false, false),
                ],
            },
            profile: Some(PowerProfile::Standard),
            center,
            now,
        }
    }

    fn view(&self) -> View<'_> {
        View {
            date: "Donnerstag, 24. Dezember",
            network: &self.network,
            wifi: &self.wifi,
            wifi_pending: false,
            audio: &self.audio,
            volume_preview: None,
            audio_status: Status::Idle,
            bluetooth: &self.bluetooth,
            bluetooth_pending: false,
            power_profile: self.profile,
            power_status: Status::Idle,
            dark: true,
            recording: false,
            center: &self.center,
            now: self.now,
        }
    }

    fn draw(&self, ui: &mut PanelUi) -> tiny_skia::Pixmap {
        self.draw_in(ui, &ThemeConfig::default(), 0)
    }

    fn draw_in(&self, ui: &mut PanelUi, theme: &ThemeConfig, radius: i32) -> tiny_skia::Pixmap {
        let mut pixmap = tiny_skia::Pixmap::new(SIZE.0 as u32, SIZE.1 as u32).unwrap();
        draw(&mut pixmap.as_mut(), SIZE, radius, theme, &self.view(), ui);
        pixmap
    }
}

fn has(ui: &PanelUi, hit: PanelHit) -> bool {
    ui.hits.iter().any(|(_, h)| *h == hit)
}

fn middle(ui: &PanelUi, hit: PanelHit) -> (f64, f64) {
    let (r, _) = ui.hits.iter().find(|(_, h)| *h == hit).unwrap();
    (f64::from(r.x + r.w / 2), f64::from(r.y + r.h / 2))
}

#[test]
fn targets_lie_apart_inside_the_panel_on_every_page() {
    let state = State::full();
    for page in [Page::Home, Page::Network, Page::Bluetooth] {
        let mut ui = PanelUi {
            page,
            list: Some(Flow::In),
            ..Default::default()
        };
        state.draw(&mut ui);
        assert!(ui.hits.len() >= 3);
        for (i, (r, hit)) in ui.hits.iter().enumerate() {
            assert!(r.x >= 0 && r.y >= 0 && r.w > 0 && r.h > 0, "{hit:?}");
            assert!(r.x + r.w <= SIZE.0 && r.y + r.h <= SIZE.1, "{hit:?}");
            for (other, name) in &ui.hits[i + 1..] {
                let apart = r.x + r.w <= other.x
                    || other.x + other.w <= r.x
                    || r.y + r.h <= other.y
                    || other.y + other.h <= r.y;
                assert!(apart, "{hit:?} and {name:?}");
            }
            let (x, y) = (r.x + r.w / 2, r.y + r.h / 2);
            assert_eq!(ui.at(f64::from(x), f64::from(y)), Some(*hit));
        }
    }
}

#[test]
fn the_outputs_are_listed_only_when_opened() {
    let state = State::full();
    let mut ui = PanelUi::default();
    state.draw(&mut ui);
    assert!(has(&ui, PanelHit::Devices(Flow::Out)));
    assert!(!has(&ui, PanelHit::Use(3)));
    let below = middle(&ui, PanelHit::ClearNotes).1;
    ui.list = Some(Flow::Out);
    state.draw(&mut ui);
    assert!(has(&ui, PanelHit::Use(3)) && has(&ui, PanelHit::Use(7)));
    // The list pushes the notifications down instead of covering them.
    let moved = middle(&ui, PanelHit::ClearNotes).1 - below;
    assert_eq!(moved, f64::from(2 * P.output_height));
    assert!(ui.step_back());
    assert!(ui.list.is_none());
    assert!(!ui.step_back(), "then Escape closes the panel");
}

#[test]
fn missing_hardware_has_no_tile_and_no_target() {
    let mut state = State::full();
    state.bluetooth = BluetoothSnapshot::default();
    state.profile = None;
    state.audio = AudioSnapshot::unavailable();
    state.network = NetworkState::Offline;
    let mut ui = PanelUi::default();
    state.draw(&mut ui);
    for hit in [
        PanelHit::BluetoothPower,
        PanelHit::Open(Page::Bluetooth),
        PanelHit::PowerProfile,
        PanelHit::Mute(Flow::Out),
        PanelHit::Volume,
        PanelHit::Devices(Flow::Out),
    ] {
        assert!(!has(&ui, hit), "{hit:?}");
    }
    assert!(has(&ui, PanelHit::DarkMode) && has(&ui, PanelHit::Screenshot));
}

#[test]
fn the_wheel_moves_the_notifications_and_stops_at_the_oldest() {
    let state = State::full();
    let mut ui = PanelUi::default();
    state.draw(&mut ui);
    assert!(!ui.scroll_notes(false), "the newest are on top");
    let remove = |id| PanelHit::Note(NoteHit::Remove(id));
    assert!(has(&ui, remove(12)) && !has(&ui, remove(1)));
    let mut steps = 0;
    while ui.scroll_notes(true) {
        state.draw(&mut ui);
        steps += 1;
        assert!(steps < 12);
    }
    assert!(has(&ui, remove(1)) && !has(&ui, remove(12)));
    // Fewer entries: the place comes back into range.
    let mut state = state;
    state.center.clear();
    state.draw(&mut ui);
    assert_eq!(ui.first_note, 0);
    assert!(!has(&ui, PanelHit::ClearNotes));
}

#[test]
fn the_keyboard_walks_what_is_drawn() {
    use Direction::{Down, Left, Right, Up};
    let state = State::full();
    let mut ui = PanelUi::default();
    state.draw(&mut ui);
    ui.focus_next(false);
    assert_eq!(ui.focus, Some(PanelHit::Settings));
    ui.focus = Some(PanelHit::Open(Page::Network));
    for (key, to) in [
        (Right, PanelHit::BluetoothPower),
        (Right, PanelHit::Open(Page::Bluetooth)),
        (Left, PanelHit::BluetoothPower),
        (Down, PanelHit::DoNotDisturb),
        (Left, PanelHit::DarkMode),
        (Down, PanelHit::Screenshot),
        (Down, PanelHit::Mute(Flow::Out)),
        (Right, PanelHit::Volume),
        (Down, PanelHit::Devices(Flow::Out)),
        (Up, PanelHit::Volume),
        (Down, PanelHit::Devices(Flow::Out)),
        (Down, PanelHit::Devices(Flow::In)),
        (Left, PanelHit::Mute(Flow::In)),
    ] {
        assert!(ui.focus_towards(key), "{key:?}");
        assert_eq!(ui.focus, Some(to), "{key:?}");
    }
}

#[test]
fn the_volume_follows_the_pointer_beside_the_slider_too() {
    let state = State::full();
    let mut ui = PanelUi::default();
    state.draw(&mut ui);
    let (x, _) = middle(&ui, PanelHit::Volume);
    assert_eq!(ui.volume_at(x), Some(50));
    assert_eq!(ui.volume_at(-50.0), Some(0));
    assert_eq!(ui.volume_at(5000.0), Some(100));
}

#[test]
fn a_device_offers_what_fits_its_state() {
    let state = State::full();
    let mut ui = PanelUi {
        page: Page::Bluetooth,
        busy: Some("AA:BB:CC:DD:EE:02".into()),
        ..Default::default()
    };
    state.draw(&mut ui);
    assert!(has(&ui, PanelHit::Device(0)) && has(&ui, PanelHit::Device(2)));
    assert!(!has(&ui, PanelHit::Device(1)), "it was asked already");
    assert!(has(&ui, PanelHit::Search));
}

/// `NIWOE_SIDEPANEL_PREVIEW=<dir>` writes the pages in both modes.
#[test]
fn side_panel_previews() {
    let Ok(dir) = std::env::var("NIWOE_SIDEPANEL_PREVIEW") else {
        return;
    };
    let state = State::full();
    for (mode, p, radius) in [
        ("dunkel", niwoe_tokens::Palette::DARK, 0),
        ("hell", niwoe_tokens::Palette::LIGHT, 20),
    ] {
        let theme = theme(p);
        for (name, page, open) in [
            ("start", Page::Home, false),
            ("ausgabe", Page::Home, true),
            ("netzwerk", Page::Network, false),
            ("bluetooth", Page::Bluetooth, false),
        ] {
            let mut ui = PanelUi {
                page,
                list: open.then_some(Flow::In),
                ..Default::default()
            };
            let picture = state.draw_in(&mut ui, &theme, radius);
            let mut out = tiny_skia::Pixmap::new(SIZE.0 as u32, SIZE.1 as u32).unwrap();
            let g = theme.glass_tint_color();
            out.fill(tiny_skia::Color::from_rgba8(g.r, g.g, g.b, 255));
            out.draw_pixmap(
                0,
                0,
                picture.as_ref(),
                &tiny_skia::PixmapPaint::default(),
                tiny_skia::Transform::identity(),
                None,
            );
            out.save_png(format!("{dir}/{name}-{mode}.png")).unwrap();
        }
    }
}
