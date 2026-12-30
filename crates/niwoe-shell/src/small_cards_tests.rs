//! The shell's small cards (sound, a tray icon's menu, the desktop's menu,
//! the question for a Wi-Fi password) are the same glass.
//! `NIWOE_CARDS_PREVIEW=<folder>` writes them as pictures.

use std::cell::RefCell;

use niwoe_config::{ThemeConfig, ThemeSurface};
use niwoe_tokens::Palette;

use crate::audio::{AudioServiceState, AudioSnapshot};
use crate::context_menu::{self, DesktopContextMenuState};
use crate::status_notifier::DbusMenuEntry;
use crate::{Painter, TextRenderer};

fn font() -> RefCell<Option<TextRenderer>> {
    RefCell::new(TextRenderer::new(crate::SHELL_FONT_PX))
}

fn painted(size: (u32, u32), draw: impl FnOnce(&mut Painter<'_>)) -> Vec<u8> {
    let mut canvas = vec![0; (size.0 * size.1 * 4) as usize];
    draw(&mut Painter::new(&mut canvas, size.0 as i32, size.1 as i32));
    canvas
}

fn cards(theme: &ThemeConfig) -> Vec<(&'static str, (u32, u32), Vec<u8>)> {
    let font = font();
    let mut out = Vec::new();

    let snapshot = AudioSnapshot {
        service: AudioServiceState::Running,
        default_output: None,
        default_input: None,
        mic_test: Default::default(),
        outputs: Vec::new(),
        inputs: Vec::new(),
        listening: Vec::new(),
    };
    let size = (crate::AUDIO_POPUP_WIDTH, crate::AUDIO_POPUP_HEIGHT);
    let sound = painted(size, |painter| {
        crate::audio_popup::draw_audio_popup(painter, &font, theme, &snapshot);
    });
    out.push(("ton", size, sound));

    let entry = |id: i32, label: &str, separator: bool| DbusMenuEntry {
        id,
        label: label.to_string(),
        enabled: id != 2,
        separator,
        depth: 0,
    };
    let entries = [
        entry(1, "Öffnen", false),
        entry(2, "Nicht da", false),
        entry(3, "", true),
        entry(4, "Beenden", false),
    ];
    let height = crate::status_notifier_popup::menu_height(entries.len());
    let size = (crate::status_notifier_popup::SNI_MENU_WIDTH, height);
    let tray = painted(size, |painter| {
        crate::status_notifier_popup::draw_status_notifier_menu(
            painter,
            &font,
            theme,
            "Programm",
            &entries,
            Some(1),
            height,
        );
    });
    out.push(("tray", size, tray));

    let items = context_menu::desktop_item_list();
    let size = (
        context_menu::total_menu_width(true) as u32,
        context_menu::surface_height(items.len(), true) as u32,
    );
    let state = DesktopContextMenuState {
        x: 0,
        y: 0,
        hover_idx: None,
        submenu_open: true,
        submenu_hover_idx: Some(1),
    };
    let mut desktop = vec![0; (size.0 * size.1 * 4) as usize];
    context_menu::draw_desktop_overlay(&mut desktop, size.0, size.1, &state, &items, theme);
    out.push(("schreibtisch", size, desktop));

    let size = (
        crate::wifi_password_modal::MODAL_WIDTH as u32,
        crate::wifi_password_modal::MODAL_HEIGHT as u32,
    );
    let mut wifi = vec![0; (size.0 * size.1 * 4) as usize];
    let hover = Some(crate::wifi_password_modal::ModalButton::Cancel);
    crate::wifi_password_modal::draw_wifi_password_modal(
        &mut wifi, size.0, size.1, "Zuhause", 9, hover, theme,
    );
    out.push(("wlan", size, wifi));
    out
}

#[test]
fn every_small_card_is_the_same_glass() {
    let dir = std::env::var_os("NIWOE_CARDS_PREVIEW").map(std::path::PathBuf::from);
    for (mode, palette) in [("dark", Palette::DARK), ("light", Palette::LIGHT)] {
        let theme = ThemeConfig {
            colors: palette.into(),
            ..ThemeConfig::default()
        };
        let tint = theme.glass_tint_color();
        let cover = theme
            .decorations
            .shell_surface_fill_alpha(ThemeSurface::Popup);
        for (name, (width, height), bgra) in cards(&theme) {
            let at = |x: u32, y: u32| {
                let i = ((y * width + x) * 4) as usize;
                [bgra[i + 2], bgra[i + 1], bgra[i], bgra[i + 3]]
            };
            assert_eq!(at(0, 0)[3], 0, "{name}: the corner is round");
            // Under the upper edge, beside every text.
            let got = at(width / 4, 4);
            let over = |c: u8| (f32::from(c) * f32::from(cover) / 255.0).round() as i32;
            for (got, want) in
                got.into_iter()
                    .zip([over(tint.r), over(tint.g), over(tint.b), i32::from(cover)])
            {
                assert!(
                    (i32::from(got) - want).abs() <= 1,
                    "{name} {mode}: {got} {want}"
                );
            }
            if let Some(dir) = &dir {
                let mut rgba = Vec::with_capacity(bgra.len());
                for y in 0..height {
                    (0..width).for_each(|x| rgba.extend(at(x, y)));
                }
                let size = tiny_skia::IntSize::from_wh(width, height).unwrap();
                let picture = tiny_skia::Pixmap::from_vec(rgba, size).unwrap();
                picture
                    .save_png(dir.join(format!("{name}-{mode}.png")))
                    .unwrap();
            }
        }
    }
}
