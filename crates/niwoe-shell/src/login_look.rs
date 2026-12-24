//! Leaves the user's look for the login (`niwoe_wallpaper::login_look`):
//! the mode, the layout's corners, and a small blurred copy of the user's
//! own wallpaper. The login runs as another user and cannot read the home directory.
//!
//! Runs on the wallpaper worker right after a wallpaper was composed for
//! the desktop (at start, on a mode switch, on a new picture or fill
//! mode), and takes the copy from that composed frame: the picture is not
//! decoded a second time. Only the blurred quarter-size picture is
//! stored, so other local users (it is 0644) see no more than the login
//! shows. The copy is made again only when the picture, its file or the
//! screen changed; a stamp in the user's state directory says which.
//! With the theme's own picture there is no copy: the login shows the
//! mode's picture itself.

use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use niwoe_wallpaper::blur;
use niwoe_wallpaper::login_look::{Mode, Writer, STORE};

use crate::wallpaper_render::{Frame, Request};

/// Store the look of `request`, whose wallpaper is `frame`.
pub(crate) fn publish(request: &Request, frame: &Frame) {
    let Some(writer) = Writer::new(Path::new(STORE)) else {
        return;
    };
    if let Some(mode) = Mode::from_theme(&request.theme_name) {
        if let Err(error) = writer.mode(mode) {
            tracing::warn!(%error, "login look: mode not written");
        }
    }
    if let Err(error) = writer.square(request.square) {
        tracing::warn!(%error, "login look: corners not written");
    }
    let own = own_picture(request).filter(|_| request.login_picture);
    let Some(stamp) = own.and_then(|path| stamp(&path, request, frame)) else {
        if writer.has_picture() {
            tracing::info!("login look: no own picture for the login, copy removed");
        }
        if let Err(error) = writer.remove_picture() {
            tracing::warn!(%error, "login look: copy not removed");
        }
        let _ = fs::remove_file(stamp_path());
        return;
    };
    let stamp_file = stamp_path();
    if writer.has_picture() && fs::read_to_string(&stamp_file).is_ok_and(|old| old == stamp) {
        return;
    }
    let small = blur::shrink_blur(
        &frame.pixels,
        frame.width as usize,
        frame.height as usize,
        blur_radius(request) as usize,
    );
    match writer.picture(&small) {
        Ok(()) => {
            tracing::info!(
                "login look: blurred copy {}x{} written",
                small.width,
                small.height
            );
            let written = niwoe_sys::atomic_file::write_atomic(
                &stamp_file,
                stamp.as_bytes(),
                niwoe_sys::atomic_file::MODE_PRIVATE,
            );
            if let Err(error) = written {
                tracing::warn!(%error, "login look: stamp not written");
            }
        }
        Err(error) => tracing::warn!(%error, "login look: copy not written"),
    }
}

/// The login's blur in the pixels of the frame it is made from.
fn blur_radius(request: &Request) -> u32 {
    let radius = niwoe_tokens::LockScreen::DEFAULT.blur_radius;
    request
        .sizes
        .first()
        .map_or(radius, |s| s.scale.len(radius))
}

/// The user's own picture, if the request shows one and it is not a
/// theme's picture.
fn own_picture(request: &Request) -> Option<PathBuf> {
    let path = PathBuf::from(request.path.as_deref()?.trim());
    if path.as_os_str().is_empty() || !path.is_file() {
        return None;
    }
    let path = fs::canonicalize(&path).unwrap_or(path);
    (!theme_pictures().contains(&path)).then_some(path)
}

/// The pictures that come with the two modes.
fn theme_pictures() -> Vec<PathBuf> {
    let mut themes = niwoe_config::ThemeManager::new();
    let mut pictures = Vec::new();
    for mode in [Mode::Dark, Mode::Light] {
        if themes.set_theme(mode.theme()).is_err() {
            continue;
        }
        let theme = themes.current();
        for picture in [theme.wallpaper_path(), theme.asset_path("wallpaper.png")]
            .into_iter()
            .flatten()
        {
            pictures.push(fs::canonicalize(&picture).unwrap_or(picture));
        }
    }
    pictures
}

/// What the copy was made from: the file (name, size, change time), how
/// it fills the screen, the screen's size and the mode's background.
fn stamp(path: &Path, request: &Request, frame: &Frame) -> Option<String> {
    let meta = fs::metadata(path).ok()?;
    Some(format!(
        "{}\n{} {} {}\n{:?} {}x{} {} {}\n",
        path.display(),
        meta.len(),
        meta.mtime(),
        meta.mtime_nsec(),
        request.mode,
        frame.width,
        frame.height,
        blur_radius(request),
        request.theme_name,
    ))
}

fn stamp_path() -> PathBuf {
    let state = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/state")
        });
    state.join("niwoe/login-wallpaper.stamp")
}
