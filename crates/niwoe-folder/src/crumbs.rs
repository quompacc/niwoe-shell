//! The path bar's steps and the names of places.

use niwoe_i18n::t;
use std::path::{Path, PathBuf};

use niwoe_tokens::FileDialog;

use niwoe_scene::kit::Rect;

use super::shares;

const D: FileDialog = FileDialog::DEFAULT;

/// One step of the path bar.
#[derive(Debug, Clone, PartialEq)]
pub struct Crumb {
    pub label: Box<str>,
    pub path: PathBuf,
    pub rect: Rect,
}

/// What the place of `dir` is called: t!("Home folder") for home.
pub fn place_name(dir: &Path, home: &Path) -> String {
    if dir == home {
        return t!("Home folder").into();
    }
    if let Some((name, _)) = shares::root(dir).filter(|(_, root)| *root == dir) {
        return name;
    }
    dir.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "/".into())
}

/// The drive `dir` lies on, where udisks2 mounts them
/// (`/run/media/<user>/<name>`).
fn drive(dir: &Path) -> Option<&Path> {
    let depth = dir.strip_prefix("/run/media").ok()?.components().count();
    dir.ancestors().nth(depth.checked_sub(2)?)
}

/// The path bar's steps for `dir` inside `bar`: from home when below it,
/// from an open share or a drive, else from the root; leading steps give way
/// to "…" when they do not fit.
pub fn crumbs(dir: &Path, home: &Path, bar: Rect) -> Vec<Crumb> {
    crumbs_called(dir, home, bar, None)
}

/// [`crumbs`], with the open share called `share` instead of by its address.
pub fn crumbs_called(dir: &Path, home: &Path, bar: Rect, share: Option<String>) -> Vec<Crumb> {
    let mut steps: Vec<(Box<str>, PathBuf)> = Vec::new();
    let rest = if !home.as_os_str().is_empty() && dir.starts_with(home) {
        steps.push((t!("Home folder").into(), home.to_path_buf()));
        dir.strip_prefix(home).unwrap_or(Path::new(""))
    } else if let Some((name, root)) = shares::root(dir) {
        steps.push((share.unwrap_or(name).into(), root.to_path_buf()));
        dir.strip_prefix(root).unwrap_or(Path::new(""))
    } else if let Some(root) = drive(dir) {
        steps.push((place_name(root, home).into(), root.to_path_buf()));
        dir.strip_prefix(root).unwrap_or(Path::new(""))
    } else {
        steps.push(("/".into(), PathBuf::from("/")));
        dir.strip_prefix("/").unwrap_or(dir)
    };
    let mut path = steps[0].1.clone();
    for part in rest.components() {
        path.push(part);
        steps.push((part.as_os_str().to_string_lossy().into(), path.clone()));
    }
    lay(steps, bar)
}

/// Lay `steps` out inside `bar`, the last always in sight.
pub fn lay(steps: Vec<(Box<str>, PathBuf)>, bar: Rect) -> Vec<Crumb> {
    let pad = D.crumb_pad as f32;
    let sep = D.crumb_icon as f32 + 2.0 * D.nav_gap as f32;
    let width = |label: &str| niwoe_ui::measure_text(label, D.body_size).0 as f32 + 2.0 * pad;
    let room = bar.w - 2.0 * D.switch_pad as f32;
    let mut first = 0;
    let total = |from: usize| -> f32 {
        let lead = if from > 0 { width("…") + sep } else { 0.0 };
        lead + steps[from..].iter().map(|(l, _)| width(l)).sum::<f32>()
            + sep * (steps.len() - from).saturating_sub(1) as f32
    };
    while first + 1 < steps.len() && total(first) > room {
        first += 1;
    }
    let h = D.crumb_height as f32;
    let y = bar.y + (bar.h - h) / 2.0;
    let mut x = bar.x + D.switch_pad as f32;
    let mut out = Vec::with_capacity(steps.len() - first + 1);
    if first > 0 {
        let w = width("…");
        out.push(Crumb {
            label: "…".into(),
            path: steps[first - 1].1.clone(),
            rect: Rect::new(x, y, w, h),
        });
        x += w + sep;
    }
    for (label, path) in steps.into_iter().skip(first) {
        let w = width(&label).min(bar.right() - x - D.switch_pad as f32);
        out.push(Crumb {
            label,
            path,
            rect: Rect::new(x, y, w, h),
        });
        x += w + sep;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stick_is_where_its_path_begins() {
        let drive = |dir| drive(Path::new(dir)).map(|d| d.to_str().unwrap());
        assert_eq!(
            drive("/run/media/mara/STICK/a/b"),
            Some("/run/media/mara/STICK")
        );
        assert_eq!(
            drive("/run/media/mara/STICK"),
            Some("/run/media/mara/STICK")
        );
        assert_eq!(drive("/run/media/mara"), None);
        assert_eq!(drive("/srv"), None);
    }
}
