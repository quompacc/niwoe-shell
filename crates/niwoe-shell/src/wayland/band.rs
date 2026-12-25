//! One strip of windows over two monitors. niri gives every monitor a strip
//! of its own, so the shell continues the one of the main monitor on the
//! next: every workspace there has a second part, a workspace of its own on
//! the next monitor, in the same order, so niri's keys for workspaces mean
//! the same on both. Columns that no longer fit on the main monitor go to
//! the start of that part, and come back when a window closes. Both parts
//! are switched together.
//!
//! What cannot be done from outside niri: a column half on each monitor.

use std::collections::HashMap;

use niwoe_niri::{Action, Window, Workspace, WorkspaceReferenceArg as To};

use super::displays::{keep_mirrored, Side, Sides};
use super::minimize::HIDDEN;

/// Name of a second part in niri, before the id of the workspace it
/// continues.
const PART: &str = "niwoe-next-";
/// Steps after one event; more would mean two rules undo each other.
const MAX_STEPS: usize = 120;

/// What niri has right now. Asked for before every step: the event stream
/// still tells of the steps before.
pub(crate) struct Now {
    pub(crate) workspaces: Vec<Workspace>,
    pub(crate) windows: Vec<Window>,
}

/// What was there the last time.
#[derive(Debug, Default)]
pub(crate) struct Band {
    pub(crate) sides: Option<Sides>,
    main_shown: Option<u64>,
    next_shown: Option<u64>,
    /// The next monitor showed windows.
    next_filled: bool,
    /// The windows of the workspace shown on the main monitor.
    there: Vec<u64>,
    /// How wide a column was before it went over: its width on the main
    /// monitor, also when the next one has another size.
    widths: HashMap<u64, f64>,
    /// A window closed, so columns may come back.
    room: bool,
    /// Windows put on the next monitor by hand: they stay there.
    kept: Vec<u64>,
    /// Where the windows lay when the rules came to no end: tried again
    /// only when one moves.
    pub(super) gave_up: Option<Vec<(u64, Option<u64>)>>,
    /// A window brought back to the main monitor by hand: it stays there.
    brought: Option<u64>,
    /// Every window known so far, and one that is new.
    known: Option<Vec<u64>>,
    opened: Option<u64>,
}

/// The workspace a second part continues.
pub(crate) fn continues(workspace: &Workspace) -> Option<u64> {
    workspace.name.as_deref()?.strip_prefix(PART)?.parse().ok()
}

/// The workspace a window or the focus counts for: the one continued.
pub(crate) fn whole<'a>(all: &[&'a Workspace], workspace: &'a Workspace) -> &'a Workspace {
    continues(workspace)
        .and_then(|id| all.iter().find(|w| w.id == id))
        .copied()
        .unwrap_or(workspace)
}

/// A column: its windows and its width.
struct Column {
    windows: Vec<u64>,
    width: f64,
}

impl Now {
    pub(super) fn shown_on(&self, output: &str) -> Option<&Workspace> {
        let on = |w: &&Workspace| w.is_active && w.output.as_deref() == Some(output);
        self.workspaces.iter().find(on)
    }

    fn part_of(&self, id: u64) -> Option<&Workspace> {
        self.workspaces.iter().find(|w| continues(w) == Some(id))
    }

    fn on(&self, workspace: u64) -> impl Iterator<Item = &Window> {
        let on = move |w: &&Window| w.workspace_id == Some(workspace);
        self.windows.iter().filter(on)
    }

    fn places(&self) -> Vec<(u64, Option<u64>)> {
        let all = self.windows.iter();
        let mut places: Vec<_> = all.map(|w| (w.id, w.workspace_id)).collect();
        places.sort_unstable();
        places
    }

    fn is_empty(&self, workspace: u64) -> bool {
        self.on(workspace).next().is_none()
    }

    /// The columns of a workspace from left to right; floating windows are
    /// in none.
    fn columns(&self, workspace: u64) -> Vec<Column> {
        let mut found: Vec<(usize, Column)> = Vec::new();
        for window in self.on(workspace) {
            let Some((place, _)) = window.layout.pos_in_scrolling_layout else {
                continue;
            };
            let width = window.layout.tile_size.0;
            match found.iter_mut().find(|(at, _)| *at == place) {
                Some((_, column)) => {
                    column.windows.push(window.id);
                    column.width = column.width.max(width);
                }
                None => found.push((
                    place,
                    Column {
                        windows: vec![window.id],
                        width,
                    },
                )),
            }
        }
        found.sort_by_key(|(place, _)| *place);
        found.into_iter().map(|(_, column)| column).collect()
    }

