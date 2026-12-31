use super::*;
use niwoe_config::ThemeManager;

fn theme(name: &str) -> ThemeConfig {
    let mut manager = ThemeManager::new();
    manager.set_theme(name).unwrap();
    manager.current().config.clone()
}

fn view(message: &[String], len: usize, status: Status) -> View<'_> {
    View {
        title: "Aktualisierungen installieren",
        subline: "mara",
        message,
        password_len: len,
        status,
        touch: false,
        wrong: "Falsches Passwort",
        confirm: false,
        blurred: false,
    }
}

/// BGRA pixel at `(x, y)`.
fn px(buf: &[u8], w: u32, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * w + x) * 4) as usize;
    [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]
}

#[test]
fn the_card_grows_with_the_message() {
    let (w0, h0) = card_size(0);
    let (w1, h1) = card_size(1);
    let (w2, h2) = card_size(2);
    assert_eq!(w0, AuthDialog::DEFAULT.card_width as u32);
    assert!(w0 == w1 && w1 == w2);
    assert!(h0 < h1 && h1 < h2);
    let (sw, sh) = surface_size(2);
    assert_eq!(
        (sw, sh),
        (w2 + 2 * SHADOW_PAD as u32, h2 + 2 * SHADOW_PAD as u32)
    );
}

#[test]
fn a_long_message_is_cut_after_three_lines() {
    let lines = message_lines(&[
        "Zum Installieren von Aktualisierungen ist ein Passwort nötig. ".repeat(20),
    ]);
    assert_eq!(lines.len(), AuthDialog::DEFAULT.message_max_lines);
    assert!(lines.last().unwrap().ends_with('…'));
    for line in &lines[..lines.len() - 1] {
        assert!(
            measure_text(AuthDialog::DEFAULT.message_size, line).total_advance <= content_width()
        );
    }
}

#[test]
fn the_card_covers_fully_on_a_clear_surface_in_both_modes() {
    let message = message_lines(&[
        "Zum Installieren von Aktualisierungen ist das Passwort eines Administrators nötig.",
    ]);
    for name in ["dark", "light"] {
        let theme = theme(name);
        let (w, h) = surface_size(message.len());
        let mut buf = vec![0u8; (w * h * 4) as usize];
        render(&mut buf, w, h, &theme, &view(&message, 5, Status::Idle));
        // Outside the card and its shadow: nothing.
        assert_eq!(px(&buf, w, 0, 0)[3], 0, "{name}");
        // Just below the card: the shadow, partly transparent.
        let below = px(&buf, w, w / 2, h - SHADOW_PAD as u32 + 8);
        assert!(below[3] > 0 && below[3] < 255, "{name}: {below:?}");
        // Inside: fully covered, nothing behind shows through.
        let inside = px(&buf, w, SHADOW_PAD as u32 + 4, h / 2);
        assert_eq!(inside[3], u8::MAX, "{name}: {inside:?}");
    }
}

#[test]
fn a_failed_try_turns_the_pill_frame_into_the_error_colour() {
    let theme = theme("dark");
    let message = message_lines(&["x"]);
    let (w, h) = surface_size(message.len());
    let mut idle = vec![0u8; (w * h * 4) as usize];
    let mut failed = idle.clone();
    render(&mut idle, w, h, &theme, &view(&message, 0, Status::Idle));
    render(
        &mut failed,
        w,
        h,
        &theme,
        &view(&message, 0, Status::Failed),
    );
    assert_ne!(idle, failed);
}

/// `NIWOE_POLKIT_PREVIEW=folder` writes the dialog in both modes and its
/// states over a plain background of the mode, for the comparison with the
/// lock card.
#[test]
fn preview_png() {
    let Ok(out) = std::env::var("NIWOE_POLKIT_PREVIEW") else {
        return;
    };
    niwoe_scene::fonts::load("Inter 11");
    let cases = [
        (
            "installieren-1",
            "org.niwoe.packages.install",
            "Zum Installieren von gnome-mines ist das Passwort eines Administrators nötig.",
        ),
        (
            "installieren-3",
            "org.niwoe.packages.install",
            "Zum Installieren von gimp, inkscape, gnome-mines ist das Passwort eines \
             Administrators nötig.",
        ),
        (
            "entfernen",
            "org.niwoe.packages.remove",
            "Zum Entfernen von gnome-mines samt allem, was nur dafür gebraucht wurde, ist das \
             Passwort eines Administrators nötig.",
        ),
        ("aktualisieren", "org.niwoe.packages.update", ""),
        (
            "fremd-pkexec",
            "org.freedesktop.policykit.exec",
            "Authentication is needed to run `/usr/bin/true' as the super user",
        ),
    ];
    for name in ["dark", "light"] {
        let theme = theme(name);
        for (state, action, message) in cases {
            let wording = crate::wording::describe(action, message, crate::wording::catalog_name);
            let (title, message) = heading(&wording.title, &wording.paragraphs);
            let (len, status) = if state == "entfernen" {
                (0, Status::Failed)
            } else {
                (3, Status::Idle)
            };
            let view = View {
                title: &title,
                message: &message,
                ..view(&message, len, status)
            };
            let (w, h) = surface_size(message.len());
            let mut buf = vec![0u8; (w * h * 4) as usize];
            render(&mut buf, w, h, &theme, &view);
            let bg = theme.colors.background;
            let mut pic = tiny_skia::Pixmap::new(w, h).unwrap();
            for (dst, src) in pic.data_mut().chunks_mut(4).zip(buf.chunks(4)) {
                let a = src[3] as u32;
                // Premultiplied BGRA over the opaque background.
                dst[0] = (src[2] as u32 + bg.r as u32 * (255 - a) / 255) as u8;
                dst[1] = (src[1] as u32 + bg.g as u32 * (255 - a) / 255) as u8;
                dst[2] = (src[0] as u32 + bg.b as u32 * (255 - a) / 255) as u8;
                dst[3] = 255;
            }
            pic.save_png(format!("{out}/polkit-{name}-{state}.png"))
                .unwrap();
        }
    }
}

#[test]
fn the_field_ends_above_the_cards_padding_for_every_message() {
    for lines in 0..4 {
        let (_, top, _, h) = field(lines);
        let bottom = card_size(lines).1 as f32 + SHADOW_PAD as f32;
        assert_eq!(top + h, bottom - LockScreen::DEFAULT.card_padding as f32);
        let (bx, by, size) = niwoe_scene::pill_button(field(lines));
        let middle = (f64::from(bx + size / 2.0), f64::from(by + size / 2.0));
        let on = |dx: f64| niwoe_scene::on_button((bx, by, size), middle.0 + dx, middle.1);
        assert!(on(0.0) && on(17.0) && !on(-19.0));
    }
}

#[test]
fn nothing_that_is_confirmed_lies_outside_the_card() {
    let long = format!("Install {}", "sehrlangername".repeat(5));
    let (title, lines) = heading(&long, &[]);
    assert_ne!(title, long);
    assert_eq!(lines.concat().replace("Install", "Install "), long);
    let (title, lines) = heading("Install updates", &[]);
    assert_eq!((title.as_str(), lines.len()), ("Install updates", 0));
    let size = AuthDialog::DEFAULT.message_size;
    for text in ["w".repeat(4000), "wort ".repeat(900), "a ä".repeat(700)] {
        let lines = message_lines(&[text]);
        assert_eq!(lines.len(), AuthDialog::DEFAULT.message_max_lines);
        assert!(lines.last().unwrap().ends_with(" …"));
        for line in lines {
            assert!(measure_text(size, &line).total_advance <= content_width());
        }
    }
}
