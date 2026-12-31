//! `niwoe-preview --picture <px> <target> <file>`: one small picture of a
//! file as a PNG, without a window. The file manager
//! shows it (`system/preview/niwoe-preview.thumbnailer`), and so does
//! `crate::outside`.

use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use crate::thumb::{self, Thumb};
use niwoe_scene::Style;
use niwoe_ui::Scale;
use tiny_skia::Pixmap;

use crate::app::{App, M};
use crate::faces::Faces;
use crate::raster::{self, Room, Shot};
use crate::{file, model, office, pdf, picture, solid};

/// The memory that is enough for one picture.
pub const MEMORY: u64 = 3 << 30;
/// The largest picture that is made.
const MOST: u32 = 4096;
/// Width and height of a page that has no paper of its own.
const PAGE: (f32, f32) = (620.0, 877.0);
/// A table is wide.
const TABLE: (f32, f32) = (760.0, 570.0);

/// The rest of the command line. Whether it worked.
pub fn run(mut args: impl Iterator<Item = std::ffi::OsString>) -> bool {
    let px = args.next().and_then(|a| a.to_str()?.parse::<u32>().ok());
    let (Some(px), Some(target), Some(path)) = (px, args.next(), args.next()) else {
        return false;
    };
    let made = make(Path::new(&path), px.clamp(16, MOST));
    made.is_some_and(|t| write(&PathBuf::from(target), &t).is_ok())
}

/// Only the user can read it, and nothing that is there is replaced.
fn write(target: &Path, made: &Thumb) -> std::io::Result<()> {
    let bytes = thumb::encode(made).map_err(std::io::Error::other)?;
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(target)?
        .write_all(&bytes)
}

fn make(path: &Path, px: u32) -> Option<Thumb> {
    if !std::fs::metadata(path).is_ok_and(|m| m.is_file()) {
        return None;
    }
    let without = |image| Thumb {
        image,
        size: (0, 0),
    };
    if solid::is(path) {
        return body(path, px).map(without);
    }
    if office::is(path) {
        return page(path, px).map(without);
    }
    if pdf::is(path) {
        let (w, h) = pdf::first(path)?;
        return pdf::draw(path, 0, px as f32 / w.max(h).max(1.0)).map(without);
    }
    if let Some((image, size)) = picture::still(path, px) {
        return Some(Thumb { image, size });
    }
    let name = path.to_string_lossy().to_ascii_lowercase();
    if [".md", ".markdown"].iter().any(|e| name.ends_with(e)) {
        return page(path, px).map(without);
    }
    picture::out_of_film(path, px).map(without)
}

fn body(path: &Path, px: u32) -> Option<Pixmap> {
    let solid = solid::open(path).ok()?.solid;
    let view = model::START;
    let reach = raster::reach(&solid, &view).max(M.solid_least);
    let half = px as f32 / 2.0;
    let shot = Shot {
        view,
        size: (px, px),
        radius: half * M.solid_share / reach,
        middle: (half, half),
        smooth: 2,
    };
    // Seen on light and on dark ground.
    let ink = niwoe_tokens::Preview::body_ink(Style::load("dark").palette);
    let still = AtomicBool::new(false);
    raster::draw(&solid, &shot, ink, &mut Room::default(), &still)
}

/// A text as the page it is shown as, on light paper.
fn page(path: &Path, px: u32) -> Option<Pixmap> {
    let config = niwoe_config::NiwoeConfig::load();
    config.apply();
    let (_, font) = Style::load_with_font("light", config.general.access);
    niwoe_scene::fonts::load(&font);
    let mut app = App::new(Some(path.to_owned()), Faces::load(&font)?);
    if office::is(path) {
        app.opened_office(office::open(path));
    } else {
        app.loaded(file::load(path));
    }
    drawn(&mut app, px)
}

pub fn drawn(app: &mut App, px: u32) -> Option<Pixmap> {
    if !app.ready() {
        return None;
    }
    let (w, h) = if app.book.is_some() { TABLE } else { PAGE };
    // The room of the bar, which is not there, is cut off a table.
    let bar = if app.book.is_some() { M.grid_top } else { 0 };
    let steps = (px as f32 / w.max(h) * 120.0).round().max(12.0) as u32;
    let scale = Scale::from_steps(steps);
    let _scale = niwoe_ui::scale::enter(scale);
    app.rescale(scale);
    app.resize(w, h + bar as f32);
    app.told = None;
    for (address, path) in app.wanted() {
        let picture = match app.wanted_picture(&address) {
            Some(own) => crate::ui::own_picture(&own),
            None => crate::ui::picture(path.as_deref()),
        };
        app.pictured(address, picture);
    }
    let whole = (scale.len(w as u32), scale.len(h as u32 + bar as u32));
    let mut bytes = vec![0; whole.0 as usize * whole.1 as usize * 4];
    crate::render::render(&mut bytes, app, &Style::load("light"));
    niwoe_scene::kit::swap_channels(&mut bytes);
    let cut = scale.len(bar as u32).min(whole.1 - 1);
    bytes.drain(..whole.0 as usize * cut as usize * 4);
    Pixmap::from_vec(bytes, tiny_skia::IntSize::from_wh(whole.0, whole.1 - cut)?)
}