    /// Give the focus back to what has it now.
    fn refocus(&self) -> Vec<Action> {
        if let Some(window) = self.windows.iter().find(|w| w.is_focused) {
            return vec![Action::FocusWindow { id: window.id }];
        }
        let focused = self.workspaces.iter().find(|w| w.is_focused);
        focused.map(|w| show(w.id)).into_iter().collect()
    }
}

fn show(id: u64) -> Action {
    Action::FocusWorkspace {
        reference: To::Id(id),
    }
}

fn move_window(window: u64, workspace: u64) -> Action {
    Action::MoveWindowToWorkspace {
        window_id: Some(window),
        reference: To::Id(workspace),
        focus: false,
    }
}

/// Move a column; it has the focus then. Alone, a window goes without
/// getting the focus where it is, which would scroll the strip there.
fn move_column(column: &Column, workspace: u64) -> Vec<Action> {
    let id = column.windows[0];
    if column.windows.len() == 1 {
        return vec![move_window(id, workspace), Action::FocusWindow { id }];
    }
    vec![
        Action::FocusWindow { id },
        Action::MoveColumnToWorkspace {
            reference: To::Id(workspace),
            // niri would take the pointer along.
            focus: false,
        },
        Action::FocusWindow { id },
    ]
}

fn name(workspace: u64, continued: u64) -> Action {
    Action::SetWorkspaceName {
        name: format!("{PART}{continued}"),
        workspace: Some(To::Id(workspace)),
    }
}

impl Band {
    pub(crate) fn is_mirrored(&self) -> bool {
        self.sides.as_ref().is_some_and(|s| !s.mirrors.is_empty())
    }

    /// The next thing niri should do, nothing when all is in place.
    pub(crate) fn step(&mut self, now: &Now) -> Option<Vec<Action>> {
        // Held by the mouse, a window is on no workspace: wait for its place.
        if now.windows.iter().any(|w| w.workspace_id.is_none()) {
            return None;
        }
        // niri knows first when a monitor comes or goes. Until the shell
        // knows it too, nothing is moved.
        let there = |output: &str| {
            let on = |w: &Workspace| w.output.as_deref() == Some(output);
            now.workspaces.iter().any(on)
        };
        let first = now.workspaces.iter().find_map(|w| w.output.as_ref())?;
        let one = now
            .workspaces
            .iter()
            .all(|w| w.output.as_ref() == Some(first));
        if one {
            self.main_shown = None;
            return come_together(now);
        }
        let sides = self.sides.clone()?;
        if !sides.mirrors.is_empty() {
            self.main_shown = None;
            return keep_mirrored(now, &sides);
        }
        if !there(&sides.main.name) || !there(&sides.next.name) {
            return None;
        }
        if let Some(step) = tidy(now, &sides).or_else(|| pair(now, &sides)) {
            return Some(step);
        }
        let main = now.shown_on(&sides.main.name)?;
        let next = now.shown_on(&sides.next.name)?;
        if main.name.as_deref() == Some(HIDDEN) || next.name.as_deref() == Some(HIDDEN) {
            return None;
        }
        self.notice_new(now);
        self.notice(now, main.id, &sides.next.name);
        let step = self
            .follow(now, main, next)
            .or_else(|| self.keep_in_view(now, main, next))
            .or_else(|| self.push(now, &sides, main))
            .or_else(|| self.pull(now, &sides, main))
            .or_else(|| self.greet(now, &sides, main, next))
            .or_else(|| self.go_back(now, main, next));
        if step.is_none() {
            self.room = false;
            self.opened = None;
            self.brought = None;
            self.main_shown = Some(main.id);
            self.next_shown = Some(next.id);
            self.next_filled = !now.is_empty(next.id);
        }
        step
    }

    /// niri tells of a new window's focus before it tells of the window, so
    /// what is new shows only in its full state.
    fn notice_new(&mut self, now: &Now) {
        let all: Vec<u64> = now.windows.iter().map(|w| w.id).collect();
        if let Some(known) = &self.known {
            let new = all.iter().find(|id| !known.contains(id));
            self.opened = new.copied().or(self.opened);
        }
        self.known = Some(all);
    }

