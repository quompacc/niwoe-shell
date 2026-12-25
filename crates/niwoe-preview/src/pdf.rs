//! Reading PDF files. Poppler's tools do it, each in a sandbox of its own
//! (`bwrap`): it sees the programs, the fonts and this one file, no home,
//! no network, no other process, and has limits on time and memory. Without
//! the sandbox nothing is read.

use std::ffi::OsStr;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Child, ChildStdout, Command, Stdio};

use niwoe_i18n::t;
use tiny_skia::{IntSize, Pixmap};

use crate::file::Stamp;

/// The file's name in the sandbox.
const FILE: &str = "/in.pdf";
const MEMORY: u64 = 4 << 30;
const SECONDS: u64 = 30;
/// All texts of a long document take longer than one page.
const TEXT_SECONDS: u64 = 300;
const MOST_PAGES: usize = 20_000;
const MOST_TEXT: usize = 64 << 20;
/// Most pixels of one page; more are not drawn but stretched.
pub const MOST_PIXELS: f32 = 24e6;
/// Pages whose texts arrive together.
const BATCH: usize = 32;

#[derive(Debug, Clone, PartialEq)]
pub struct Opened {
    /// Width and height of every page as it is seen, in points.
    pub sizes: Vec<(f32, f32)>,
    pub stamp: Option<Stamp>,
}

/// A word of a page: its bytes in the page's text, its place in points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Word {
    pub from: usize,
    pub to: usize,
    pub x: f32,
    pub y: f32,
    pub right: f32,
    pub low: f32,
    /// The line ends after it.
    pub last: bool,
}

/// A page's words with a blank between two, and where they stand.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Text {
    pub plain: String,
    pub words: Vec<Word>,
}

/// Whether the file says that it is a PDF, whatever its name.
pub fn is(path: &Path) -> bool {
    let regular = std::fs::metadata(path).is_ok_and(|m| m.is_file());
    let mut head = Vec::new();
    regular
        && std::fs::File::open(path)
            .and_then(|f| f.take(1024).read_to_end(&mut head))
            .is_ok()
        && head.windows(5).any(|w| w == b"%PDF-")
}

/// `tool` with `path` as [`FILE`] in a sandbox.
fn boxed(path: &Path, tool: &str, seconds: u64) -> Option<Command> {
    let path = std::path::absolute(path).ok()?;
    let mut command = Command::new("bwrap");
    command
        .args(["--unshare-all", "--die-with-parent", "--new-session"])
        .args(["--cap-drop", "ALL", "--clearenv"])
        .args(["--setenv", "PATH", "/usr/bin"])
        .args(["--setenv", "LANG", "C.UTF-8"])
        .args(["--ro-bind", "/usr", "/usr"])
        .args(["--symlink", "usr/bin", "/bin"])
        .args(["--symlink", "usr/lib", "/lib"])
        .args(["--symlink", "usr/lib", "/lib64"])
        .args(["--ro-bind-try", "/etc/fonts", "/etc/fonts"])
        .args(["--ro-bind-try", "/var/cache/fontconfig"])
        .args(["/var/cache/fontconfig", "--dev", "/dev", "--tmpfs", "/tmp"])
        .args([OsStr::new("--ro-bind"), path.as_os_str(), OsStr::new(FILE)])
        .args(["--", tool])
        .stdin(Stdio::null());
    niwoe_sys::limits::within(&mut command, seconds, MEMORY);
    Some(command)
}

/// Sizes of the pages `first..=last`, counted from one.
fn sizes(path: &Path, first: usize, last: usize) -> Result<Vec<(f32, f32)>, String> {
    let broken = || t!("This PDF is damaged and cannot be shown.").to_owned();
    let mut command = boxed(path, "pdfinfo", SECONDS).ok_or_else(broken)?;
    command.args(["-f", &first.to_string(), "-l", &last.to_string(), FILE]);
    let out = command.output().map_err(|e| {
        tracing::warn!("bwrap: {e}");
        t!("The program that reads PDF files is missing.").to_owned()
    })?;
    let found = read_sizes(&String::from_utf8_lossy(&out.stdout));
    if out.status.success() && !found.is_empty() {
        return Ok(found);
    }
    let said = String::from_utf8_lossy(&out.stderr);
    tracing::warn!("pdfinfo: {}", said.lines().next().unwrap_or("no pages"));
    Err(match () {
        _ if said.contains("Incorrect password") => {
            t!("This PDF is protected by a password.").to_owned()
        }
        _ if said.starts_with("bwrap:") => {
            t!("The sandbox for PDF files could not be started.").to_owned()
        }
        _ => broken(),
    })
}

/// `Page    2 size:  515 x 762 pts` and `Page    2 rot:   90`.
fn read_sizes(said: &str) -> Vec<(f32, f32)> {
    let mut out: Vec<(f32, f32)> = Vec::new();
    for line in said.lines() {
        let mut words = line.split_whitespace();
        if words.next() != Some("Page") || words.next().is_none() {
            continue;
        }
        let what = words.next();
        let mut number = || words.next().and_then(|w| w.parse::<f32>().ok());
        match what {
            Some("size:") if out.len() < MOST_PAGES => {
                let w = number();
                let by = number();
                let h = by.or_else(&mut number);
                let fits = |v: Option<f32>| v.filter(|v| (1.0..=20_000.0).contains(v));
                // One without a size is as large as a sheet of paper.
                let size = fits(w).zip(fits(h)).unwrap_or((595.0, 842.0));
                out.push(size);
            }
            Some("rot:") => {
                let turned = number().is_some_and(|r| r.rem_euclid(180.0) == 90.0);
                if let Some(size) = out.last_mut().filter(|_| turned) {
                    *size = (size.1, size.0);
                }
            }
            _ => {}
        }
    }
    out
}

