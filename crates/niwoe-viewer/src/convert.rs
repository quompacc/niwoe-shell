//! Formats the viewer has no decoder for: ffmpeg (GIF, BMP, TIFF, JPEG XL)
//! and heif-dec (HEIC of phones, AVIF) read them as processes of their own.
//! A broken file can bring down only that process; it gets a fixed format,
//! no network protocol, and limits on time and memory.

use std::io::{BufRead, BufReader, Read};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;

use crate::decode::{raster, Frame, Picture, MAX_PIXELS};
use crate::raster::Raster;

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

/// `program` with nothing of ours open and within its limits.
fn command(program: &str) -> Command {
    let mut command = Command::new(program);
    command.stdin(Stdio::null()).stderr(Stdio::null());
    // SAFETY: setrlimit is async-signal-safe and touches no memory of the
    // parent.
    unsafe {
        command.pre_exec(|| {
            for (what, most) in [
                (libc::RLIMIT_CPU, CPU_SECONDS),
                (libc::RLIMIT_AS, MEMORY),
                (libc::RLIMIT_CORE, 0),
            ] {
                let limit = libc::rlimit {
                    rlim_cur: most,
                    rlim_max: most,
                };
                libc::setrlimit(what, &limit);
            }
            Ok(())
        });
    }
    command
}

fn ffmpeg(path: &Path, format: &str, moving: bool) -> Option<Picture> {
    let mut input = std::ffi::OsString::from("file:");
    input.push(std::path::absolute(path).ok()?);
    let mut command = command("ffmpeg");
    command
        .args(["-nostdin", "-v", "error", "-threads", "2"])
        .args(["-protocol_whitelist", "file,pipe", "-f", format, "-i"])
        .arg(input);
    if moving {
        command.args(["-vf", &format!("fps={RATE}"), "-t", MAX_SECONDS]);
    } else {
        command.args(["-frames:v", "1"]);
    }
    command
        .args(["-pix_fmt", "rgba", "-c:v", "pam", "-f", "image2pipe", "-"])
        .stdout(Stdio::piped());
    let mut child = command
        .spawn()
        .inspect_err(|e| tracing::warn!("ffmpeg: {e}"))
        .ok()?;
    let mut out = BufReader::with_capacity(1 << 20, child.stdout.take()?);
    let picture = frames(&mut out);
    // Stops one that has more to say than is wanted.
    let _ = child.kill();
    let _ = child.wait();
    picture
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

/// heif-dec writes only to a file named by its format: a private one in
/// the session's memory-backed folder, gone when read.
fn heif(path: &Path) -> Option<Picture> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())?;
    let target = dir.join(format!("niwoe-viewer-{}.png", std::process::id()));
    let status = command("heif-dec")
        .arg("--quiet")
        .arg("--")
        .arg(std::path::absolute(path).ok()?)
        .arg(&target)
        .stdout(Stdio::null())
        .status()
        .inspect_err(|e| tracing::warn!("heif-dec: {e}"));
    let picture = status
        .is_ok_and(|s| s.success())
        .then(|| raster(&target, image::ImageFormat::Png))
        .flatten();
    let _ = std::fs::remove_file(target);
    picture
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
        let name = format!("niwoe-viewer-{}.bmp", std::process::id());
        let path = std::env::temp_dir().join(name);
        let made = Command::new("ffmpeg")
            .args(["-nostdin", "-v", "error", "-y", "-f", "lavfi", "-i"])
            .args(["color=red:s=6x4", "-frames:v", "1"])
            .arg(&path)
            .status();
        if !made.is_ok_and(|s| s.success()) {
            return;
        }
        let p = load(&path, Tool::Bmp).unwrap();
        assert_eq!(p.size, (6, 4));
        assert!(p.frames[0].raster.data[2] > 240);
        assert!(load(&path, Tool::Gif).is_none());
        std::fs::remove_file(path).unwrap();
    }
}