    /// See what was closed or moved by hand since the last time.
    fn notice(&mut self, now: &Now, main: u64, next: &str) {
        // On the next monitor, in view or not.
        let over = |id: u64| {
            let window = now.windows.iter().find(|w| w.id == id);
            let on = window.and_then(|w| w.workspace_id);
            let on = now.workspaces.iter().find(|w| Some(w.id) == on);
            on.is_some_and(|w| {
                w.output.as_deref() == Some(next) && w.name.as_deref() != Some(HIDDEN)
            })
        };
        let here: Vec<u64> = now.on(main).map(|w| w.id).collect();
        if self.main_shown == Some(main) {
            let gone = self.there.iter().filter(|id| !here.contains(id));
            for id in gone {
                self.room = true;
                if over(*id) {
                    self.kept.push(*id);
                }
            }
            let came = |id: &&u64| Some(**id) != self.opened && !self.there.contains(id);
            self.brought = here.iter().find(came).copied().or(self.brought);
        }
        self.kept.retain(|id| over(*id));
        self.there = here;
        self.widths
            .retain(|id, _| now.windows.iter().any(|w| w.id == *id));
    }

    /// Show the part that belongs to what the main monitor shows.
    fn follow(&self, now: &Now, main: &Workspace, next: &Workspace) -> Option<Vec<Action>> {
        let part = now.part_of(main.id)?;
        if part.id == next.id {
            return None;
        }
        // The next monitor was switched: with a key there, or to a window.
        if self.main_shown == Some(main.id) && self.next_shown != Some(next.id) {
            let known = |id: &u64| now.workspaces.iter().any(|w| w.id == *id);
            if let Some(id) = continues(next).filter(known) {
                let mut step = vec![show(id)];
                step.extend(now.refocus());
                return Some(step);
            }
        }
        if next.name.is_none() && !now.is_empty(next.id) {
            // Windows no part knows, opened or dragged there.
            let windows = now.on(next.id);
            return Some(windows.map(|w| move_window(w.id, part.id)).collect());
        }
        let mut step = vec![show(part.id)];
        if main.is_focused {
            step.extend(now.refocus());
        }
        Some(step)
    }

    /// A program was started from the next monitor, but its window opened
    /// on the main one: put it beside the window it was started from.
    fn keep_in_view(
        &mut self,
        now: &Now,
        main: &Workspace,
        next: &Workspace,
    ) -> Option<Vec<Action>> {
        let id = self.opened?;
        let window = now.on(main.id).find(|w| w.id == id)?;
        let tiled = window.layout.pos_in_scrolling_layout.is_some();
        if !tiled || !next.is_focused || now.is_empty(next.id) {
            return None;
        }
        self.there.retain(|there| *there != id);
        Some(vec![move_window(id, next.id), Action::FocusWindow { id }])
    }

    /// The new window, when it opened where the focus is but without it:
    /// niri scrolls the strip to a window it opens with the focus, also when
    /// that window goes to the next monitor a moment later.
    fn new_in_front(&self, now: &Now, main: &Workspace, next: &Workspace) -> Option<u64> {
        let window = now.windows.iter().find(|w| Some(w.id) == self.opened)?;
        let on = [main, next]
            .into_iter()
            .find(|w| Some(w.id) == window.workspace_id)?;
        (on.is_focused && !window.is_focused).then_some(window.id)
    }

    /// Give a new window the focus once it is in its place. Like niri, not
    /// while another one fills the monitor.
    fn greet(
        &mut self,
        now: &Now,
        sides: &Sides,
        main: &Workspace,
        next: &Workspace,
    ) -> Option<Vec<Action>> {
        let film = |on: &Workspace, side| on.is_focused && fills(now, on.id, side);
        if film(main, &sides.main) || film(next, &sides.next) {
            return None;
        }
        let id = self.new_in_front(now, main, next)?;
        // Once: an open menu keeps the keys, niri remembers the window.
        self.opened = None;
        Some(vec![Action::FocusWindow { id }])
    }

    /// The last window over there closed: go on with the one in use on the
    /// main monitor. Who goes to an empty monitor by hand stays there.
    fn go_back(&mut self, now: &Now, main: &Workspace, next: &Workspace) -> Option<Vec<Action>> {
        let same = self.main_shown == Some(main.id) && self.next_shown == Some(next.id);
        let emptied = std::mem::take(&mut self.next_filled) && now.is_empty(next.id);
        if !same || !emptied || !next.is_focused {
            return None;
        }
        let id = main.active_window_id?;
        Some(vec![Action::FocusWindow { id }])
    }