/// Only the first page, for the size of the window.
pub fn first(path: &Path) -> Option<(f32, f32)> {
    sizes(path, 1, 1).ok()?.first().copied()
}

pub fn open(path: &Path) -> Result<Opened, String> {
    let stamp = Stamp::of(path);
    let sizes = sizes(path, 1, MOST_PAGES)?;
    Ok(Opened { sizes, stamp })
}

/// The program's output; it is stopped when this goes.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn run(mut command: Command) -> Option<(Running, BufReader<ChildStdout>)> {
    let child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .inspect_err(|e| tracing::warn!("bwrap: {e}"));
    let mut child = child.ok()?;
    let out = child.stdout.take()?;
    Some((Running(child), BufReader::with_capacity(1 << 18, out)))
}

/// A page, counted from nought, with `dots` to a point.
pub fn draw(path: &Path, page: usize, dots: f32) -> Option<Pixmap> {
    let mut command = boxed(path, "pdftoppm", SECONDS)?;
    let page = (page + 1).to_string();
    command.args(["-cropbox", "-f", &page, "-l", &page]).args([
        "-r",
        &format!("{:.4}", dots * 72.0),
        FILE,
    ]);
    let (_running, mut out) = run(command)?;
    picture(&mut out)
}

/// A binary PPM: `P6`, width, height, 255, one blank, the pixels.
fn picture(out: &mut impl BufRead) -> Option<Pixmap> {
    let mut head = [0u32; 3];
    let mut line = String::new();
    let mut next = 0;
    let mut magic = false;
    while next < 3 {
        line.clear();
        if out.by_ref().take(64).read_line(&mut line).ok()? == 0 {
            return None;
        }
        let mut words = line.split_whitespace();
        if !magic {
            magic = words.next()? == "P6";
            if !magic {
                return None;
            }
        }
        for word in words {
            *head.get_mut(next)? = word.parse().ok()?;
            next += 1;
        }
    }
    let [w, h, 255] = head else { return None };
    if w == 0 || h == 0 || w as f32 * h as f32 > MOST_PIXELS * 1.1 {
        return None;
    }
    let mut data = Vec::with_capacity(w as usize * h as usize * 4);
    let mut row = vec![0; w as usize * 3];
    for _ in 0..h {
        out.read_exact(&mut row).ok()?;
        data.extend(
            row.as_chunks::<3>()
                .0
                .iter()
                .flat_map(|c| [c[0], c[1], c[2], 255]),
        );
    }
    Pixmap::from_vec(data, IntSize::from_wh(w, h)?)
}

/// The texts of all pages, some at a time: the first page's number and
/// the texts. Stops when `then` wants no more.
pub fn texts(path: &Path, then: impl FnMut(usize, Vec<Text>) -> bool) {
    let Some(mut command) = boxed(path, "pdftotext", TEXT_SECONDS) else {
        return;
    };
    command.args(["-bbox-layout", "-cropbox", "-enc", "UTF-8", FILE, "-"]);
    if let Some((_running, mut out)) = run(command) {
        read_texts(&mut out, then);
    }
}

fn read_texts(out: &mut impl BufRead, mut then: impl FnMut(usize, Vec<Text>) -> bool) {
    let mut line = Vec::new();
    let (mut first, mut held) = (0, 0);
    let mut pages: Vec<Text> = Vec::new();
    let mut text = Text::default();
    loop {
        line.clear();
        let read = out.by_ref().take(1 << 20).read_until(b'\n', &mut line);
        if !read.is_ok_and(|n| n > 0) || held > MOST_TEXT {
            break;
        }
        let line = String::from_utf8_lossy(&line);
        let line = line.trim();
        if line.starts_with("<word ") {
            if let Some((place, said)) = word(line) {
                if !text.plain.is_empty() {
                    text.plain.push(' ');
                }
                let from = text.plain.len();
                text.plain.push_str(&said);
                held += said.len() + size_of::<Word>();
                text.words.push(Word {
                    from,
                    to: text.plain.len(),
                    ..place
                });
            }
        } else if line == "</line>" {
            if let Some(word) = text.words.last_mut() {
                word.last = true;
            }
        } else if line == "</page>" {
            pages.push(std::mem::take(&mut text));
            if pages.len() == BATCH || first == 0 {
                let count = pages.len();
                if !then(first, std::mem::take(&mut pages)) {
                    return;
                }
                first += count;
            }
        }
    }
    if !pages.is_empty() {
        then(first, pages);
    }
}

/// `<word xMin="1" yMin="2" xMax="3" yMax="4">text</word>`.
fn word(line: &str) -> Option<(Word, String)> {
    let (tag, rest) = line.split_once('>')?;
    let said = plain(rest.strip_suffix("</word>")?);
    let value = |name: &str| -> Option<f32> {
        let rest = tag.split_once(name)?.1.strip_prefix("=\"")?;
        let v: f32 = rest.split_once('"')?.0.parse().ok()?;
        v.is_finite().then_some(v)
    };
    let word = Word {
        from: 0,
        to: 0,
        x: value("xMin")?,
        y: value("yMin")?,
        right: value("xMax")?,
        low: value("yMax")?,
        last: false,
    };
    (!said.is_empty()).then_some((word, said))
}

/// Without the escapes, and without signs that steer a terminal.
fn plain(s: &str) -> String {
    let s = s
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'")
        .replace("&amp;", "&");
    s.replace(char::is_control, "")
}

#[cfg(test)]
#[path = "pdf_tests.rs"]
pub mod tests;
