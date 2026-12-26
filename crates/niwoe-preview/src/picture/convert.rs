//! Formats the preview has no decoder for: ffmpeg (GIF, BMP, TIFF, JPEG XL)
//! and heif-dec (HEIC of phones, AVIF) read them, each in a sandbox
//! (`sandbox.rs`) that holds nothing but this file, with a fixed format and
//! limits on time and memory.

use std::io::{BufRead, Read};
use std::path::Path;
use std::sync::Arc;

use crate::picture::decode::{raster, Frame, Picture, MAX_BYTES, MAX_PIXELS};
use crate::picture::raster::Raster;
use crate::sandbox::{boxed, run, FILE};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Gif,
    Bmp,
    Tiff,
    Jxl,
    Heif,
}

/// Seconds of computing and bytes of memory a converter may use.
const CPU_SECONDS: u64 = 30;
const MEMORY: u64 = 6 << 30;
/// A moving picture is read at this rate; its pauses are multiples of it.
const RATE: u32 = 25;
/// What a moving picture may take in memory; the rest is left out.
const MAX_MOVING: usize = 512 << 20;
const MAX_SECONDS: &str = "120";

pub fn load(path: &Path, tool: Tool) -> Option<Picture> {
    match tool {
        Tool::Gif => ffmpeg(path, "gif", true),
        Tool::Bmp => ffmpeg(path, "bmp_pipe", false),
        Tool::Tiff => ffmpeg(path, "tiff_pipe", false),
        Tool::Jxl => ffmpeg(path, "jpegxl_pipe", false),
        Tool::Heif => heif(path),
    }
}

/// Only its first picture.
pub fn still(path: &Path, tool: Tool) -> Option<Picture> {
    match tool {
        Tool::Gif => ffmpeg(path, "gif", false),
        _ => load(path, tool),
    }
}

/// Seconds into a film its picture is from; a short one gives its first.
const INTO: [&str; 2] = ["3", "0"];

pub fn film(path: &Path, px: u32) -> Option<Picture> {
    INTO.iter().find_map(|into| {
        let mut command = boxed(path, "ffmpeg", CPU_SECONDS, MEMORY)?;
        command
            .args(["-nostdin", "-v", "error", "-threads", "2"])
            .args(["-protocol_whitelist", "file,pipe", "-ss", into, "-i"])
            .arg(format!("file:{FILE}"))
            .args(["-an", "-sn", "-dn", "-frames:v", "1", "-vf"])
            .arg(format!(
                "scale=w='min({px},iw)':h='min({px},ih)':force_original_aspect_ratio=decrease"
            ))
            .args(["-pix_fmt", "rgba", "-c:v", "pam", "-f", "image2pipe", "-"]);
        let (_running, mut out) = run(command)?;
        frames(&mut out)
    })
}

fn ffmpeg(path: &Path, format: &str, moving: bool) -> Option<Picture> {
    let mut command = boxed(path, "ffmpeg", CPU_SECONDS, MEMORY)?;
    command
        .args(["-nostdin", "-v", "error", "-threads", "2"])
        .args(["-protocol_whitelist", "file,pipe", "-f", format, "-i"])
        .arg(format!("file:{FILE}"));
    if moving {
        command.args(["-vf", &format!("fps={RATE}"), "-t", MAX_SECONDS]);
    } else {
        command.args(["-frames:v", "1"]);
    }
    command.args(["-pix_fmt", "rgba", "-c:v", "pam", "-f", "image2pipe", "-"]);
    // Stops with `running` when it has more to say than is wanted.
    let (_running, mut out) = run(command)?;
    frames(&mut out)
}

/// PAM pictures one after the other. Equal neighbours become one that
/// stays longer.
fn frames(out: &mut impl BufRead) -> Option<Picture> {
    let ms = 1000 / RATE;
    let mut size = (0, 0);
    let mut held = 0;
    let mut frames: Vec<Frame> = Vec::new();
    while let Some((own, raster)) = pam(out) {
        if frames.is_empty() {
            size = own;
        } else if own != size {
            break;
        }
        match frames.last_mut() {
            Some(last) if *last.raster == raster => last.ms += ms,
            _ => {
                held += raster.data.len();
                frames.push(Frame {
                    raster: Arc::new(raster),
                    ms,
                });
                if held > MAX_MOVING {
                    break;
                }
            }
        }
    }
    (!frames.is_empty()).then_some(Picture {
        frames,
        size,
        vector: false,
    })
}

