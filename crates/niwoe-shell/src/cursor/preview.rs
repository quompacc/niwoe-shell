//! Static first-frame previews, matching the compositor's icon/size lookup.
//! One bounded worker on entry/size change; unchanged files share an Arc.
pub(super) use niwoe_ui::cursor::theme_roots;
use niwoe_ui::cursor::{find, metadata, Shape};
use std::{path::PathBuf, sync::Arc, time::SystemTime};
use tiny_skia::Pixmap;

#[cfg(test)]
mod tests;

pub(crate) struct CursorRequest {
    pub themes: Vec<String>,
    pub size: u32,
    pub previous: CursorPreviews,
}

#[derive(Clone, Default)]
pub(crate) struct CursorPreviews {
    pub themes: Vec<String>,
    pub size: u32,
    pub entries: Vec<CursorPreview>,
}

#[derive(Clone)]
pub(crate) struct CursorPreview {
    pub label: String,
    pub image: Option<Arc<Pixmap>>,
    identity: Option<FileIdentity>,
}

#[derive(Clone, PartialEq, Eq)]
struct FileIdentity {
    path: PathBuf,
    length: u64,
    modified: SystemTime,
}

impl CursorPreviews {
    pub fn matches(&self, themes: &[String], size: u32) -> bool {
        self.themes == themes && self.size == size
    }

    pub fn load(themes: Vec<String>, size: u32, previous: Self) -> Self {
        Self::load_in_roots(themes, size, previous, &theme_roots())
    }

    fn load_in_roots(
        mut themes: Vec<String>,
        size: u32,
        previous: Self,
        roots: &[PathBuf],
    ) -> Self {
        themes.truncate(super::CURSOR_THEME_WIDGET_IDS.len());
        let entries = themes
            .iter()
            .map(|theme| {
                let path = find(roots, theme, &["left_ptr", "default", "arrow"]);
                let identity = path.and_then(|path| {
                    let metadata = path.metadata().ok()?;
                    Some(FileIdentity {
                        path,
                        length: metadata.len(),
                        modified: metadata.modified().ok()?,
                    })
                });
                let old = previous
                    .themes
                    .iter()
                    .position(|name| name == theme)
                    .and_then(|i| previous.entries.get(i));
                let image = if previous.size == size
                    && identity.is_some()
                    && old.is_some_and(|entry| entry.identity == identity)
                {
                    old.and_then(|entry| entry.image.clone())
                } else {
                    identity.as_ref().and_then(|key| {
                        let shape = Shape::load(&key.path, size)?;
                        Some(Arc::new(visible(&shape.image).unwrap_or(shape.image)))
                    })
                };
                CursorPreview {
                    label: theme_label(roots, theme),
                    image,
                    identity,
                }
            })
            .collect();
        Self {
            themes,
            size,
            entries,
        }
    }
}

/// The part of a picture that shows something: pointers lie in a corner of
/// theirs and would not stand in the middle of the tile.
fn visible(image: &Pixmap) -> Option<Pixmap> {
    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
    for (i, pixel) in (0..).zip(image.pixels()) {
        if pixel.alpha() > 0 {
            let (x, y) = (i % image.width(), i / image.width());
            (x0, y0) = (x0.min(x), y0.min(y));
            (x1, y1) = (x1.max(x + 1), y1.max(y + 1));
        }
    }
    let (w, h) = (x1.checked_sub(x0)?, y1.checked_sub(y0)?);
    image.clone_rect(tiny_skia::IntRect::from_xywh(x0 as i32, y0 as i32, w, h)?)
}

fn theme_label(roots: &[PathBuf], theme: &str) -> String {
    for text in metadata(roots, theme) {
        let mut in_section = false;
        let mut name = None;
        let mut localized = None;
        for line in text.lines().map(str::trim) {
            if line.starts_with('[') {
                in_section = line == "[Icon Theme]";
            }
            if !in_section {
                continue;
            }
            if let Some(value) = line.strip_prefix("Name[de]=") {
                localized = Some(value.trim());
            }
            if let Some(value) = line.strip_prefix("Name=") {
                name = Some(value.trim());
            }
        }
        if let Some(label) = localized.or(name).filter(|s| !s.is_empty()) {
            return label.to_string();
        }
    }
    theme.replace('_', " ")
}
