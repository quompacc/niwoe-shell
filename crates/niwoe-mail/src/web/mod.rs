//! Mails with a design: WebKit draws them, in a process of its own per mail.
//!
//! That process runs in a sandbox: no network, no home, no other program,
//! not even the screen (it has a dumb one of its own, [`screen`]). It gets
//! the cleaned mail ([`crate::clean::Html`]) on its input and answers with a
//! picture and the places of the links, by number. Scripts of the mail do
//! not run. Whoever takes the process over learns this one mail and can draw
//! a wrong picture of it; where a link goes is only known out here.

mod helper;
mod screen;
mod webkit;

use std::os::fd::OwnedFd;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use niwoe_sys::{limits, pipe, sandbox};
use tiny_skia::{IntSize, Pixmap};

use crate::clean::{Html, MAX_LINKS};

pub use helper::run as run_helper;

/// The program in the sandbox. It lies beside this one.
const HELPER: &str = "niwoe-mail-page";
/// So long a mail may take, and so much computing.
const PATIENCE: Duration = Duration::from_secs(20);
const SECONDS: u64 = 30;
/// The highest picture; what comes below is cut off.
const MOST_HEIGHT: u32 = 16_000;
/// The widest picture that is drawn.
pub const MOST_WIDTH: u32 = 4000;
/// The largest mail, with its pictures.
const MOST_INPUT: usize = 24 << 20;

/// The series of the library Void stopped at in January 2026 (WebKit 2.50).
/// It has known holes. Another program may bring it along all the same.
const LEFT_BEHIND: u32 = 19;

/// Whether an engine is installed that somebody maintains. It is no part of
/// the package (docs/mail.md).
pub fn is_there() -> bool {
    let name = webkit::LIBRARY.to_str().unwrap_or_default();
    ["/usr/lib", "/usr/lib64"].iter().any(|dir| {
        // The name leads to the file, and that one says its series.
        let file = std::path::Path::new(dir).join(name).canonicalize();
        file.is_ok_and(|file| file.to_str().is_some_and(is_maintained))
    })
}

/// `….so.0.19.7`: the number in the middle grows with every series.
fn is_maintained(file: &str) -> bool {
    let numbers = file.rsplit_once(".so.0.").map(|(_, numbers)| numbers);
    let series = numbers.and_then(|n| n.split('.').next()?.parse::<u32>().ok());
    series.is_some_and(|series| series > LEFT_BEHIND)
}

/// Colours for what a mail leaves open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colors {
    pub text: [u8; 3],
    pub dim: [u8; 3],
    pub link: [u8; 3],
}

/// What is to be drawn.
pub struct Order {
    pub html: String,
    /// In pixels of the screen.
    pub width: u32,
    /// Pixels of the screen for one of the mail.
    pub zoom: f32,
}

#[derive(Debug, PartialEq)]
pub struct Drawn {
    pub picture: Pixmap,
    /// Place (x, y, width, height) in the picture and number of a link.
    pub links: Vec<([f32; 4], usize)>,
    /// It goes on below.
    pub cut: bool,
}

/// The whole page for a cleaned mail.
///
/// `own`: the window's, for a mail that brings none. `white`: for one made
/// for a white sheet.
pub fn page(mail: &Html, own: Colors, white: Colors, size: f32) -> String {
    let hex = |[r, g, b]: [u8; 3]| format!("#{r:02x}{g:02x}{b:02x}");
    let (colors, sheet) = match mail.colored {
        true => (white, "background:white;padding:16px"),
        false => (own, "background:transparent;padding:0"),
    };
    let (text, dim, link) = (hex(colors.text), hex(colors.dim), hex(colors.link));
    format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\">\
         <meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; \
         style-src 'unsafe-inline'; img-src data:\"><style>\
         html{{{sheet};color:{text}}}\
         body{{margin:0;font:{size}px/1.5 Inter,sans-serif;overflow-wrap:break-word}}\
         img{{max-width:100%;height:auto}}pre{{white-space:pre-wrap;font:inherit}}\
         a{{color:{link}}}hr{{border:0;border-top:1px solid {dim}}}\
         blockquote{{margin:0 0 0 8px;padding-left:8px;border-left:2px solid {dim}}}\
         </style></head><body>{}</body></html>",
        mail.body
    )
}

/// A drawing on its way; it stops when this goes.
pub struct Drawing(Arc<Mutex<Child>>);

impl Drop for Drawing {
    fn drop(&mut self) {
        stop(&self.0);
    }
}

fn stop(child: &Mutex<Child>) {
    let _ = child.lock().unwrap_or_else(PoisonError::into_inner).kill();
}