    fn push(&mut self, now: &Now, sides: &Sides, main: &Workspace) -> Option<Vec<Action>> {
        let columns = now.columns(main.id);
        let wide: f64 = columns.iter().map(|c| c.width).sum();
        if columns.len() < 2 || wide <= sides.main.width || fills(now, main.id, &sides.main) {
            return None;
        }
        let next = now.part_of(main.id)?;
        let stays = |c: &&Column| self.brought.is_some_and(|id| c.windows.contains(&id));
        let last = columns.iter().rfind(|c| !stays(c))?;
        for id in &last.windows {
            self.widths.insert(*id, last.width);
            self.there.retain(|there| there != id);
        }
        let mut step = move_column(last, next.id);
        step.push(Action::MoveColumnToFirst {});
        let new = self.new_in_front(now, main, next);
        step.extend(new.map_or_else(|| now.refocus(), |id| vec![Action::FocusWindow { id }]));
        Some(step)
    }

    fn pull(&mut self, now: &Now, sides: &Sides, main: &Workspace) -> Option<Vec<Action>> {
        let part = self.room.then(|| now.part_of(main.id))??;
        let kept = |c: &Column| c.windows.iter().any(|id| self.kept.contains(id));
        let first = now.columns(part.id).into_iter().find(|c| !kept(c))?;
        let known = first.windows.iter().find_map(|id| self.widths.get(id));
        // Usually a share of the monitor it is on.
        let share = first.width * sides.main.width / sides.next.width;
        let width = known.copied().unwrap_or(share);
        let wide: f64 = now.columns(main.id).iter().map(|c| c.width).sum();
        if wide + width > sides.main.width {
            return None;
        }
        self.there.extend(&first.windows);
        let mut step = move_column(&first, main.id);
        step.push(Action::MoveColumnToLast {});
        step.extend(now.refocus());
        Some(step)
    }
}

/// Whether a window fills the monitor: a film is not the time to move
/// others about.
fn fills(now: &Now, workspace: u64, side: &Side) -> bool {
    now.on(workspace).any(|w| {
        let (width, height) = w.layout.tile_size;
        width >= side.width && height >= side.height
    })
}

/// Workspaces live on the main monitor: bring over those that do not.
fn tidy(now: &Now, sides: &Sides) -> Option<Vec<Action>> {
    let known = |id| {
        let is_it = |w: &Workspace| w.id == id && w.name.as_deref() != Some(HIDDEN);
        now.workspaces.iter().any(is_it)
    };
    now.workspaces.iter().find_map(|w| {
        let here = w.output.as_deref()?;
        let to = |output: &str| {
            let mut step = vec![Action::MoveWorkspaceToMonitor {
                output: output.into(),
                reference: Some(To::Id(w.id)),
            }];
            step.extend(now.refocus());
            Some(step)
        };
        match (w.name.as_deref(), continues(w)) {
            (_, Some(id)) if !known(id) => Some(vec![unname(w.id)]),
            (_, Some(_)) if here == sides.main.name => to(&sides.next.name),
            (_, Some(_)) => None,
            (Some(_), None) if here == sides.next.name => to(&sides.main.name),
            (None, None) if here == sides.next.name && !w.is_active && !now.is_empty(w.id) => {
                to(&sides.main.name)
            }
            _ => None,
        }
    })
}

/// Give every workspace of the main monitor its second part, and keep the
/// parts in the order of the workspaces.
fn pair(now: &Now, sides: &Sides) -> Option<Vec<Action>> {
    let row = |output: &str| {
        let on = |w: &&Workspace| w.output.as_deref() == Some(output);
        let mut row: Vec<&Workspace> = now.workspaces.iter().filter(on).collect();
        row.sort_by_key(|w| w.idx);
        row
    };
    let (main, next) = (row(&sides.main.name), row(&sides.next.name));
    let mut parts = Vec::new();
    for workspace in main.iter().filter(|w| w.name.as_deref() != Some(HIDDEN)) {
        let Some(part) = now.part_of(workspace.id) else {
            let free = |w: &&&Workspace| w.name.is_none() && now.is_empty(w.id);
            if let Some(free) = next.iter().rfind(free) {
                return Some(vec![name(free.id, workspace.id)]);
            }
            // niri does not add an empty one when the last gets a name, but
            // when the last goes to another place.
            if let Some(last) = next.last().filter(|_| next.len() > 1) {
                return Some(vec![move_to(last.id, 1)]);
            }
            // The empty one of the main monitor; without a name niri would
            // drop it on the way.
            let spare = |w: &&&Workspace| free(w) && !w.is_active && w.id != workspace.id;
            let spare = main.iter().rfind(spare)?;
            return Some(vec![
                name(spare.id, workspace.id),
                Action::MoveWorkspaceToMonitor {
                    output: sides.next.name.clone(),
                    reference: Some(To::Id(spare.id)),
                },
            ]);
        };
        parts.push(part);
    }
    let mut places = parts.iter().zip(&next).enumerate();
    let (place, (part, _)) = places.find(|(_, (part, there))| part.id != there.id)?;
    Some(vec![move_to(part.id, place + 1)])
}

