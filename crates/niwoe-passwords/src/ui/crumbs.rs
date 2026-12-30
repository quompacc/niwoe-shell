//! The steps in the head, from all entries to what is shown: each leads
//! back to what it names, as over the files.

use niwoe_i18n::t;
use niwoe_scene::kit::Rect;
use niwoe_tokens::{FileDialog, Passwords};

use super::app::{Action, App, Open, State, View};
use crate::tree;

const M: Passwords = Passwords::DEFAULT;
const D: FileDialog = FileDialog::DEFAULT;

pub struct Step {
    pub label: Box<str>,
    /// Nowhere for an entry that is still written.
    pub to: Option<View>,
    pub rect: Rect,
}

/// The steps to what `o` shows, the last one being that itself.
fn steps(o: &Open) -> Vec<(Box<str>, Option<View>)> {
    let mut out = vec![(t!("All entries").into(), Some(View::All))];
    let db = o.vault.db();
    let entry = match o.view {
        View::Entry(id) => db.entry(id),
        _ => None,
    };
    let folder = match o.view {
        View::Folder(id) => Some(id),
        _ => entry.as_ref().map(|e| e.parent().id()),
    };
    let mut way = Vec::new();
    let mut next = folder;
    while let Some(group) = next.and_then(|id| db.group(id)) {
        next = group.parent().map(|outer| outer.id());
        // The outermost folder has no name anybody gave it.
        if next.is_some() {
            way.push((group.name.as_str().into(), Some(View::Folder(group.id()))));
        }
    }
    out.extend(way.into_iter().rev());
    if o.form.as_ref().is_some_and(|f| f.id.is_none()) {
        out.truncate(out.len() - usize::from(entry.is_some()));
        out.push((t!("New entry").into(), None));
    } else if let Some(entry) = entry {
        out.push((tree::title(&entry).into(), Some(o.view)));
    } else if matches!(o.view, View::Due) {
        out.push((t!("Change password").into(), Some(View::Due)));
    }
    out
}

/// From one step's text to the next one's.
const SEP: f32 = (2 * M.row_pad + D.crumb_icon as i32) as f32;

/// `steps` in `bar`, the last always in sight: those before it that have
/// no room are behind "…", which leads to the nearest of them.
fn lay(mut steps: Vec<(Box<str>, Option<View>)>, bar: Rect) -> Vec<Step> {
    let width = |label: &str| niwoe_ui::measure_text(label, M.text).0 as f32;
    let total = |steps: &[(Box<str>, Option<View>)]| {
        steps
            .iter()
            .map(|(label, _)| width(label) + SEP)
            .sum::<f32>()
            - SEP
    };
    let mut hidden = None;
    while steps.len() > 1 && total(&steps) + hidden.map_or(0.0, |_| width("…") + SEP) > bar.w {
        hidden = Some(steps.remove(0).1);
    }
    if let Some(to) = hidden {
        steps.insert(0, ("…".into(), to));
    }
    let mut x = bar.x;
    let place = |(label, to): (Box<str>, Option<View>)| {
        let w = width(&label).min((bar.right() - x).max(0.0));
        let rect = Rect::new(x, bar.y, w, bar.h);
        x += w + SEP;
        Step { label, to, rect }
    };
    steps.into_iter().map(place).collect()
}

impl App {
    /// The steps in the head; none where the buttons need the room.
    pub fn crumbs(&self) -> Vec<Step> {
        let State::Open(o) = &self.state else {
            return Vec::new();
        };
        let x = (M.side + M.pad) as f32;
        let end = match self.tools().last() {
            Some((_, r)) => r.x,
            None => self.frame.start(self.width) as f32,
        };
        let bar = Rect::new(x, 0.0, end - M.row_pad as f32 - x, M.head as f32);
        if bar.w < M.label_small as f32 {
            return Vec::new();
        }
        lay(steps(o), bar)
    }

    /// The step at a point; what is shown already leads nowhere.
    pub(super) fn crumb_at(&self, x: f64, y: f64) -> Option<usize> {
        if y >= f64::from(M.head) {
            return None;
        }
        let steps = self.crumbs();
        let before = &steps[..steps.len().saturating_sub(1)];
        before.iter().position(|step| step.rect.contains(x, y))
    }

    pub(super) fn take_step(&mut self, i: usize) -> Action {
        let Some(to) = self.crumbs().get(i).and_then(|step| step.to) else {
            return Action::Redraw;
        };
        if !self.leave() {
            return self.stay();
        }
        self.show(to);
        Action::Redraw
    }

    /// One step back, as with a press on the one before the last.
    pub fn go_back(&mut self) -> Action {
        let State::Open(o) = &self.state else {
            return Action::None;
        };
        if o.sheet.is_some() {
            return Action::None;
        }
        let steps = steps(o);
        let before = steps.len().checked_sub(2).and_then(|i| steps[i].1);
        let Some(to) = before else {
            return Action::None;
        };
        if !self.leave() {
            return self.stay();
        }
        self.show(to);
        Action::Redraw
    }
}
