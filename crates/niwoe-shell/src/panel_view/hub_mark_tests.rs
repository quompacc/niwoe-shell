//! The brand's mark "OE" on the hub button (DESIGN.md, "Marke").
use super::tests::{zone, DEFAULT_MODULES};
use super::*;
use niwoe_config::ThemeConfig;
use niwoe_tokens::Palette;

fn theme(p: Palette) -> ThemeConfig {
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

/// The bar `width` wide in `theme`, the Hub `open` or not, every control
/// in `state`: the premultiplied BGRA canvas and the click zones.
fn bar(
    theme: &ThemeConfig,
    width: u32,
    open: bool,
    state: WidgetState,
) -> (Vec<u8>, Vec<ClickZone>) {
    let height = PANEL_SURFACE_HEIGHT;
    let mut canvas = vec![0u8; (width * height * 4) as usize];
    let icon_cache = IconCache::new();
    let audio = AudioSnapshot::unavailable();
    let workspaces: Vec<_> = (1..=3)
        .map(|workspace| crate::wayland::WorkspaceEntry {
            workspace,
            name: workspace.to_string(),
            icon: None,
        })
        .collect();
    let mut counts = [0; niwoe_config::MAX_WORKSPACES];
    counts[0] = 1;
    let mut clicks = Vec::new();
    draw_panel_ui(
        &mut canvas,
        height,
        PanelInputs {
            width,
            window_entries: &[],
            network_state: &NetworkState::Disconnected,
            audio_snapshot: &audio,
            status_notifier_items: &[],
            battery: &niwoe_sysfs::BatterySnapshot::default(),
            active_workspace: 1,
            workspaces: &workspaces,
            window_counts: &counts,
            clock: "18:33  Mo. 21. Dez.",
            icon_cache: &icon_cache,
            screenshot_icon: None,
            modules: &DEFAULT_MODULES,
            unread: 0,
            dnd: false,
            restart_pending: false,
            open: OpenButtons {
                hub: open,
                ..OpenButtons::default()
            },
            tasks: &[],
        },
        theme,
        &|_| state,
        &mut clicks,
    );
    (canvas, clicks)
}

/// Whether some pixel of the hub button is fully covered in `color`
/// (canvas BGRA, opaque ink is unaffected by premultiplication).
fn shows(canvas: &[u8], zones: &[ClickZone], width: u32, color: Color) -> bool {
    let r = zone(zones, "panel-launcher").rect;
    (r.y..r.y + r.h).any(|y| {
        (r.x..r.x + r.w).any(|x| {
            let i = ((y * width as i32 + x) * 4) as usize;
            canvas[i..i + 4] == [color.b, color.g, color.r, 255]
        })
    })
}

#[test]
fn the_hub_button_shows_the_mark_in_the_brand_colours_of_the_mode() {
    for p in [Palette::DARK, Palette::LIGHT] {
        let colors = BrandColors::for_palette(p);
        let (canvas, zones) = bar(&theme(p), 1280, false, WidgetState::Idle);
        for color in [colors.ink, colors.ring, colors.top] {
            assert!(shows(&canvas, &zones, 1280, color), "{color:?}");
        }
        // On the accent cushion, while the Hub is open: all in the letters'
        // colour, no green.
        let (canvas, zones) = bar(&theme(p), 1280, true, WidgetState::Idle);
        assert!(shows(&canvas, &zones, 1280, colors.ink));
        assert!(!shows(&canvas, &zones, 1280, colors.top));
        assert!(!shows(&canvas, &zones, 1280, colors.ring));
    }
}

/// `NIWOE_BAR_PREVIEW=<dir>` writes the bar (1920 wide, transparent
/// outside the islands) in both modes at rest, under the pointer and with
/// the Hub open, and the mark alone at 100 % and 200 % (the view box 24
/// and 48 pixels wide).
#[test]
fn bar_previews() {
    let Ok(dir) = std::env::var("NIWOE_BAR_PREVIEW") else {
        return;
    };
    let save = |mut canvas: Vec<u8>, w: u32, h: u32, name: &str| {
        for pixel in canvas.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
        Pixmap::from_vec(canvas, tiny_skia::IntSize::from_wh(w, h).unwrap())
            .unwrap()
            .save_png(format!("{dir}/{name}.png"))
            .unwrap();
    };
    for (mode, p) in [("dunkel", Palette::DARK), ("hell", Palette::LIGHT)] {
        for (state_name, open, state) in [
            ("ruhe", false, WidgetState::Idle),
            ("zeiger", false, WidgetState::Hovered),
            ("offen", true, WidgetState::Idle),
        ] {
            let (canvas, _) = bar(&theme(p), 1920, open, state);
            save(
                canvas,
                1920,
                PANEL_SURFACE_HEIGHT,
                &format!("leiste-{mode}-{state_name}"),
            );
        }
        for scale in [1u32, 2] {
            let size = PanelTokens::DEFAULT.hub_symbol_size as u32 * scale;
            let mark = Brand::symbol_for(size as f32);
            let mut out = Pixmap::new(size, size).unwrap();
            let t = niwoe_ui::brand::box_transform(&mark, 0.0, 0.0, size as f32);
            niwoe_ui::brand::paint_mark(&mut out.as_mut(), &mark, BrandColors::for_palette(p), t);
            out.save_png(format!("{dir}/zeichen-{mode}-{}.png", scale * 100))
                .unwrap();
        }
    }
}
