//! The pointers of a cursor theme (Xcursor): where a shape lies, following
//! what the theme inherits, and its picture in the size asked for. Animated
//! ones show their first frame. Everything read is bounded.

use std::collections::HashSet;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use tiny_skia::{IntSize, Pixmap};

const FILE_LIMIT: usize = 4 * 1024 * 1024;
const METADATA_LIMIT: usize = 16 * 1024;
const INHERITANCE_LIMIT: usize = 8;
const IMAGE_TYPE: u32 = 0xfffd_0002;
const TOC_LIMIT: usize = 4096;
/// Enough for the largest size of the settings on a finely drawn screen.
const RASTER_LIMIT: u32 = 256;

/// The picture of a pointer, blue first in memory and premultiplied.
pub struct Shape {
    pub image: Pixmap,
    /// The pixel that points.
    pub hotspot: (u32, u32),
}

impl Shape {
    /// The picture of a file nearest to `size`.
    pub fn load(path: &Path, size: u32) -> Option<Self> {
        first_nearest_frame(&read_bounded(path, FILE_LIMIT)?, size)
    }
}

/// The file of the first of these names a theme, or one it inherits, has.
pub fn find(roots: &[PathBuf], theme: &str, names: &[&str]) -> Option<PathBuf> {
    names
        .iter()
        .find_map(|name| find_icon(roots, theme, name, &mut HashSet::new()))
}

fn word(bytes: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        bytes.get(offset..offset.checked_add(4)?)?.try_into().ok()?,
    ))
}

/// One picture of a file: how far its size is from the wanted one, its
/// size, its hotspot, its pixels.
type Found<'a> = (u32, (u32, u32), (u32, u32), &'a [u8]);

fn first_nearest_frame(bytes: &[u8], size: u32) -> Option<Shape> {
    if bytes.get(..4)? != b"Xcur" {
        return None;
    }
    let header = word(bytes, 4)? as usize;
    let count = word(bytes, 12)? as usize;
    if header < 16 || count > TOC_LIMIT {
        return None;
    }
    bytes.get(header..header.checked_add(count.checked_mul(12)?)?)?;
    let mut nearest: Option<Found> = None;
    for index in 0..count {
        let toc = header + index * 12;
        if word(bytes, toc)? != IMAGE_TYPE {
            continue;
        }
        let pos = word(bytes, toc + 8)? as usize;
        let frame = bytes.get(pos..)?;
        if word(frame, 0)? != 36 || word(frame, 4)? != IMAGE_TYPE || word(frame, 12)? != 1 {
            return None;
        }
        let nominal = word(frame, 8)?;
        let width = word(frame, 16)?;
        let height = word(frame, 20)?;
        if width == 0
            || height == 0
            || width > 0x7fff
            || height > 0x7fff
            || word(frame, 24)? > width
            || word(frame, 28)? > height
        {
            return None;
        }
        let length = (width as usize)
            .checked_mul(height as usize)?
            .checked_mul(4)?;
        let pixels = frame.get(36..36usize.checked_add(length)?)?;
        let distance = nominal.abs_diff(size);
        if nearest.as_ref().is_none_or(|(best, ..)| distance < *best) {
            let hotspot = (word(frame, 24)?, word(frame, 28)?);
            nearest = Some((distance, (width, height), hotspot, pixels));
        }
    }
    let (_, (width, height), hotspot, pixels) = nearest?;
    if width > RASTER_LIMIT || height > RASTER_LIMIT {
        return None;
    }
    let image = Pixmap::from_vec(pixels.to_vec(), IntSize::from_wh(width, height)?)?;
    Some(Shape { image, hotspot })
}

/// Where themes lie.
pub fn theme_roots() -> Vec<PathBuf> {
    if let Some(path) = std::env::var_os("XCURSOR_PATH") {
        return std::env::split_paths(&path).collect();
    }
    let home = std::env::var("HOME").unwrap_or_default();
    vec![
        PathBuf::from(home).join(".local/share/icons"),
        PathBuf::from("/usr/share/icons"),
        PathBuf::from("/usr/share/cursors/xorg-x11"),
    ]
}

fn read_bounded(path: &Path, limit: usize) -> Option<Vec<u8>> {
    let file = File::open(path).ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(limit as u64 + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() <= limit).then_some(bytes)
}

/// The descriptions of a theme.
pub fn metadata(roots: &[PathBuf], theme: &str) -> Vec<String> {
    roots
        .iter()
        .filter_map(|root| {
            String::from_utf8(read_bounded(
                &root.join(theme).join("index.theme"),
                METADATA_LIMIT,
            )?)
            .ok()
        })
        .collect()
}

fn find_icon(
    roots: &[PathBuf],
    theme: &str,
    icon: &str,
    visited: &mut HashSet<String>,
) -> Option<PathBuf> {
    if visited.len() >= INHERITANCE_LIMIT || !visited.insert(theme.to_string()) {
        return None;
    }
    for root in roots {
        let path = root.join(theme).join("cursors").join(icon);
        if path.is_file() {
            return Some(path);
        }
    }
    for text in metadata(roots, theme) {
        let inherited = text
            .lines()
            .filter_map(|line| {
                line.strip_prefix("Inherits")?
                    .trim_start()
                    .strip_prefix('=')?
                    .split([',', ';', ' ', '\t'])
                    .find(|name| !name.is_empty())
            })
            .next()
            .unwrap_or("default");
        if let Some(path) = find_icon(roots, inherited, icon, visited) {
            return Some(path);
        }
    }
    if theme != "default" {
        return find_icon(roots, "default", icon, visited);
    }
    None
}

#[cfg(test)]
#[path = "cursor_tests.rs"]
mod tests;
