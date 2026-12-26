//! Reading what a window shows, on threads of its own.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::Receiver;

use niwoe_folder::preview::{self, Preview};
use smithay_client_toolkit::reexports::calloop::channel::Sender;

use super::{in_thread, Got};
use crate::app::Picture;
use crate::paper::Wanted;
use crate::{file, office, pdf, solid};

/// The longer side pictures of a page are read at.
pub const PICTURE_PX: u32 = 1536;

/// For a PDF the size of the first page comes ahead.
pub fn load(path: PathBuf, got: Sender<Got>) -> Option<Receiver<(f32, f32)>> {
    if solid::is(&path) {
        in_thread("load", move || {
            drop(got.send(Got::Solid(solid::open(&path))))
        });
        return None;
    }
    if office::is(&path) {
        in_thread("load", move || {
            drop(got.send(Got::Office(office::open(&path))))
        });
        return None;
    }
    if !pdf::is(&path) {
        in_thread("load", move || {
            drop(got.send(Got::Loaded(file::load(&path))))
        });
        return None;
    }
    let (first, size) = std::sync::mpsc::channel();
    in_thread("load", move || {
        if let Some(size) = pdf::first(&path) {
            let _ = first.send(size);
        }
        drop(got.send(Got::Opened(pdf::open(&path))))
    });
    Some(size)
}

/// A picture of the page, from this machine only.
pub fn picture(path: Option<&Path>) -> Picture {
    let Some((path, meta)) = path.and_then(|p| Some((p, std::fs::metadata(p).ok()?))) else {
        return Picture::Missing;
    };
    let name = path.to_string_lossy().to_ascii_lowercase();
    let mime = match name.rsplit('.').next() {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("svg") => "image/svg+xml",
        _ => return Picture::Missing,
    };
    match preview::make(path, mime, 0, meta.len(), PICTURE_PX) {
        Preview::Image {
            image,
            width,
            height,
        } if width > 0 && height > 0 => Picture::There(image, width as f32, height as f32),
        _ => Picture::Missing,
    }
}

/// A picture out of the document itself, as large as it is there.
pub fn own_picture(wanted: &Wanted) -> Picture {
    let Some(image) = office::picture(&wanted.path, &wanted.name) else {
        return Picture::Missing;
    };
    let own = (image.width() as f32, image.height() as f32);
    let (w, h) = wanted.size.unwrap_or(own);
    Picture::There(image, w, h)
}

/// How a file that a page links to is opened: texts here, everything else
/// is shown in its folder. Nothing is started by a click in a text.
pub fn opener(path: &Path) -> Option<Command> {
    let meta = std::fs::metadata(path).ok()?;
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let text = meta.is_file()
        && (pdf::is(path) || solid::is(path) || office::is(path) || file::load(path).is_ok());
    if text && !name.ends_with(".desktop") {
        let own = std::env::current_exe().unwrap_or_else(|_| "niwoe-preview".into());
        let mut command = Command::new(own);
        command.arg("--").arg(path);
        return Some(command);
    }
    let mut command = Command::new("niwoe-files");
    if !meta.is_dir() {
        command.arg("--select");
    }
    command.arg(path);
    Some(command)
}