/// The next PAM (RGBA, 8 bit): lines of names and values, then the pixels.
fn pam(out: &mut impl BufRead) -> Option<((u32, u32), Raster)> {
    let (mut w, mut h) = (0u32, 0u32);
    let mut line = String::new();
    loop {
        line.clear();
        if out.by_ref().take(128).read_line(&mut line).ok()? == 0 {
            return None;
        }
        match line.trim_end().split_once(' ') {
            Some(("WIDTH", v)) => w = v.parse().ok()?,
            Some(("HEIGHT", v)) => h = v.parse().ok()?,
            Some(("DEPTH", v)) if v != "4" => return None,
            Some(("MAXVAL", v)) if v != "255" => return None,
            None if line.trim_end() == "ENDHDR" => break,
            _ => {}
        }
    }
    if w == 0 || h == 0 || u64::from(w) * u64::from(h) > MAX_PIXELS {
        return None;
    }
    let mut data = vec![0; w as usize * h as usize * 4];
    out.read_exact(&mut data).ok()?;
    Some(((w, h), Raster::from_rgba(w, h, data)?))
}

/// heif-dec writes only to a file named by its format: one in the
/// sandbox's own memory, handed out from there.
fn heif(path: &Path) -> Option<Picture> {
    let mut command = boxed(path, "sh", CPU_SECONDS, MEMORY)?;
    command
        .arg("-c")
        .arg(r#"heif-dec --quiet -- "$0" /tmp/out.png >/dev/null && exec cat /tmp/out.png"#)
        .arg(FILE);
    let (_running, out) = run(command)?;
    let mut png = Vec::new();
    out.take(MAX_BYTES).read_to_end(&mut png).ok()?;
    raster(std::io::Cursor::new(png), image::ImageFormat::Png)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(level: u8) -> Vec<u8> {
        let mut out =
            b"P7\nWIDTH 2\nHEIGHT 1\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR\n".to_vec();
        out.extend([level, level, level, 255].repeat(2));
        out
    }

    #[test]
    fn equal_neighbours_become_one_longer_frame() {
        let stream = [one(1), one(1), one(1), one(9), b"P7\nWIDTH 2".to_vec()].concat();
        let p = frames(&mut stream.as_slice()).unwrap();
        assert_eq!(p.size, (2, 1));
        assert_eq!(p.frames.iter().map(|f| f.ms).collect::<Vec<_>>(), [120, 40]);
        assert!(frames(&mut b"garbage".as_slice()).is_none());
        let wrong = b"P7\nWIDTH 99999999\nHEIGHT 99999999\nENDHDR\n";
        assert!(frames(&mut wrong.as_slice()).is_none());
    }

    /// Only where ffmpeg is installed (the package depends on it).
    #[test]
    fn ffmpeg_reads_what_it_should_and_nothing_else() {
        let name = format!("niwoe-picture-{}.bmp", std::process::id());
        let path = std::env::temp_dir().join(name);
        let made = std::process::Command::new("ffmpeg")
            .args(["-nostdin", "-v", "error", "-y", "-f", "lavfi", "-i"])
            .args(["color=red:s=6x4", "-frames:v", "1"])
            .arg(&path)
            .status();
        if !made.is_ok_and(|s| s.success()) {
            eprintln!("left out: ffmpeg is missing here");
            return;
        }
        // A machine that only builds may forbid sandboxes.
        let sandbox = boxed(&path, "true", 5, MEMORY).unwrap().status();
        if !sandbox.is_ok_and(|s| s.success()) {
            eprintln!("left out: bwrap may not run here");
            return;
        }
        let p = load(&path, Tool::Bmp).unwrap();
        assert_eq!(p.size, (6, 4));
        assert!(p.frames[0].raster.data[2] > 240);
        assert!(load(&path, Tool::Gif).is_none());
        std::fs::remove_file(path).unwrap();
    }
}
