//! Measurements use sRGB relative luminance after alpha compositing.
use niwoe_tokens::{Color, Interaction, Look, Palette};

fn luminance(c: Color) -> f64 {
    let linear = |v: u8| {
        let s = v as f64 / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b)
}
fn ratio(a: Color, b: Color) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}
fn composite(fg: Color, bg: Color) -> Color {
    composite_alpha(fg, bg, niwoe_tokens::chrome::SURFACE_ALPHA)
}
fn composite_alpha(fg: Color, bg: Color, alpha: u8) -> Color {
    let a = alpha as f64 / 255.0;
    let blend = |x: u8, y: u8| (x as f64 * a + y as f64 * (1.0 - a)).round() as u8;
    Color::rgb(blend(fg.r, bg.r), blend(fg.g, bg.g), blend(fg.b, bg.b))
}

#[test]
fn panel_glass_text_and_active_border_survive_extreme_backdrops() {
    let panel = niwoe_tokens::Panel::DEFAULT;
    for p in Look::all().map(Look::palette) {
        for wallpaper in [Color::rgb(0, 0, 0), Color::rgb(255, 255, 255)] {
            // Popup shader tint followed by the pane's alpha blend.
            let base = composite(composite(p.surface_alt, wallpaper), wallpaper);
            for overlay in [
                Color::rgba(0, 0, 0, 0),
                Color::rgba(
                    p.surface_alt.r,
                    p.surface_alt.g,
                    p.surface_alt.b,
                    panel.hover_alpha,
                ),
                Color::rgba(
                    p.surface_alt.r,
                    p.surface_alt.g,
                    p.surface_alt.b,
                    panel.pressed_alpha,
                ),
            ] {
                let control = composite_alpha(overlay, base, overlay.a);
                let active = composite_alpha(p.accent, control, panel.active_alpha);
                assert!(ratio(p.text, control) >= 4.5);
                assert!(ratio(p.text, active) >= 4.5);
                assert!(
                    ratio(p.accent, active) >= 3.0,
                    "active border contrast: {}",
                    ratio(p.accent, active)
                );
            }
        }
    }
}

#[test]
fn composed_text_status_controls_and_focus_meet_contrast_targets() {
    let mut failures = Vec::new();
    for (name, p) in Look::all().map(|look| (look.name(), look.palette())) {
        for (role, fg, target) in [
            ("primary", p.text, 4.5),
            ("secondary", p.text_dim, 4.5),
            ("disabled", p.text_disabled(), 4.5),
            ("success", p.success, 4.5),
            ("warning", p.warning, 4.5),
            ("error", p.error, 4.5),
            ("control", p.border_control(), 3.0),
            ("focus", p.border_focus(), 3.0),
        ] {
            let mut minimum = f64::MAX;
            for surface in [p.background, p.surface, p.surface_alt] {
                for bg in [
                    surface,
                    Interaction::DEFAULT.hover(surface),
                    Interaction::DEFAULT.pressed(surface),
                ] {
                    for wallpaper in [Color::rgb(0, 0, 0), Color::rgb(255, 255, 255)] {
                        minimum = minimum.min(ratio(fg, composite(bg, wallpaper)));
                    }
                }
            }
            println!("{name},{role},{minimum:.3},{target}");
            if minimum < target {
                failures.push(format!("{name}/{role}: {minimum:.3} < {target}"));
            }
        }
        for accent in [
            p.accent,
            Interaction::DEFAULT.hover(p.accent),
            Interaction::DEFAULT.pressed(p.accent),
        ] {
            let value = ratio(niwoe_tokens::contrast_text(accent), accent);
            println!("{name},on_accent,{value:.3},4.5");
            assert!(value >= 4.5);
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn muted_text_stays_readable_on_glass_over_any_blurred_wallpaper() {
    // Every pair of darkest/brightest grey levels, in steps of 15.
    let levels: Vec<u8> = (0..=255).step_by(15).collect();
    for p in Look::all().map(Look::palette) {
        for &darkest in &levels {
            for &brightest in levels.iter().filter(|&&b| b >= darkest) {
                let alpha = niwoe_tokens::glass_alpha(
                    p,
                    niwoe_tokens::Backdrop::Blurred { darkest, brightest },
                );
                for grey in [darkest, brightest] {
                    let behind = composite_alpha(p.surface, Color::rgb(grey, grey, grey), alpha);
                    assert!(
                        ratio(p.text_dim, behind) >= 4.5,
                        "{darkest}..{brightest}: alpha {alpha}, grey {grey}"
                    );
                }
            }
        }
    }
}

#[test]
fn key_caps_stay_readable_on_glass_rows_and_settings_cards() {
    let cap = niwoe_tokens::Keycap::DEFAULT;
    let hub = niwoe_tokens::Hub::DEFAULT;
    let levels: Vec<u8> = (0..=255).step_by(15).collect();
    let tint = |p: Palette, alpha: u8, under: Color| composite_alpha(p.text, under, alpha);
    for p in Look::all().map(Look::palette) {
        let mut surfaces = vec![p.surface_alt];
        for &darkest in &levels {
            for &brightest in levels.iter().filter(|&&b| b >= darkest) {
                let alpha = niwoe_tokens::glass_alpha(
                    p,
                    niwoe_tokens::Backdrop::Blurred { darkest, brightest },
                );
                for grey in [darkest, brightest] {
                    surfaces.push(composite_alpha(
                        p.surface,
                        Color::rgb(grey, grey, grey),
                        alpha,
                    ));
                }
            }
        }
        for surface in surfaces {
            // A cap on the surface, on a selected result row, and that row
            // under the pointer.
            for under in [
                surface,
                tint(p, hub.selected_alpha, surface),
                tint(p, hub.fill_alpha, tint(p, hub.selected_alpha, surface)),
            ] {
                let face = tint(p, cap.fill_alpha, under);
                assert!(ratio(p.text, face) >= 4.5, "{}", ratio(p.text, face));
            }
        }
    }
}

#[test]
fn high_contrast_reaches_seven_to_one_and_closes_the_glass() {
    for (name, normal, p) in [
        ("dark", Palette::DARK, Palette::DARK_CONTRAST),
        ("light", Palette::LIGHT, Palette::LIGHT_CONTRAST),
    ] {
        assert_eq!(normal.high_contrast(), p);
        assert_eq!(p.is_light(), normal.is_light());
        assert!(p.is_high_contrast() && p.on_glass().is_high_contrast());
        assert!(!normal.is_high_contrast() && !normal.on_glass().is_high_contrast());
        let bright = niwoe_tokens::Backdrop::Blurred {
            darkest: 0,
            brightest: 255,
        };
        assert_eq!(niwoe_tokens::glass_alpha(p, bright), u8::MAX);
        for surface in [p.background, p.surface, p.surface_alt] {
            for bg in [
                surface,
                Interaction::DEFAULT.hover(surface),
                Interaction::DEFAULT.pressed(surface),
            ] {
                for (role, fg, target) in [
                    ("text", p.text, 7.0),
                    ("muted", p.text_dim, 7.0),
                    ("accent", p.accent, 7.0),
                    ("error", p.error, 7.0),
                    ("warning", p.warning, 7.0),
                    ("success", p.success, 7.0),
                    ("outline", p.border, 4.5),
                ] {
                    let got = ratio(fg, bg);
                    assert!(got >= target, "{name} {role}: {got:.2} on {}", bg.to_hex());
                }
            }
        }
        assert!(ratio(p.on_accent(), p.accent) >= 7.0, "{name} on accent");
    }
}
