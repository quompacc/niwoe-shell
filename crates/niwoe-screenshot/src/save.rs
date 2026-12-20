//! The photo as a PNG file, named like niri's own screenshots
//! (`screenshot-path` in niri's configuration).

use std::io::{self, Write};
use std::path::{Path, PathBuf};

use niwoe_ctl::screenshot::{expand, Stamp, PHOTO_PATTERN};

/// Straight RGBA rows as PNG bytes.
pub fn encode_png(width: u32, height: u32, rgba: &[u8]) -> io::Result<Vec<u8>> {
    let mut out = Vec::with_capacity(rgba.len() / 2);
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Fast);
        let mut writer = encoder.write_header().map_err(io::Error::other)?;
        writer.write_image_data(rgba).map_err(io::Error::other)?;
    }
    Ok(out)
}

/// niri's `screenshot-path` from the text of its configuration: the first
/// top-level `screenshot-path "…"`; `None` when there is none or it is
/// `null` (niri then saves nothing; NIWOE still does, with its pattern).
pub fn pattern_from_config(text: &str) -> Option<String> {
    let nodes = niwoe_niri::kdl::parse(text).ok()?;
    nodes
        .iter()
        .find(|n| n.name == "screenshot-path")
        .and_then(|n| n.args.first())
        .and_then(|v| v.text())
        .filter(|p| !p.trim().is_empty())
        .map(str::to_string)
}

/// The pattern niri uses for this user, or NIWOE's.
pub fn photo_pattern() -> String {
    niwoe_niri::config::config_dir()
        .and_then(|dir| std::fs::read_to_string(dir.join("config.kdl")).ok())
        .and_then(|text| pattern_from_config(&text))
        .unwrap_or_else(|| PHOTO_PATTERN.to_string())
}

/// The file for a photo taken now.
pub fn photo_path(pattern: &str, home: &Path) -> Option<PathBuf> {
    let path = expand(pattern, Stamp::now()?, home);
    path.is_absolute().then_some(path)
}

/// Write `bytes` to `path`, creating its folder; an existing file of the
/// same second is not overwritten, a suffix " (2)" … is added instead.
pub fn write_new(path: &Path, bytes: &[u8]) -> io::Result<PathBuf> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned());
    let ext = path.extension().map(|s| s.to_string_lossy().into_owned());
    for n in 1..100 {
        let candidate = if n == 1 {
            path.to_path_buf()
        } else {
            let name = match (&stem, &ext) {
                (Some(stem), Some(ext)) => format!("{stem} ({n}).{ext}"),
                (Some(stem), None) => format!("{stem} ({n})"),
                _ => return Err(io::Error::other("no file name")),
            };
            path.with_file_name(name)
        };
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(mut file) => {
                file.write_all(bytes)?;
                return Ok(candidate);
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::other("too many files of the same second"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pattern_comes_from_niris_config() {
        let text = "input { }\nscreenshot-path \"~/Fotos/%Y.png\"\n";
        assert_eq!(pattern_from_config(text).as_deref(), Some("~/Fotos/%Y.png"));
        assert_eq!(pattern_from_config("screenshot-path null\n"), None);
        assert_eq!(pattern_from_config("binds { }\n"), None);
    }

    #[test]
    fn files_are_never_overwritten() {
        let dir = std::env::temp_dir().join(format!("niwoe-shot-{}", std::process::id()));
        let path = dir.join("sub/Bild.png");
        let first = write_new(&path, b"a").unwrap();
        let second = write_new(&path, b"b").unwrap();
        assert_eq!(first, path);
        assert_eq!(second, dir.join("sub/Bild (2).png"));
        assert_eq!(std::fs::read(&first).unwrap(), b"a");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn png_bytes_start_with_the_signature() {
        let png = encode_png(2, 1, &[1, 2, 3, 255, 4, 5, 6, 255]).unwrap();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    }
}