fn move_to(workspace: u64, index: usize) -> Action {
    Action::MoveWorkspaceToIndex {
        index,
        reference: Some(To::Id(workspace)),
    }
}

fn unname(workspace: u64) -> Action {
    Action::UnsetWorkspaceName {
        reference: Some(To::Id(workspace)),
    }
}

/// Second parts without windows are ordinary workspaces again.
fn dissolve(now: &Now) -> Option<Vec<Action>> {
    let empty = |w: &&Workspace| continues(w).is_some() && now.is_empty(w.id);
    let empty = now.workspaces.iter().filter(empty);
    let step: Vec<_> = empty.map(|w| unname(w.id)).collect();
    (!step.is_empty()).then_some(step)
}

/// No strip any more: every window back to the workspace it belongs to.
pub(super) fn come_together(now: &Now) -> Option<Vec<Action>> {
    let known = |id| now.workspaces.iter().any(|w| w.id == id);
    let part = |w: &Workspace| continues(w).filter(|id| known(*id) && !now.is_empty(w.id));
    let found = now.workspaces.iter().find_map(|w| Some((w, part(w)?)));
    let Some((part, home)) = found else {
        return dissolve(now);
    };
    // One column after the other, so they keep their order.
    let mut step = Vec::new();
    for column in now.columns(part.id) {
        step.extend(move_column(&column, home));
        step.push(Action::MoveColumnToLast {});
    }
    let floating = |w: &&Window| w.layout.pos_in_scrolling_layout.is_none();
    let floating = now.on(part.id).filter(floating);
    step.extend(floating.map(|w| move_window(w.id, home)));
    if part.is_active {
        step.push(show(home));
    } else {
        step.extend(now.refocus());
    }
    Some(step)
}

impl super::NiwoeShell {
    /// After every event: keep the strip in order.
    pub(crate) fn tend_band(&mut self) {
        let Ok(path) = niwoe_niri::socket_path() else {
            return;
        };
        let mut last = None;
        let menu = self.launcher.state.open;
        let mut places = Vec::new();
        for _ in 0..MAX_STEPS {
            let now = niwoe_niri::workspaces(&path).and_then(|workspaces| {
                let windows = niwoe_niri::windows(&path)?;
                Ok(Now {
                    workspaces,
                    windows,
                })
            });
            let now = match now {
                Ok(now) => now,
                Err(error) => {
                    tracing::warn!(%error, "strip: niri did not tell its windows");
                    return;
                }
            };
            if self.compositor.band.gave_up.as_ref() == Some(&now.places()) {
                return;
            }
            let Some(step) = self.compositor.band.step(&now) else {
                self.compositor.band.gave_up = None;
                return;
            };
            places = now.places();
            tracing::debug!(?step, "strip");
            // The same again: niri did not do it.
            if last.as_ref() == Some(&format!("{step:?}")) {
                tracing::warn!(?step, "strip: a step had no effect");
                return;
            }
            last = Some(format!("{step:?}"));
            if !step.into_iter().all(|action| self.niri_action(action)) {
                return;
            }
            if menu {
                // What is typed belongs to the open menu.
                let sides = self.compositor.band.sides.as_ref();
                let main = sides.and_then(|sides| now.shown_on(&sides.main.name));
                main.map(|main| self.niri_action(show(main.id)));
            }
        }
        tracing::warn!("strip: not in order after {MAX_STEPS} steps");
        self.compositor.band.gave_up = Some(places);
    }
}

#[cfg(test)]
#[path = "band_tests.rs"]
mod tests;
