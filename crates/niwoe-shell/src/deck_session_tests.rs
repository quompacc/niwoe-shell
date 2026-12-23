//! The session menu: five actions, their labels,
//! the confirmation, the restart note and the card's height.
use super::*;
use crate::restart_required::RestartNeed;
use crate::settings_view::SESSION_ACTIONS;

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

/// Draws the session menu at its own height, as the shell does; returns the
/// canvas.
fn draw_menu(
    theme: &ThemeConfig,
    armed: Option<&str>,
    can_suspend: bool,
    restart: Option<&RestartNeed>,
) -> Vec<u8> {
    draw_card(theme, true, armed, can_suspend, restart)
}

fn draw_card(
    theme: &ThemeConfig,
    session: bool,
    armed: Option<&str>,
    can_suspend: bool,
    restart: Option<&RestartNeed>,
) -> Vec<u8> {
    let q = QuickSettings::DEFAULT;
    let font = RefCell::new(TextRenderer::new(
        niwoe_tokens::Typography::DEFAULT.body_size.into(),
    ));
    let audio = AudioSnapshot::unavailable();
    let bluetooth = crate::bluetooth::BluetoothSnapshot {
        adapter_present: true,
        powered: true,
        ..Default::default()
    };
    let network = NetworkState::Connected {
        kind: ConnectionKind::Wifi { signal: Some(80) },
        connection_name: "Zuhause".into(),
    };
    let state = || QuickSettingsState {
        session,
        network: &network,
        audio: &audio,
        bluetooth: &bluetooth,
        bluetooth_pending: false,
        volume_preview: None,
        audio_status: crate::deck_mutation::Status::Idle,
        power_status: crate::deck_mutation::Status::Idle,
        power_profile: Some(PowerProfile::Standard),
        workspace_name: "Arbeitsbereich 1",
        armed,
        can_suspend,
        restart,
    };
    let height = card_height(&state()) as i32;
    let mut canvas = vec![0; (q.width * height * 4) as usize];
    draw(
        &mut Painter::new(&mut canvas, q.width, height),
        &font,
        theme,
        state(),
    );
    canvas
}

fn slot(id: &str) -> Rect {
    deck_session::target(id).unwrap().1.with(Cell::get)
}

#[test]
fn each_action_has_its_own_hit_and_a_power_widget_action() {
    let mut hits = Vec::new();
    for (id, _, _) in SESSION_ACTIONS {
        let (hit, _) = deck_session::target(id).unwrap();
        assert!(!hits.contains(&hit));
        hits.push(hit);
        assert!(matches!(
            crate::widget_action::action_for_id(id),
            Some(
                crate::widget_action::WidgetAction::PowerLock
                    | crate::widget_action::WidgetAction::PowerSleep
                    | crate::widget_action::WidgetAction::PowerLogout
                    | crate::widget_action::WidgetAction::PowerRestart
                    | crate::widget_action::WidgetAction::PowerOff
            )
        ));
    }
}

#[test]
fn the_action_chosen_once_asks_for_confirmation_except_lock() {
    for (id, label, _) in SESSION_ACTIONS {
        let label = niwoe_i18n::tr(label);
        assert_eq!(deck_session::tile_label(id, label, None), label);
        assert_eq!(
            deck_session::tile_label(id, label, Some("power-other")),
            label
        );
        let armed = deck_session::tile_label(id, label, Some(id));
        if id == "power-lock" {
            assert_eq!(armed, label);
        } else {
            assert_eq!(armed, "Bestätigen");
        }
    }
}

