//! The lock screen as one picture (approved draft, round 5): the blurred
//! wallpaper, a large clock with the date, and a glass card with the user,
//! the password pill and one line of help, warning or error below it. A
//! pill at the bottom left names the keyboard layout, one at the bottom
//! right shows the network link and the power source.

use niwoe_i18n::t;
use niwoe_scene::{Card, FieldText, FooterPill, PillState, Side, Tone};
use niwoe_ui::effect::Symbol;
use tiny_skia::{Pixmap, PixmapMut};

/// What the password field is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Idle,
    Pending,
    Failed,
}

/// Everything that changes between two pictures.
pub struct Scene<'a> {
    pub time: &'a str,
    pub date: &'a str,
    pub user: &'a str,
    /// "Gesperrt seit 11:30".
    pub since: &'a str,
    pub password_len: usize,
    pub status: Status,
    pub caps_lock: bool,
    /// The keyboard layout's name, empty while unknown.
    pub layout: &'a str,
    /// The network link that is up, if any.
    pub link: Option<niwoe_sysfs::Link>,
    /// t!("Mains power"), or the battery's charge such as "72 % · lädt".
    pub power: &'a str,
}

/// The power source as the footer names it.
pub fn power_label(battery: &niwoe_sysfs::BatterySnapshot) -> String {
    use niwoe_sysfs::ChargeState;
    if !battery.present {
        return t!("Mains power").to_string();
    }
    match battery.state {
        ChargeState::Charging => t!("{percent}% · charging", percent = battery.capacity),
        ChargeState::Full => t!("{percent}% · full", percent = battery.capacity),
        _ => t!("{percent}%", percent = battery.capacity),
    }
}

pub use niwoe_scene::{bake_shadow, Layout, Style};

/// Draw the whole picture over `bg` into `out` (both RGBA, same size).
/// `cover` is the glass card's tint cover for this background.
pub fn paint(out: &mut PixmapMut, bg: &Pixmap, style: &Style, scene: &Scene, cover: u8) {
    out.data_mut().copy_from_slice(bg.data());
    let (width, height) = niwoe_ui::scale::logical_size(out.width(), out.height());
    let layout = Layout::new(width, height);
    niwoe_scene::paint_clock(out, style, &layout, scene.time, scene.date);

    // One line below the pill: error, then Caps Lock, then the hint.
    let (line, tone) = match (scene.status, scene.caps_lock) {
        (Status::Failed, _) => (t!("Wrong password. Please try again."), Tone::Error),
        (Status::Pending, _) => (t!("Checking …"), Tone::Dim),
        (Status::Idle, true) => (t!("Caps Lock is on"), Tone::Warning),
        (Status::Idle, false) => (t!("Enter unlocks · Esc clears the field"), Tone::Dim),
    };
    let card = Card {
        user: scene.user,
        subline: scene.since,
        field: if scene.password_len == 0 {
            FieldText::Placeholder(t!("Password"))
        } else {
            FieldText::Dots(scene.password_len)
        },
        failed: scene.status == Status::Failed,
        line,
        tone,
    };
    niwoe_scene::paint_card(out, style, &layout, &card, cover);

    if !scene.layout.is_empty() {
        let parts = [(Symbol::Keyboard, scene.layout)];
        footer(out, style, Side::Left, &parts, cover);
    }
    let link = match scene.link {
        Some(niwoe_sysfs::Link::Wired) => (Symbol::NetworkWired, t!("Connected")),
        Some(niwoe_sysfs::Link::Wireless) => (Symbol::Network, t!("Connected")),
        None => (Symbol::Network, t!("Not connected")),
    };
    footer(
        out,
        style,
        Side::Right,
        &[link, (Symbol::Battery, scene.power)],
        cover,
    );
}

/// A glass pill in a bottom corner.
fn footer(out: &mut PixmapMut, style: &Style, side: Side, parts: &[(Symbol, &str)], cover: u8) {
    let pill = FooterPill {
        side,
        inset: 0.0,
        parts,
        state: PillState::Rest,
    };
    niwoe_scene::paint_footer_pill(out, style, &pill, cover);
}

#[cfg(test)]
mod tests {
    use super::*;
    use niwoe_tokens::{Color, LockScreen, Palette};

