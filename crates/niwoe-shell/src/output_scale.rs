//! The scales of the monitors the shell draws for, and pictures for them.
//!
//! Icons, previews and tray pictures are decoded away from drawing. They are
//! prepared for the scales in use; a draw takes the raster for its own scale
//! and falls back to the plain one until the right one is loaded.

use std::sync::{Mutex, PoisonError};

use niwoe_ui::scale::{self, Scale};

use crate::icons::{icon_image_to_pixmap, IconCache};

/// Every scale a surface has had, 1 first. Monitors have few of them, so
/// none is dropped.
static IN_USE: Mutex<Vec<Scale>> = Mutex::new(Vec::new());

/// A surface has this scale. True when it is a new one: icons are missing.
pub(crate) fn note(scale: Scale) -> bool {
    let mut scales = IN_USE.lock().unwrap_or_else(PoisonError::into_inner);
    if scale == Scale::ONE || scales.contains(&scale) {
        return false;
    }
    scales.push(scale);
    true
}

/// The scale to decode single pictures for.
pub(crate) fn largest() -> Scale {
    let scales = IN_USE.lock().unwrap_or_else(PoisonError::into_inner);
    scales
        .iter()
        .copied()
        .max_by_key(|s| s.steps())
        .map_or(Scale::ONE, |s| {
            Scale::from_steps(s.steps().max(Scale::ONE.steps()))
        })
}

/// The raster sizes for icons of these logical sizes, each once.
pub(crate) fn icon_sizes(sizes: &[u32]) -> Vec<u32> {
    sizes_at(
        sizes,
        &IN_USE.lock().unwrap_or_else(PoisonError::into_inner),
    )
}

fn sizes_at(sizes: &[u32], scales: &[Scale]) -> Vec<u32> {
    let mut out = sizes.to_vec();
    out.extend(scales.iter().flat_map(|s| sizes.iter().map(|v| s.len(*v))));
    out.sort_unstable();
    out.dedup();
    out
}

/// Load the icons `names` for a logical `size` at every scale in use.
pub(crate) fn warm(cache: &mut IconCache, names: &[&str], size: u32) {
    for size in icon_sizes(&[size]) {
        cache.warm(names, size);
    }
}

/// The icon `name` for a logical `size` at the scale of this draw.
pub(crate) fn icon(cache: &IconCache, name: &str, size: u32) -> Option<tiny_skia::Pixmap> {
    cache
        .lookup(name, scale::len(size))
        .or_else(|| cache.lookup(name, size))
        .and_then(icon_image_to_pixmap)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_raster_size_is_loaded_once() {
        let scales = [Scale::ONE, Scale::whole(2), Scale::from_steps(180)];
        assert_eq!(sizes_at(&[16, 32], &scales), [16, 24, 32, 48, 64]);
        assert_eq!(sizes_at(&[22], &[]), [22]);
    }
}