#[test]
fn five_actions_fit_their_tiles_and_the_card_fits_its_content_in_both_modes() {
    let q = QuickSettings::DEFAULT;
    let need = RestartNeed { reason: None };
    for p in [niwoe_tokens::Palette::DARK, niwoe_tokens::Palette::LIGHT] {
        let theme = theme(p);
        for (armed, can_suspend, restart) in [
            (None, true, None),
            (None, false, None),
            (None, true, Some(&need)),
            (Some("power-restart"), true, Some(&need)),
            (Some("power-sleep"), true, None),
        ] {
            reset_keyboard_focus();
            let canvas = draw_menu(&theme, armed, can_suspend, restart);
            let height = canvas.len() as i32 / 4 / q.width;
            let mut bottom = 0;
            let mut top = i32::MAX;
            for (id, label, _) in SESSION_ACTIONS {
                let label = niwoe_i18n::tr(label);
                let cell = slot(id);
                if id == "power-sleep" && !can_suspend {
                    assert_eq!(cell.w, 0, "sleep is left out");
                    continue;
                }
                assert_eq!(cell.h, q.session_height);
                // The longest labels ("Bereitschaft", "Ausschalten") and
                // "Bestätigen" fit with the tile's padding on both sides.
                for text in [label, "Bestätigen"] {
                    assert!(
                        measure_text(text, CAPTION).0 + 2 * q.tile_padding <= cell.w,
                        "{text} is cut in a {} px tile",
                        cell.w
                    );
                }
                assert!(cell.x >= q.padding && cell.x + cell.w <= q.width - q.padding);
                bottom = bottom.max(cell.y + cell.h);
                top = top.min(cell.y);
            }
            // As high as its content: the heading, the tiles, the note when
            // shown, the padding.
            assert_eq!(top, q.padding + q.label_height + q.label_gap);
            let note = if restart.is_some() {
                q.note_height()
            } else {
                0
            };
            assert_eq!(bottom + note + q.padding, height);
            // Each row is filled evenly to the edge.
            let first = slot("power-lock");
            let last = slot("power-logout");
            assert_eq!(last.x + last.w, q.width - q.padding);
            assert_eq!(
                slot("power-off").x + slot("power-off").w,
                q.width - q.padding
            );
            assert_eq!(first.y, last.y);
            assert_eq!(
                slot("power-restart").y,
                first.y + q.session_height + q.tile_gap
            );
        }
    }
    reset_keyboard_focus();
}

#[test]
fn the_session_menu_has_only_its_actions_in_reading_order() {
    let theme = ThemeConfig::default();
    for can_suspend in [true, false] {
        reset_keyboard_focus();
        draw_menu(&theme, None, can_suspend, None);
        let targets = focus_targets();
        let expected: Vec<_> = SESSION_ACTIONS
            .iter()
            .filter(|(id, _, _)| can_suspend || *id != "power-sleep")
            .map(|(id, _, _)| deck_session::target(id).unwrap().0)
            .collect();
        let found: Vec<_> = targets.iter().map(|(_, hit)| *hit).collect();
        assert_eq!(found, expected);
        let q = QuickSettings::DEFAULT;
        for (rect, action) in &targets {
            assert_eq!(
                hit_test(
                    q.width as u32,
                    q.height as u32,
                    f64::from(rect.x + rect.w / 2),
                    f64::from(rect.y + rect.h / 2)
                ),
                Some(*action)
            );
        }
        assert_eq!(
            targets
                .iter()
                .any(|(_, hit)| *hit == QuickSettingsHit::Sleep),
            can_suspend
        );
    }
    reset_keyboard_focus();
}

#[test]
fn a_pending_restart_marks_its_tile_and_adds_the_note() {
    let q = QuickSettings::DEFAULT;
    let theme = ThemeConfig::default();
    let plain = draw_menu(&theme, None, true, None);
    let need = RestartNeed { reason: None };
    let marked = draw_menu(&theme, None, true, Some(&need));
    assert_eq!(
        marked.len() - plain.len(),
        (q.note_height() * q.width * 4) as usize
    );
    // The note's line has ink: it differs from the empty padding below.
    let height = marked.len() as i32 / 4 / q.width;
    let line = slot("power-off");
    let note_top = line.y + line.h + q.label_gap;
    let px = |y: i32, x: i32| {
        let at = ((y * q.width + x) * 4) as usize;
        &marked[at..at + 4]
    };
    let empty = height - q.padding / 2;
    assert!((note_top..note_top + q.label_height)
        .any(|y| (q.padding..q.width - q.padding).any(|x| px(y, x) != px(empty, x))));
    // The restart tile itself changes (accent frame and symbol), the
    // power-off tile beside it does not.
    let tile_differs = |r: Rect| {
        (r.y..r.y + r.h).any(|y| {
            let span = ((y * q.width + r.x) * 4) as usize..((y * q.width + r.x + r.w) * 4) as usize;
            plain[span.clone()] != marked[span]
        })
    };
    assert!(tile_differs(slot("power-restart")));
    assert!(!tile_differs(slot("power-off")));
    reset_keyboard_focus();
}

