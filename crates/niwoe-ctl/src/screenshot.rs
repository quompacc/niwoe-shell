//! What the screenshot tool (`niwoe-screenshot`) and the shell tell each
//! other, and the recorder's command line. The shell starts the tool; the
//! tool writes one result line on its standard output and closes it; the
//! shell shows the notice or starts the recording.

use niwoe_i18n::t;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// The program that records videos (Void package `wf-recorder`, which
/// brings ffmpeg).
pub const RECORDER: &str = "wf-recorder";

/// Where photos go when niri's configuration names no `screenshot-path`.
pub const PHOTO_PATTERN: &str =
    "~/Bilder/Bildschirmfotos/Bildschirmfoto vom %Y-%m-%d um %H-%M-%S.png";

/// Where videos go. MP4 with H.264 and AAC plays everywhere; Void's
/// ffmpeg is built with libx264, and its AAC encoder is ffmpeg's own.
pub const VIDEO_PATTERN: &str =
    "~/Videos/Bildschirmvideos/Bildschirmvideo vom %Y-%m-%d um %H-%M-%S.mp4";

/// The sound of the default output: PulseAudio's name for the monitor of
/// the default sink, which PipeWire's Pulse server understands too.
pub const SYSTEM_SOUND: &str = "@DEFAULT_MONITOR@";

/// What the tool opens with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Start {
    Area,
    Screen,
    Window,
}

impl Start {
    pub fn word(self) -> &'static str {
        match self {
            Start::Area => "area",
            Start::Screen => "screen",
            Start::Window => "window",
        }
    }

    pub fn parse(word: &str) -> Option<Start> {
        match word {
            "area" => Some(Start::Area),
            "screen" => Some(Start::Screen),
            "window" => Some(Start::Window),
            _ => None,
        }
    }

    /// t!("Area"), t!("Screen"), t!("Window").
    pub fn label(self) -> &'static str {
        match self {
            Start::Area => t!("Area"),
            Start::Screen => t!("Screen"),
            Start::Window => t!("Window"),
        }
    }
}

/// A region in logical pixels of the whole desktop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Region {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// The tool's answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// A photo was saved (and put in the clipboard when `clipboard`).
    Photo {
        what: Start,
        /// Its size in logical pixels.
        width: i32,
        height: i32,
        clipboard: bool,
        path: PathBuf,
    },
    /// A photo is in the clipboard and nowhere else.
    Copied {
        what: Start,
        width: i32,
        height: i32,
    },
    /// Record this: the shell starts the recorder.
    Video {
        what: Start,
        output: String,
        region: Region,
        audio: bool,
    },
    /// What another program may see, in the words of the desktop portal.
    /// Only for that one, never for the shell.
    Shared(String),
    Cancelled,
    /// Something went wrong; the text is for the notice.
    Failed(String),
}

impl Outcome {
    /// The line, without the newline. The path is last, it may hold spaces.
    pub fn line(&self) -> String {
        match self {
            Outcome::Photo {
                what,
                width,
                height,
                clipboard,
                path,
            } => format!(
                "photo {} {width} {height} {} {}",
                what.word(),
                u8::from(*clipboard),
                path.display()
            ),
            Outcome::Copied {
                what,
                width,
                height,
            } => format!("copied {} {width} {height}", what.word()),
            Outcome::Video {
                what,
                output,
                region,
                audio,
            } => format!(
                "video {} {output} {} {} {} {} {}",
                what.word(),
                region.x,
                region.y,
                region.w,
                region.h,
                u8::from(*audio)
            ),
            Outcome::Shared(name) => name.clone(),
            Outcome::Cancelled => "cancel".into(),
            Outcome::Failed(text) => format!("error {}", text.replace('\n', " ")),
        }
    }

    pub fn parse(line: &str) -> Option<Outcome> {
        let line = line.trim_end_matches(['\n', '\r']);
        let (head, rest) = line.split_once(' ').unwrap_or((line, ""));
        match head {
            "cancel" => Some(Outcome::Cancelled),
            "error" => Some(Outcome::Failed(rest.to_string())),
            "copied" => {
                let mut it = rest.split(' ');
                Some(Outcome::Copied {
                    what: Start::parse(it.next()?)?,
                    width: it.next()?.parse().ok()?,
                    height: it.next()?.parse().ok()?,
                })
            }
            "photo" => {
                let mut it = rest.splitn(5, ' ');
                let what = Start::parse(it.next()?)?;
                let width = it.next()?.parse().ok()?;
                let height = it.next()?.parse().ok()?;
                let clipboard = it.next()? == "1";
                let path = PathBuf::from(it.next().filter(|p| p.starts_with('/'))?);
                Some(Outcome::Photo {
                    what,
                    width,
                    height,
                    clipboard,
                    path,
                })
            }
            "video" => {
                let words: Vec<&str> = rest.split(' ').collect();
                let [what, output, x, y, w, h, audio] = words.as_slice() else {
                    return None;
                };
                let num = |s: &str| s.parse::<i32>().ok();
                let region = Region {
                    x: num(x)?,
                    y: num(y)?,
                    w: num(w)?.max(0),
                    h: num(h)?.max(0),
                };
                if region.w == 0 || region.h == 0 || output.is_empty() {
                    return None;
                }
                Some(Outcome::Video {
                    what: Start::parse(what)?,
                    output: (*output).to_string(),
                    region,
                    audio: *audio == "1",
                })
            }
            _ => None,
        }
    }
}

