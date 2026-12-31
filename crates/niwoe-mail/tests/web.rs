//! Mails drawn for real, by WebKit in its sandbox. Left out where either is
//! missing. `NIWOE_MAIL_WEB=folder` keeps the pictures.

use std::path::Path;
use std::sync::mpsc::channel;
use std::time::Duration;

use niwoe_mail::clean::Html;
use niwoe_mail::web::{draw_with, page, Colors, Drawn, Order};

const COLORS: Colors = Colors {
    text: [230, 232, 240],
    dim: [150, 155, 170],
    link: [110, 160, 255],
};

fn drawn(name: &str, html: String, width: u32, zoom: f32) -> Option<Drawn> {
    let libs = ["/usr/lib", "/usr/lib64", "/usr/lib/x86_64-linux-gnu"];
    let there = |lib: &&str| Path::new(lib).join("libwebkit2gtk-4.1.so.0").exists();
    let sandbox = niwoe_sys::sandbox::empty()
        .args(["--", "/bin/true"])
        .status();
    if !libs.iter().any(there) || !sandbox.is_ok_and(|s| s.success()) {
        eprintln!("left out: WebKit or bwrap is missing here");
        return None;
    }
    let (tell, told) = channel();
    let order = Order { html, width, zoom };
    let program = Path::new(env!("CARGO_BIN_EXE_niwoe-mail-page"));
    let drawing = draw_with(program, order, move |drawn| tell.send(drawn).unwrap());
    let _drawing = drawing.unwrap();
    let drawn = told
        .recv_timeout(Duration::from_secs(25))
        .unwrap()
        .expect(name);
    if let Ok(dir) = std::env::var("NIWOE_MAIL_WEB") {
        let path = Path::new(&dir).join(format!("{name}.png"));
        drawn.picture.save_png(path).unwrap();
    }
    Some(drawn)
}

fn ink(drawn: &Drawn, [r, g, b]: [u8; 3]) -> bool {
    let near = |a: u8, b: u8| a.abs_diff(b) < 6;
    let mut pixels = drawn.picture.pixels().iter();
    pixels.any(|p| near(p.red(), r) && near(p.green(), g) && near(p.blue(), b) && p.alpha() > 200)
}

#[test]
fn a_plain_one_has_the_colours_of_the_window_and_its_links() {
    let mut mail = Html::default();
    let long = "sehr viel Text, der umbrechen muss, ".repeat(8);
    let html = format!("<h1>Hallo</h1><p>Hier <a href=\"https://a.example\">{long}</a></p>");
    assert!(mail.add(&html, &|_| None));
    let Some(small) = drawn("einfach", page(&mail, COLORS, COLORS, 14.0), 600, 1.0) else {
        return;
    };
    assert!(ink(&small, COLORS.link) && !small.cut);
    // Nothing is painted where the mail says nothing.
    assert_eq!(small.picture.pixels()[599].alpha(), 0);
    assert!(small.links.len() > 1 && small.links.iter().all(|l| l.1 == 0));
    let large = drawn("einfach-150", page(&mail, COLORS, COLORS, 14.0), 900, 1.5).unwrap();
    let (a, b) = (small.links[0].0, large.links[0].0);
    assert!((b[1] / a[1] - 1.5).abs() < 0.05, "{a:?} {b:?}");
    let ratio = large.picture.height() as f32 / small.picture.height() as f32;
    assert!((1.4..1.6).contains(&ratio));
}

#[test]
fn scripts_do_not_run_and_a_wide_one_fits() {
    // Not cleaned at all: the sandbox alone has to hold.
    let green = "<div style=\"width:1000px;height:50px;background:#00ff00\">x</div>";
    let html = format!(
        "<html><body style=\"margin:0\">{green}<div id=a>a</div><script>\
         document.body.style.background='#ff0000'</script>\
         <img src=x onerror=\"document.body.style.background='#ff0000'\">\
         <iframe srcdoc=\"<script>parent.document.body.style.background='#ff0000'</script>\">\
         </iframe></body></html>"
    );
    let Some(wide) = drawn("breit", html, 700, 1.0) else {
        return;
    };
    assert!(ink(&wide, [0, 255, 0]) && !ink(&wide, [255, 0, 0]));
    assert_eq!(wide.picture.width(), 700);
    // Below the letter: its edge has other colours.
    let row = &wide.picture.pixels()[700 * 25..700 * 26];
    assert!(row.iter().all(|p| p.green() == 255));
}

#[test]
fn an_endless_one_is_cut() {
    let html = format!(
        "<body style=\"background:#fff\">{}",
        "<p>x</p>".repeat(3000)
    );
    if let Some(long) = drawn("endlos", html, 300, 1.0) {
        assert!(long.cut && long.picture.height() <= 16_000);
    }
}

#[test]
fn a_wide_one_has_an_edge_on_both_sides() {
    let mut mail = Html::default();
    let html = "<table width=900 bgcolor=#00ff00><tr><td>Angebot</td></tr></table>";
    assert!(mail.add(html, &|_| None) && mail.colored);
    let Some(wide) = drawn("rand", page(&mail, COLORS, COLORS, 14.0), 600, 1.0) else {
        return;
    };
    let middle = wide.picture.height() as usize / 2 * 600;
    let row = &wide.picture.pixels()[middle..middle + 600];
    let green = |p: &tiny_skia::PremultipliedColorU8| p.green() == 255 && p.red() == 0;
    let left = row.iter().position(green).unwrap();
    let right = row.iter().rev().position(green).unwrap();
    assert!(left > 5 && left.abs_diff(right) <= 2, "{left} {right}");
}