/// The network and sound button and the power button each show their own.
#[test]
fn the_two_menus_share_nothing() {
    let theme = ThemeConfig::default();
    reset_keyboard_focus();
    draw_card(&theme, false, None, true, None);
    let status: Vec<_> = focus_targets().into_iter().map(|(_, hit)| hit).collect();
    draw_card(&theme, true, None, true, None);
    let session: Vec<_> = focus_targets().into_iter().map(|(_, hit)| hit).collect();
    assert!(status.contains(&QuickSettingsHit::Network));
    assert_eq!(session.len(), SESSION_ACTIONS.len());
    assert!(!status.iter().any(|hit| session.contains(hit)));
}

/// `NIWOE_STATUSMENU_PREVIEW=<dir>` writes the session menu (and once the
/// status menu) in both modes: normal, restart pending, restart chosen once, without sleep.
#[test]
fn status_menu_previews() {
    let Ok(dir) = std::env::var("NIWOE_STATUSMENU_PREVIEW") else {
        return;
    };
    let need = RestartNeed { reason: None };
    for (mode, p) in [
        ("dunkel", niwoe_tokens::Palette::DARK),
        ("hell", niwoe_tokens::Palette::LIGHT),
    ] {
        let theme = theme(p);
        for (name, armed, can_suspend, restart) in [
            ("normal", None, true, None),
            ("neustart-noetig", None, true, Some(&need)),
            ("bestaetigen", Some("power-restart"), true, Some(&need)),
            ("ohne-bereitschaft", None, false, None),
        ] {
            reset_keyboard_focus();
            let canvas = draw_menu(&theme, armed, can_suspend, restart);
            super::tests::save_preview(canvas, &theme, &format!("{dir}/{name}-{mode}.png"));
        }
        let canvas = draw_card(&theme, false, None, true, None);
        super::tests::save_preview(canvas, &theme, &format!("{dir}/status-{mode}.png"));
    }
    reset_keyboard_focus();
}

#[test]
fn power_off_warns_in_the_error_colour_readable_in_both_modes() {
    use niwoe_tokens::{chrome::SURFACE_ALPHA, contrast_ratio, glass::composite, Hub, Palette};
    for p in [Palette::DARK, Palette::LIGHT] {
        let config = theme(p);
        let ink = Ink::new(
            &crate::ui::tokens::glass_theme_from_config(&config),
            &config,
        );
        let p = p.on_glass();
        assert_eq!(
            deck_session::symbol_color("power-off", false, &ink),
            ink.error
        );
        assert_eq!(
            deck_session::symbol_color("power-restart", true, &ink),
            ink.accent
        );
        for id in ["power-lock", "power-sleep", "power-logout", "power-restart"] {
            assert_eq!(deck_session::symbol_color(id, false, &ink), ink.text);
        }
        // The symbol on its tile over the darkest and the brightest
        // wallpaper: at least 3:1 like any meaningful graphic.
        for wallpaper in [
            niwoe_tokens::Color::rgb(0, 0, 0),
            niwoe_tokens::Color::rgb(255, 255, 255),
        ] {
            let glass = composite(p.surface, wallpaper, SURFACE_ALPHA);
            let tile = composite(p.text, glass, Hub::DEFAULT.fill_alpha);
            let value = contrast_ratio(p.error, tile);
            assert!(value >= 3.0, "error on tile {value}");
        }
    }
}