/// What encodes a screen video. The graphics card does it at 60 frames
/// per second without load on the processor; without a card for it the
/// processor encodes 30, which older computers keep up with too.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoder {
    /// NVENC of an NVIDIA card with NVIDIA's own driver.
    Nvidia,
    Processor,
}

impl Encoder {
    /// NVIDIA's driver (not nouveau) makes `/dev/nvidiactl`. Whether the
    /// card really encodes shows only when it starts; the shell then
    /// falls back to [`Encoder::Processor`].
    pub fn detect() -> Self {
        if Path::new("/dev/nvidiactl").exists() {
            Encoder::Nvidia
        } else {
            Encoder::Processor
        }
    }

    /// Frames per second.
    pub fn frame_rate(self) -> u32 {
        match self {
            Encoder::Nvidia => 60,
            Encoder::Processor => 30,
        }
    }

    /// Codec and its parameters: constant quality, H.264 in both.
    fn args(self) -> &'static [&'static str] {
        match self {
            Encoder::Nvidia => &[
                "-c",
                "h264_nvenc",
                "-p",
                "preset=p5",
                "-p",
                "rc=vbr",
                "-p",
                "cq=20",
                "-p",
                "b=0",
            ],
            Encoder::Processor => &["-c", "libx264", "-p", "preset=veryfast", "-p", "crf=23"],
        }
    }
}

/// The recorder's arguments: the whole `output` for a screen, else the
/// region; H.264 in yuv420p (plays everywhere) at a constant
/// frame rate, and AAC sound from the default output when `audio`.
/// SIGINT ends the recording cleanly. Frames are taken without waiting
/// for damage (`-D`): with damage, wf-recorder ends only at the next
/// change on screen, and a still screen kept it running after Print.
pub fn recorder_args(
    what: Start,
    output: &str,
    region: Region,
    audio: bool,
    encoder: Encoder,
    file: &Path,
) -> Vec<String> {
    let mut args: Vec<String> = Vec::new();
    if what == Start::Screen {
        args.extend(["-o".into(), output.to_string()]);
    } else {
        args.extend([
            "-g".into(),
            format!("{},{} {}x{}", region.x, region.y, region.w, region.h),
        ]);
    }
    args.extend(["-D".into(), "-r".into(), encoder.frame_rate().to_string()]);
    args.extend(encoder.args().iter().map(|a| a.to_string()));
    args.extend(["-x".into(), "yuv420p".into()]);
    if audio {
        args.push(format!("--audio={SYSTEM_SOUND}"));
        args.extend(["-C".into(), "aac".into()]);
    }
    // A file of the same second is replaced instead of a question on a
    // terminal nobody sees.
    args.push("-y".into());
    args.extend(["-f".into(), file.display().to_string()]);
    args
}

/// A local time, as far as the file names need it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stamp {
    pub year: i32,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

impl Stamp {
    pub fn now() -> Option<Stamp> {
        // SAFETY: time and localtime_r get valid pointers; the result is
        // checked for null before it is read.
        unsafe {
            let now = libc::time(std::ptr::null_mut());
            let mut tm = std::mem::zeroed::<libc::tm>();
            if libc::localtime_r(&now, &mut tm).is_null() {
                return None;
            }
            Some(Stamp {
                year: tm.tm_year + 1900,
                month: (tm.tm_mon + 1) as u8,
                day: tm.tm_mday as u8,
                hour: tm.tm_hour as u8,
                minute: tm.tm_min as u8,
                second: tm.tm_sec as u8,
            })
        }
    }
}

/// `pattern` with `~/` as `home` and `%Y %m %d %H %M %S %%` filled in, as
/// niri does for its `screenshot-path`. Other `%` sequences stay as they
/// are.
pub fn expand(pattern: &str, stamp: Stamp, home: &Path) -> PathBuf {
    let mut out = String::with_capacity(pattern.len() + 8);
    let mut chars = pattern.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        let _ = match chars.peek() {
            Some('Y') => write!(out, "{:04}", stamp.year),
            Some('m') => write!(out, "{:02}", stamp.month),
            Some('d') => write!(out, "{:02}", stamp.day),
            Some('H') => write!(out, "{:02}", stamp.hour),
            Some('M') => write!(out, "{:02}", stamp.minute),
            Some('S') => write!(out, "{:02}", stamp.second),
            Some('%') => write!(out, "%"),
            _ => {
                out.push('%');
                continue;
            }
        };
        chars.next();
    }
    match out.strip_prefix("~/") {
        Some(rest) => home.join(rest),
        None => PathBuf::from(out),
    }
}

#[cfg(test)]
#[path = "screenshot_tests.rs"]
mod tests;