/// Draw it and say so on another thread. `None` for `done`: it did not work,
/// or was given up.
pub fn draw(
    order: Order,
    done: impl FnOnce(Option<Drawn>) + Send + 'static,
) -> std::io::Result<Drawing> {
    draw_with(
        &std::env::current_exe()?.with_file_name(HELPER),
        order,
        done,
    )
}

/// The same with this `program` in the sandbox.
pub fn draw_with(
    program: &std::path::Path,
    order: Order,
    done: impl FnOnce(Option<Drawn>) + Send + 'static,
) -> std::io::Result<Drawing> {
    if order.html.len() > MOST_INPUT || !(1..=MOST_WIDTH).contains(&order.width) {
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    let mut child = command(program, &order).spawn()?;
    let ends = (child.stdin.take(), child.stdout.take());
    let (Some(to), Some(from)) = ends else {
        return Err(std::io::ErrorKind::BrokenPipe.into());
    };
    let child = Arc::new(Mutex::new(child));
    let drawing = Drawing(child.clone());
    let work = move || {
        let until = Instant::now() + PATIENCE;
        let (to, from): (OwnedFd, OwnedFd) = (to.into(), from.into());
        // It reads all of it before it answers.
        pipe::send(to, order.html.as_bytes(), until);
        let most = (order.width * MOST_HEIGHT * 4) as usize + MAX_LINKS * 64;
        let answer = pipe::receive(from, most, until);
        stop(&child);
        let _ = child.lock().unwrap_or_else(PoisonError::into_inner).wait();
        done(answer.and_then(|answer| read(answer, order.width)));
    };
    let thread = std::thread::Builder::new().name("draw page".into());
    // Without a thread the drawing goes here and with it the process.
    thread.spawn(work)?;
    Ok(drawing)
}

fn command(program: &std::path::Path, order: &Order) -> Command {
    let mut command = sandbox::empty();
    command.args(["--proc", "/proc", "--ro-bind"]);
    command.arg(program).arg("/page");
    for (name, value) in [
        ("HOME", "/tmp"),
        ("XDG_RUNTIME_DIR", "/tmp"),
        ("WAYLAND_DISPLAY", screen::NAME),
        ("GDK_BACKEND", "wayland"),
        ("GIO_USE_VFS", "local"),
        ("GSETTINGS_BACKEND", "memory"),
        ("GTK_THEME", "Adwaita"),
        ("NO_AT_BRIDGE", "1"),
        ("WEBKIT_DISABLE_COMPOSITING_MODE", "1"),
    ] {
        command.args(["--setenv", name, value]);
    }
    command.args(["--", "/page"]);
    command.arg(order.width.to_string());
    command.arg(order.zoom.to_string());
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    // The engine reserves far more addresses than it uses.
    limits::within(&mut command, SECONDS, u64::MAX);
    command
}

/// The answer of the sandbox, read as if a stranger had written it.
///
/// `width height cut`, a line `number x y width height` for each piece of a
/// link, an empty line, the pixels (blue, green, red, alpha).
fn read(mut answer: Vec<u8>, width: u32) -> Option<Drawn> {
    let end = answer.windows(2).position(|w| w == b"\n\n")?;
    let head = std::str::from_utf8(&answer[..end]).ok()?;
    let mut lines = head.lines();
    let mut first = lines.next()?.split(' ');
    let w: u32 = first.next()?.parse().ok()?;
    let h: u32 = first.next()?.parse().ok()?;
    let cut = first.next()? == "1";
    if w != width || !(1..=MOST_HEIGHT).contains(&h) {
        return None;
    }
    let mut links = Vec::new();
    for line in lines.take(MAX_LINKS * 4) {
        let mut parts = line.split(' ');
        let number: usize = parts.next()?.parse().ok()?;
        let mut place = [0f32; 4];
        for v in &mut place {
            *v = parts.next()?.parse().ok()?;
        }
        let inside = |v: f32, most: u32| v.is_finite() && v > -1.0e6 && v < most as f32 + 1.0e6;
        if place.iter().all(|v| inside(*v, h.max(w))) {
            links.push((place, number));
        }
    }
    answer.drain(..end + 2);
    if answer.len() != w as usize * h as usize * 4 {
        return None;
    }
    for px in answer.as_chunks_mut::<4>().0 {
        // The painter counts on colours that are not above their alpha.
        let [b, g, r, a] = *px;
        *px = [r.min(a), g.min(a), b.min(a), a];
    }
    Some(Drawn {
        picture: Pixmap::from_vec(answer, IntSize::from_wh(w, h)?)?,
        links,
        cut,
    })
}

#[cfg(test)]
mod tests;
