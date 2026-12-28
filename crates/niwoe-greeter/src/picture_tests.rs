use super::*;
use crate::transition::Moment;
use niwoe_scene::{backdrop, FieldText, Tone};
use niwoe_tokens::Palette;

fn style(light: bool) -> Style {
    let theme = niwoe_config::ThemeConfig::default();
    let mut style = Style::from_theme(&theme);
    if light {
        style.palette = Palette::LIGHT.on_glass();
        style.light = true;
    } else {
        style.palette = Palette::DARK.on_glass();
    }
    style
}

fn wallpaper() -> backdrop::Source {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../themes/dark/assets/wallpaper.png"
    );
    backdrop::Source {
        path: Some(path.to_string()),
        ..backdrop::Source::default()
    }
}

fn card<'a>(field: FieldText<'a>, line: &'a str, tone: Tone) -> Card<'a> {
    Card {
        user: "eduard",
        field,
        failed: tone == Tone::Error,
        line,
        tone,
    }
}

fn content<'a>(card: Card<'a>, can_switch: bool) -> Content<'a> {
    Content {
        time: "11:42",
        date: "Sonntag, 20. Dezember",
        card,
        can_switch,
        layout: "Deutsch",
        session: None,
        armed: None,
        hover: None,
    }
}

struct Scene {
    bg: Pixmap,
    cover: u8,
    style: Style,
    marks: Marks,
}

fn scene(w: u32, h: u32, light: bool) -> Scene {
    let style = style(light);
    let mut bg = backdrop::render(&wallpaper(), w, h, &style.palette).unwrap();
    let layout = Layout::new(w, h);
    let (x, y, cw, ch) = layout.card;
    let cover = niwoe_tokens::glass_alpha(style.palette, backdrop::backdrop_in(&bg, x, y, cw, ch));
    niwoe_scene::bake_shadow(&mut bg, &layout, &style);
    let marks = Marks::new(&style, h);
    Scene {
        bg,
        cover,
        style,
        marks,
    }
}

fn login(s: &Scene, content: &Content) -> Pixmap {
    let mut out = Pixmap::new(s.bg.width(), s.bg.height()).unwrap();
    paint_login(
        &mut out.as_mut(),
        &s.bg,
        &s.style,
        &s.marks,
        Some(content),
        s.cover,
    );
    out
}

#[test]
fn the_boot_picture_is_the_dark_base_with_the_wordmark_in_the_middle() {
    let s = scene(320, 200, false);
    let mut out = Pixmap::new(320, 200).unwrap();
    paint_boot(&mut out.as_mut(), &s.marks);
    let base = Boot::DEFAULT.background();
    let corner = out.pixel(0, 0).unwrap();
    assert_eq!(
        (corner.red(), corner.green(), corner.blue()),
        (base.r, base.g, base.b)
    );
    let middle_row: Vec<u32> = (0..320)
        .filter(|&x| out.pixel(x, 100).unwrap().red() > 128)
        .collect();
    assert!(!middle_row.is_empty(), "the wordmark crosses the middle");
}

#[test]
fn the_move_starts_at_the_boot_picture_and_ends_at_the_login() {
    let s = scene(640, 400, false);
    let c = content(
        card(FieldText::Placeholder("Passwort"), "", Tone::Dim),
        false,
    );
    let mut layer = Pixmap::new(640, 400).unwrap();
    paint_content(&mut layer.as_mut(), &s.style, &c, s.cover);
    let mut first = Pixmap::new(640, 400).unwrap();
    paint_moment(
        &mut first.as_mut(),
        &s.bg,
        Some(&layer),
        &s.marks,
        Moment {
            travel: 0.0,
            content: 0.0,
        },
    );
    let mut boot = Pixmap::new(640, 400).unwrap();
    paint_boot(&mut boot.as_mut(), &s.marks);
    assert_eq!(first.data(), boot.data(), "no jump from the boot picture");
    let mut halfway = Pixmap::new(640, 400).unwrap();
    paint_moment(
        &mut halfway.as_mut(),
        &s.bg,
        Some(&layer),
        &s.marks,
        Moment {
            travel: 0.5,
            content: 0.2,
        },
    );
    assert_ne!(halfway.data(), boot.data());
}

