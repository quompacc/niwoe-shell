//! Pictures of the tool without a compositor, for comparing with the
//! approved draft: `cargo run -p niwoe-screenshot --example offscreen --
//! <folder with desk-hell.png, desk-dunkel.png …> <output folder>`.

use std::path::Path;

use niwoe_scene::Style;
use niwoe_screenshot::bar;
use niwoe_screenshot::frozen::Frozen;
use niwoe_screenshot::geometry::Rect;
use niwoe_screenshot::paint::Ink;
use niwoe_screenshot::picture::{self, Scene, Scratch};
use niwoe_screenshot::session::{Candidate, Key, Session, Target, Windows};
use tiny_skia::Pixmap;

/// The PNG as BGRA rows, cut to `w` × `h` and enlarged by `scale`.
fn load(path: &Path, w: u32, h: u32, scale: u32) -> Vec<u8> {
    let file = std::io::BufReader::new(std::fs::File::open(path).expect("backdrop"));
    let mut reader = png::Decoder::new(file).read_info().expect("png");
    let mut buf = vec![0; reader.output_buffer_size().expect("size")];
    let info = reader.next_frame(&mut buf).expect("frame");
    let channels = info.color_type.samples();
    let (sw, sh) = (info.width, info.height);
    let mut out = Vec::with_capacity((w * h * 4 * scale * scale) as usize);
    for y in 0..h * scale {
        for x in 0..w * scale {
            let (sx, sy) = ((x / scale).min(sw - 1), (y / scale).min(sh - 1));
            let i = ((sy * sw + sx) as usize) * channels;
            out.extend_from_slice(&[buf[i + 2], buf[i + 1], buf[i], 255]);
        }
    }
    out
}

fn windows() -> Windows {
    Windows::new(
        vec![
            Candidate {
                id: 1,
                rect: Rect::new(16, 70, 936, 994),
                title: "Reiseplanung.md".into(),
                app_id: "org.gnome.TextEditor".into(),
            },
            Candidate {
                id: 2,
                rect: Rect::new(968, 70, 936, 994),
                title: "Terminal".into(),
                app_id: "kitty".into(),
            },
        ],
        Some(2),
    )
}

#[allow(clippy::too_many_arguments)]
fn shot(
    dir: &Path,
    out: &Path,
    name: &str,
    desk: &str,
    light: bool,
    size: (u32, u32),
    scale: u32,
    setup: impl Fn(&mut Session),
) {
    let (w, h) = size;
    let plain = load(&dir.join(desk), w, h, scale);
    let frozen =
        Frozen::from_bgra(&plain, Some(&plain), w * scale, h * scale, light).expect("frozen");
    let style = Style::load(if light { "light" } else { "dark" });
    let ink = Ink::new(&style);
    let mut session = Session::new(Target::Area, w as i32, h as i32, windows());
    session.video_available = true;
    setup(&mut session);
    let measure = |t: &str, s: f32| niwoe_ui::measure_text(t, s).0;
    let bar = bar::layout(&session, w as i32, h as i32, &measure);
    let cover = niwoe_tokens::glass_alpha(
        style.palette,
        niwoe_scene::backdrop::backdrop_in(
            &frozen.blurred,
            0,
            0,
            (w * scale) as i32,
            (h * scale) as i32,
        ),
    );
    let scene = Scene {
        session: &session,
        bar: Some(&bar),
        scale: scale as f32,
        ink: &ink,
        cover,
        screen_label: "Bildschirm DP-1 · 1920 × 1080",
        hover: None,
    };
    let mut pm = Pixmap::new(w * scale, h * scale).expect("pixmap");
    let mut scratch = Scratch::default();
    let started = std::time::Instant::now();
    picture::render(&mut pm, &frozen, &scene, &mut scratch);
    println!("{name}: {:?}", started.elapsed());
    pm.save_png(out.join(format!("{name}.png"))).expect("save");
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (dir, out) = (Path::new(&args[0]), Path::new(&args[1]));
    std::fs::create_dir_all(out).expect("out");
    let full = (1920, 1080);
    let area = |s: &mut Session| s.area.select(Rect::new(520, 214, 800, 450));
    shot(
        dir,
        out,
        "Bereich-hell",
        "desk-hell.png",
        true,
        full,
        1,
        area,
    );
    shot(
        dir,
        out,
        "Bereich-dunkel",
        "desk-dunkel.png",
        false,
        full,
        1,
        area,
    );
    shot(
        dir,
        out,
        "Fenster-dunkel",
        "desk-dunkel.png",
        false,
        full,
        1,
        |s| {
            s.key(Key::Char('f'));
        },
    );
    shot(
        dir,
        out,
        "Fenster-hell",
        "desk-hell.png",
        true,
        full,
        1,
        |s| {
            s.key(Key::Char('f'));
        },
    );
    shot(
        dir,
        out,
        "Bildschirm-Video-hell",
        "desk-hell-focus.png",
        true,
        full,
        1,
        |s| {
            s.key(Key::Char('s'));
            s.key(Key::Char('v'));
            s.key(Key::Char('z'));
        },
    );
    shot(
        dir,
        out,
        "Bildschirm-dunkel",
        "desk-dunkel-focus.png",
        false,
        full,
        1,
        |s| {
            s.key(Key::Char('s'));
        },
    );
    shot(
        dir,
        out,
        "Bereich-Video-Ton-dunkel",
        "desk-dunkel.png",
        false,
        full,
        1,
        |s| {
            s.area.select(Rect::new(520, 214, 800, 450));
            s.key(Key::Char('v'));
            s.key(Key::Char('t'));
        },
    );
    shot(
        dir,
        out,
        "Bereich-schmal-hell",
        "desk-hell.png",
        true,
        (1366, 768),
        1,
        |s| {
            s.area.select(Rect::new(400, 150, 600, 340));
        },
    );
    shot(
        dir,
        out,
        "Bereich-schmal-dunkel",
        "desk-dunkel.png",
        false,
        (1366, 768),
        1,
        |s| {
            s.area.select(Rect::new(400, 150, 600, 340));
        },
    );
    shot(
        dir,
        out,
        "Bereich-HiDPI-2x-hell",
        "desk-hell.png",
        true,
        (960, 540),
        2,
        |s| {
            s.area.select(Rect::new(260, 107, 400, 225));
        },
    );
}
