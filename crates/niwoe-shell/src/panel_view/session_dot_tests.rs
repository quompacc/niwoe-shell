//! The dot on the session button while a restart finishes an update.
use super::tests::{render_bar, zone};
use super::*;

#[test]
fn a_pending_restart_puts_a_dot_on_the_closed_session_button_only() {
    let (plain, zones, width) = render_bar(OpenButtons::default(), WidgetState::Idle, false);
    let (dotted, ..) = render_bar(OpenButtons::default(), WidgetState::Idle, true);
    let differs = |a: &[u8], b: &[u8], id: &str| {
        let r = zone(&zones, id).rect;
        (r.y..r.y + r.h).any(|y| {
            let row = ((y * width as i32 + r.x) * 4) as usize
                ..((y * width as i32 + r.x + r.w) * 4) as usize;
            a[row.clone()] != b[row]
        })
    };
    assert!(differs(&plain, &dotted, "panel-session"));
    for id in [
        "panel-bell",
        "panel-status",
        "panel-clock",
        "panel-launcher",
    ] {
        assert!(!differs(&plain, &dotted, id), "{id}");
    }
    // While the menu is open it explains itself: no dot.
    let open = OpenButtons {
        session: true,
        ..Default::default()
    };
    let (open_plain, ..) = render_bar(open, WidgetState::Idle, false);
    let (open_dotted, ..) = render_bar(open, WidgetState::Idle, true);
    assert!(!differs(&open_plain, &open_dotted, "panel-session"));
    if let Ok(path) = std::env::var("NIWOE_PANEL_DOT_PREVIEW") {
        // The right end of the bar, enlarged twice, on the dark ground.
        let r = zone(&zones, "panel-session").rect;
        let (x0, h) = (r.x - 120, PANEL_SURFACE_HEIGHT);
        let w = (width as i32 - x0) as u32;
        let ground = niwoe_tokens::Palette::DARK.background;
        let mut out = tiny_skia::Pixmap::new(w * 2, h * 2).unwrap();
        for y in 0..h * 2 {
            for x in 0..w * 2 {
                let i = (((y / 2) * width + (x0 as u32 + x / 2)) * 4) as usize;
                let px = &dotted[i..i + 4];
                let inv = 255 - u16::from(px[3]);
                let mix = |c: u8, g: u8| (u16::from(c) + u16::from(g) * inv / 255) as u8;
                let o = ((y * w * 2 + x) * 4) as usize;
                out.data_mut()[o..o + 4].copy_from_slice(&[
                    mix(px[2], ground.r),
                    mix(px[1], ground.g),
                    mix(px[0], ground.b),
                    255,
                ]);
            }
        }
        out.save_png(path).unwrap();
    }
}