#[test]
fn targets_sit_where_they_are_drawn() {
    let targets = targets(1366, 768, true, None, "Deutsch", Some("NIWOE"));
    let layout = Layout::new(1366, 768);
    let (bx, by, b) = layout.button();
    assert_eq!(
        target_at(&targets, (bx + b / 2.0) as f64, (by + b / 2.0) as f64),
        Some(Target::Submit)
    );
    let (_, _, _, _) = layout.card;
    assert_eq!(target_at(&targets, 5.0, 5.0), None);
    let power = targets[3].unwrap().1;
    let reboot = targets[4].unwrap().1;
    // "Neustart" left of "Ausschalten", both on the bottom edge.
    assert!(reboot.0 + reboot.2 < power.0);
    assert!(power.1 + power.3 < 768.0 && power.0 + power.2 < 1366.0);
    assert_eq!(
        target_at(&targets, (power.0 + 4.0) as f64, (power.1 + 4.0) as f64),
        Some(Target::Power(Power::PowerOff))
    );
    // The session beside the keyboard layout in the other corner.
    let session = targets[2].unwrap().1;
    assert!(session.0 > LockScreen::DEFAULT.footer_margin as f32 + 40.0);
    assert!(session.0 + session.2 < reboot.0);
    assert_eq!(
        target_at(&targets, (session.0 + 4.0) as f64, (session.1 + 4.0) as f64),
        Some(Target::Session)
    );
    assert!(targets_without_switch()[2].is_none());
    // One user: no switch button.
    assert!(targets_without_switch()[1].is_none());
}

fn targets_without_switch() -> Targets {
    targets(1280, 720, false, None, "Deutsch", None)
}

#[test]
fn switch_button_and_armed_pill_show() {
    let s = scene(1280, 720, false);
    let plain = content(
        card(FieldText::Placeholder("Passwort"), "", Tone::Dim),
        false,
    );
    let switch = content(
        card(FieldText::Placeholder("Passwort"), "", Tone::Dim),
        true,
    );
    let armed = Content {
        armed: Some(Power::Reboot),
        ..content(
            card(FieldText::Placeholder("Passwort"), "", Tone::Dim),
            false,
        )
    };
    let a = login(&s, &plain);
    assert_ne!(a.data(), login(&s, &switch).data());
    assert_ne!(a.data(), login(&s, &armed).data());
}

/// Writes the states as PNGs for a look by eye:
/// `NIWOE_GREETER_PNG_DIR=/tmp/x cargo test -p niwoe-greeter -- --ignored png`
#[test]
#[ignore]
fn png_states() {
    let Some(dir) = std::env::var_os("NIWOE_GREETER_PNG_DIR") else {
        return;
    };
    let dir = std::path::PathBuf::from(dir);
    std::fs::create_dir_all(&dir).unwrap();
    niwoe_scene::fonts::load("Inter 11");
    for (w, h) in [(1920, 1080), (1366, 768)] {
        for light in [false, true] {
            let mode = if light { "hell" } else { "dunkel" };
            let s = scene(w, h, light);
            let save = |name: &str, p: &Pixmap| {
                p.save_png(dir.join(format!("{w}x{h}-{mode}-{name}.png")))
                    .unwrap();
            };
            let mut boot = Pixmap::new(w, h).unwrap();
            paint_boot(&mut boot.as_mut(), &s.marks);
            save("0-boot", &boot);
            let ready = content(
                card(FieldText::Placeholder("Passwort"), "", Tone::Dim),
                true,
            );
            let mut layer = Pixmap::new(w, h).unwrap();
            paint_content(&mut layer.as_mut(), &s.style, &ready, s.cover);
            for (i, t) in [0.25f32, 0.5, 0.75].into_iter().enumerate() {
                let mut frame = Pixmap::new(w, h).unwrap();
                let e = Login::DEFAULT.easing;
                let from = Login::DEFAULT.content_from;
                let moment = Moment {
                    travel: e.at(t),
                    content: e.at(((t - from) / (1.0 - from)).max(0.0)),
                };
                paint_moment(&mut frame.as_mut(), &s.bg, Some(&layer), &s.marks, moment);
                save(&format!("1-move-{}", i + 1), &frame);
            }
            save("2-bereit", &login(&s, &ready));
            let typing = Content {
                hover: Some(Target::SwitchUser),
                ..content(
                    card(FieldText::Dots(7), "Feststelltaste ist an", Tone::Warning),
                    true,
                )
            };
            save("3-eingabe", &login(&s, &typing));
            let failed = Content {
                armed: Some(Power::PowerOff),
                ..content(
                    card(
                        FieldText::Placeholder("Passwort"),
                        "Falsches Passwort",
                        Tone::Error,
                    ),
                    false,
                )
            };
            save("4-fehler", &login(&s, &failed));
        }
    }
}