    fn style() -> Style {
        Style {
            palette: Palette::DARK.on_glass(),
            card_radius: 24.0,
            frame: Color::rgba(255, 255, 255, 26),
            light: false,
        }
    }

    fn scene(len: usize, status: Status, caps_lock: bool) -> Scene<'static> {
        Scene {
            time: "11:42",
            date: "Samstag, 19. Dezember",
            user: "eduard",
            since: "Gesperrt seit 11:30",
            password_len: len,
            status,
            caps_lock,
            layout: "Deutsch",
            link: Some(niwoe_sysfs::Link::Wired),
            power: "Netzbetrieb",
        }
    }

    fn picture(scene: &Scene) -> Pixmap {
        let mut bg = Pixmap::new(1280, 800).unwrap();
        bg.fill(tiny_skia::Color::from_rgba8(40, 50, 70, 255));
        let mut out = Pixmap::new(1280, 800).unwrap();
        paint(&mut out.as_mut(), &bg, &style(), scene, 220);
        out
    }

    #[test]
    fn every_state_draws_something_different() {
        let pictures = [
            picture(&scene(0, Status::Idle, false)),
            picture(&scene(3, Status::Idle, false)),
            picture(&scene(3, Status::Idle, true)),
            picture(&scene(0, Status::Failed, false)),
            picture(&scene(3, Status::Pending, false)),
        ];
        for (i, a) in pictures.iter().enumerate() {
            for b in &pictures[i + 1..] {
                assert_ne!(a.data(), b.data());
            }
        }
    }

    #[test]
    fn a_scaled_screen_shows_the_same_picture_with_more_pixels() {
        let one = picture(&scene(3, Status::Idle, false));
        for steps in [150, 180, 240] {
            let scale = niwoe_ui::Scale::from_steps(steps);
            let _scale = niwoe_ui::scale::enter(scale);
            let (w, h) = (scale.len(1280), scale.len(800));
            let mut bg = Pixmap::new(w, h).unwrap();
            bg.fill(tiny_skia::Color::from_rgba8(40, 50, 70, 255));
            let mut out = Pixmap::new(w, h).unwrap();
            let scene = scene(3, Status::Idle, false);
            paint(&mut out.as_mut(), &bg, &style(), &scene, 220);
            // The mean of coarse cells: text and shapes sit where they do
            // at 100 %.
            let mean = |p: &Pixmap, x: u32, y: u32, cell: u32| {
                let (w, h) = (p.width(), p.height());
                let (x0, x1) = (x * w / cell, (x + 1) * w / cell);
                let (y0, y1) = (y * h / cell, (y + 1) * h / cell);
                let sum: u64 = (y0..y1)
                    .flat_map(|y| (x0..x1).map(move |x| (x, y)))
                    .map(|(x, y)| u64::from(p.data()[((y * w + x) * 4 + 1) as usize]))
                    .sum();
                sum as f32 / ((x1 - x0) * (y1 - y0)) as f32
            };
            for y in 0..20 {
                for x in 0..20 {
                    let (a, b) = (mean(&one, x, y, 20), mean(&out, x, y, 20));
                    assert!((a - b).abs() < 6.0, "{steps} at {x},{y}: {a} {b}");
                }
            }
        }
    }

    #[test]
    fn the_power_label_names_the_source() {
        use niwoe_sysfs::{BatterySnapshot, ChargeState};
        assert_eq!(power_label(&BatterySnapshot::default()), "Netzbetrieb");
        let battery = |state| BatterySnapshot {
            present: true,
            capacity: 72,
            state,
            on_ac: false,
        };
        assert_eq!(power_label(&battery(ChargeState::Discharging)), "72 %");
        assert_eq!(power_label(&battery(ChargeState::Charging)), "72 % · lädt");
        assert_eq!(power_label(&battery(ChargeState::Full)), "72 % · voll");
    }

    #[test]
    fn a_long_password_does_not_widen_the_pill() {
        let t = LockScreen::DEFAULT;
        assert_eq!(
            picture(&scene(t.dot_max, Status::Idle, false)).data(),
            picture(&scene(t.dot_max + 10, Status::Idle, false)).data()
        );
    }
}
