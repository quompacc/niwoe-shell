//! Contrast over the default wallpaper of each mode (`themes/*/assets/
//! wallpaper.png`), measured as the shell, the lock screen and the login
//! lay it out: the bar's glass over its strip, the cards' glass over the
//! whole picture, and on the lock screen and the login the clock, the
//! date, the card and the small wordmark over the blurred, veiled picture.
//!
//! The decoding of two 4K pictures is slow without optimisation, so this
//! is a measurement run by hand (numbers in `docs/messwerte.md`):
//! `cargo test --release -p niwoe-scene --test default_wallpapers --
//! --ignored --nocapture`.

use niwoe_scene::backdrop::{self, backdrop_in};
use niwoe_scene::Layout;
use niwoe_tokens::glass::composite;
use niwoe_tokens::{
    contrast_ratio, glass_alpha, Backdrop, BrandColors, Color, Interaction, LockScreen, Login,
    Palette, Panel,
};

fn picture(mode: &str) -> String {
    format!(
        "{}/../../themes/{mode}/assets/wallpaper.png",
        env!("CARGO_MANIFEST_DIR")
    )
}

fn grey(level: u8) -> Color {
    Color::rgb(level, level, level)
}

fn levels(backdrop: Backdrop) -> (u8, u8) {
    match backdrop {
        Backdrop::Blurred { darkest, brightest } => (darkest, brightest),
        Backdrop::Unblurred => panic!("no picture"),
    }
}

/// The least contrast of `ink` on glass of `p` (every tint, resting,
/// hovered and pressed) at `alpha` over both grey extremes of `backdrop`.
fn on_glass(p: Palette, ink: Color, alpha: u8, backdrop: Backdrop) -> f32 {
    let (dark, bright) = levels(backdrop);
    let i = Interaction::DEFAULT;
    [p.background, p.surface, p.surface_alt]
        .into_iter()
        .flat_map(|s| [s, i.hover(s), i.pressed(s)])
        .flat_map(|tint| {
            [dark, bright].map(|g| contrast_ratio(ink, composite(tint, grey(g), alpha)))
        })
        .fold(f32::MAX, f32::min)
}

/// The least contrast of `ink` straight on the backdrop's extremes.
fn on_picture(ink: Color, backdrop: Backdrop) -> f32 {
    let (dark, bright) = levels(backdrop);
    contrast_ratio(ink, grey(dark)).min(contrast_ratio(ink, grey(bright)))
}

#[test]
#[ignore = "measurement: decodes two 4K pictures"]
fn the_default_wallpapers_keep_everything_readable() {
    let mut failures = Vec::new();
    let mut check = |what: String, value: f32, need: f32| {
        println!("{what}: {value:.2}:1 (need {need})");
        if value < need {
            failures.push(format!("{what}: {value:.2} < {need}"));
        }
    };
    for (mode, base) in [("dark", Palette::DARK), ("light", Palette::LIGHT)] {
        let p = base.on_glass();
        let image = niwoe_wallpaper::load(std::path::Path::new(&picture(mode))).unwrap();
        for (w, h) in [(1920, 1080), (1366, 768)] {
            let at = format!("{mode} {w}x{h}");
            // The desktop: the shell's glass over the sharp picture, which
            // the compositor blurs (`backdrop_of` averages its regions).
            let frame = niwoe_wallpaper::compose(
                Some(&image),
                niwoe_config::WallpaperMode::Fill,
                w,
                h,
                p.background,
            );
            let rows = Panel::DEFAULT.window_reservation();
            let bar = niwoe_wallpaper::backdrop_of(&frame, 0..rows);
            let cards = niwoe_wallpaper::backdrop_of(&frame, 0..h);
            for (what, backdrop) in [("bar", bar), ("cards", cards)] {
                let alpha = glass_alpha(p, backdrop);
                let (d, b) = levels(backdrop);
                println!("{at} {what}: grey {d}..{b}, glass {alpha}/255");
                check(
                    format!("{at} {what} text"),
                    on_glass(p, p.text, alpha, backdrop),
                    4.5,
                );
                check(
                    format!("{at} {what} muted text"),
                    on_glass(p, p.text_dim, alpha, backdrop),
                    4.5,
                );
            }
            // Lock screen and login: blurred and veiled picture.
            let source = backdrop::Source {
                path: Some(picture(mode)),
                ..backdrop::Source::default()
            };
            let bg = backdrop::render(&source, w, h, &p).unwrap();
            let t = LockScreen::DEFAULT;
            let layout = Layout::new(w, h);
            // The clock and the date are centred and about 300 pixels wide.
            let clock = backdrop_in(
                &bg,
                w as i32 / 2 - 240,
                layout.clock_top as i32,
                480,
                (layout.date_top + t.date_size) as i32 - layout.clock_top as i32,
            );
            let (d, b) = levels(clock);
            check(
                format!("{at} lock clock and date (grey {d}..{b})"),
                on_picture(p.text, clock),
                4.5,
            );
            let (x, y, cw, ch) = layout.card;
            let card = backdrop_in(&bg, x, y, cw, ch);
            let cover = glass_alpha(p, card);
            check(
                format!("{at} lock card muted text (glass {cover})"),
                on_glass(p, p.text_dim, cover, card),
                4.5,
            );
            let footer = backdrop_in(
                &bg,
                0,
                h as i32 - t.footer_bottom - t.pill_height,
                w as i32,
                t.pill_height,
            );
            let pills = glass_alpha(p, footer);
            check(
                format!("{at} footer pills text (glass {pills})"),
                on_glass(p, p.text, pills, footer),
                4.5,
            );
            // The small wordmark at the top of the login.
            let login = Login::DEFAULT;
            let mark = backdrop_in(
                &bg,
                w as i32 / 2 - 60,
                login.wordmark_top,
                120,
                login.wordmark_height as i32,
            );
            let colors = BrandColors::for_palette(p);
            check(
                format!("{at} login wordmark letters"),
                on_picture(colors.ink, mark),
                4.5,
            );
            // Ring and top bar are the brand's colours (a logo, outside
            // WCAG's text rule); the letters carry the reading.
            println!(
                "{at} login wordmark ring {:.2}:1, top bar {:.2}:1 (brand colours, no threshold)",
                on_picture(colors.ring, mark),
                on_picture(colors.top, mark)
            );
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
