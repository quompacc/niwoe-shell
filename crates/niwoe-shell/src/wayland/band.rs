//! One strip of windows over two monitors. niri gives every monitor a strip
//! of its own, so the shell continues the one of the main monitor on the
//! next: each workspace there gets a second part, a workspace of its own on
//! the next monitor. Columns that no longer fit on the main monitor go to
//! the start of that part, and come back when a window closes. Both parts
//! are switched together.
//!
//! What cannot be done from outside niri: a column half on each monitor.

use std::collections::HashMap;

use niwoe_niri::{Action, Window, Workspace, WorkspaceReferenceArg as To};

use super::minimize::HIDDEN;

/// Name of a second part in niri, before the id of the workspace it
/// continues.
const PART: &str = "niwoe-next-";
/// Steps after one event; more would mean two rules undo each other.
const MAX_STEPS: usize = 12;

/// A monitor of the strip, in logical pixels.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Side {
    pub(crate) name: String,
    pub(crate) width: f64,
    pub(crate) height: f64,
}

/// The main monitor and the one the strip goes on to.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Sides {
    pub(crate) main: Side,
    pub(crate) next: Side,
}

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
    /// The windows of the workspace shown on the main monitor.
    there: Vec<u64>,
    /// How wide a column was before it went over: its width on the main
    /// monitor, also when the next one has another size.
    widths: HashMap<u64, f64>,
    /// A window closed, so columns may come back.
    room: bool,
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
    fn shown_on(&self, output: &str) -> Option<&Workspace> {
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
fn move_column(column: &Column, workspace: u64) -> [Action; 2] {
    let id = column.windows[0];
    if column.windows.len() == 1 {
        return [move_window(id, workspace), Action::FocusWindow { id }];
    }
    [
        Action::FocusWindow { id },
        Action::MoveColumnToWorkspace {
            reference: To::Id(workspace),
            focus: true,
        },
    ]
}

fn name(workspace: u64, continued: u64) -> Action {
    Action::SetWorkspaceName {
        name: format!("{PART}{continued}"),
        workspace: Some(To::Id(workspace)),
    }
}

impl Band {
    /// The next thing niri should do, nothing when all is in place.
    pub(crate) fn step(&mut self, now: &Now) -> Option<Vec<Action>> {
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
            return come_together(now);
        }
        let sides = self.sides.clone()?;
        if !there(&sides.main.name) || !there(&sides.next.name) {
            return None;
        }
        if let Some(step) = tidy(now, &sides) {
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
            .follow(now, &sides, main, next)
            .or_else(|| self.keep_in_view(now, main, next))
            .or_else(|| self.push(now, &sides, main, next))
            .or_else(|| self.pull(now, &sides, main))
            .or_else(|| self.greet(now, main, next));
        if step.is_none() {
            self.room = false;
            self.opened = None;
            self.main_shown = Some(main.id);
            self.next_shown = Some(next.id);
        }
        step.or_else(|| dissolve(now))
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

    /// See whether a window left the main monitor for good. One put on the
    /// next monitor by hand stays there.
    fn notice(&mut self, now: &Now, main: u64, next: &str) {
        if self.main_shown == Some(main) {
            let left = |id: &&u64| {
                let window = now.windows.iter().find(|w| w.id == **id);
                let on = window.and_then(|w| w.workspace_id);
                let on = now.workspaces.iter().find(|w| Some(w.id) == on);
                on.is_none_or(|w| {
                    let there = w.output.as_deref() == Some(next);
                    w.id != main && (!there || w.name.as_deref() == Some(HIDDEN))
                })
            };
            self.room |= self.there.iter().any(|id| left(&id));
        }
        self.there = now.on(main).map(|w| w.id).collect();
        self.widths
            .retain(|id, _| now.windows.iter().any(|w| w.id == *id));
    }

    /// Show the part that belongs to what the main monitor shows.
    fn follow(
        &self,
        now: &Now,
        sides: &Sides,
        main: &Workspace,
        next: &Workspace,
    ) -> Option<Vec<Action>> {
        // The next monitor was switched, for example to a window there.
        if self.main_shown == Some(main.id) && self.next_shown != Some(next.id) {
            let other = continues(next).filter(|id| *id != main.id);
            let known = other.filter(|id| now.workspaces.iter().any(|w| w.id == *id));
            if let Some(id) = known {
                let mut step = vec![show(id)];
                step.extend(now.refocus());
                return Some(step);
            }
        }
        let part = now.part_of(main.id);
        if part.is_some_and(|part| part.id == next.id) {
            return None;
        }
        if next.name.is_none() && !now.is_empty(next.id) {
            // Windows no part knows, opened or dragged there.
            return Some(match part {
                None => vec![name(next.id, main.id)],
                Some(part) => now
                    .on(next.id)
                    .map(|w| move_window(w.id, part.id))
                    .collect(),
            });
        }
        let wanted = match part {
            Some(part) => part.id,
            None if next.name.is_none() => return None,
            None => {
                let free = |w: &&Workspace| {
                    w.output.as_deref() == Some(&sides.next.name)
                        && w.name.is_none()
                        && now.is_empty(w.id)
                };
                now.workspaces.iter().find(free)?.id
            }
        };
        let mut step = vec![show(wanted)];
        if main.is_focused {
            step.extend(now.refocus());
        }
        Some(step)
    }

    /// A program was started from the next monitor, but its window opened
    /// on the main one: put it beside the window it was started from.
    fn keep_in_view(&self, now: &Now, main: &Workspace, next: &Workspace) -> Option<Vec<Action>> {
        let opened = self.opened?;
        let window = now.on(main.id).find(|w| w.id == opened)?;
        let tiled = window.layout.pos_in_scrolling_layout.is_some();
        let from_there = next.is_focused && !now.is_empty(next.id);
        (tiled && from_there).then(|| {
            vec![
                move_window(opened, next.id),
                Action::FocusWindow { id: opened },
            ]
        })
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

    /// Give a new window the focus once it is in its place.
    fn greet(&self, now: &Now, main: &Workspace, next: &Workspace) -> Option<Vec<Action>> {
        let id = self.new_in_front(now, main, next)?;
        Some(vec![Action::FocusWindow { id }])
    }

    fn push(
        &mut self,
        now: &Now,
        sides: &Sides,
        main: &Workspace,
        next: &Workspace,
    ) -> Option<Vec<Action>> {
        let columns = now.columns(main.id);
        let wide: f64 = columns.iter().map(|c| c.width).sum();
        if columns.len() < 2 || wide <= sides.main.width || fills(now, main.id, &sides.main) {
            return None;
        }
        if continues(next) != Some(main.id) {
            return (next.name.is_none()).then(|| vec![name(next.id, main.id)]);
        }
        let last = columns.last()?;
        for id in &last.windows {
            self.widths.insert(*id, last.width);
            self.there.retain(|there| there != id);
        }
        let mut step = move_column(last, next.id).to_vec();
        step.push(Action::MoveColumnToFirst {});
        let new = self.new_in_front(now, main, next);
        step.extend(new.map_or_else(|| now.refocus(), |id| vec![Action::FocusWindow { id }]));
        Some(step)
    }

    fn pull(&mut self, now: &Now, sides: &Sides, main: &Workspace) -> Option<Vec<Action>> {
        let part = self.room.then(|| now.part_of(main.id))??;
        let first = now.columns(part.id).into_iter().next()?;
        let known = first.windows.iter().find_map(|id| self.widths.get(id));
        let width = known.copied().unwrap_or_else(|| {
            // Usually a share of the monitor it is on.
            first.width * sides.main.width / sides.next.width
        });
        let wide: f64 = now.columns(main.id).iter().map(|c| c.width).sum();
        if wide + width > sides.main.width {
            return None;
        }
        let mut step = move_column(&first, main.id).to_vec();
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
    let known = |id| now.workspaces.iter().any(|w| w.id == id);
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
            (Some(HIDDEN), _) => None,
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

fn unname(workspace: u64) -> Action {
    Action::UnsetWorkspaceName {
        reference: Some(To::Id(workspace)),
    }
}

/// A second part without windows is an ordinary workspace again.
fn dissolve(now: &Now) -> Option<Vec<Action>> {
    let empty = |w: &&Workspace| continues(w).is_some() && now.is_empty(w.id);
    now.workspaces
        .iter()
        .find(empty)
        .map(|w| vec![unname(w.id)])
}

/// One monitor is left: every window back to the workspace it belongs to.
fn come_together(now: &Now) -> Option<Vec<Action>> {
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
            let Some(step) = self.compositor.band.step(&now) else {
                return;
            };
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
        }
        tracing::warn!("strip: not in order after {MAX_STEPS} steps");
    }

    /// The monitors changed: which one is the main one, and which is next.
    pub(crate) fn arrange_sides(&mut self) {
        let config = niwoe_config::NiwoeConfig::load();
        let chosen = config.outputs.iter().find(|o| o.primary).map(|o| &o.name);
        let known = self.output_state.outputs().filter_map(|output| {
            let info = self.output_state.info(&output)?;
            let (width, height) = info.logical_size?;
            let side = Side {
                name: info.name?,
                width: width.into(),
                height: height.into(),
            };
            Some((info.logical_position?, side))
        });
        let sides = sides_of(known.collect(), chosen.map(String::as_str));
        if sides != self.compositor.band.sides {
            tracing::info!(?sides, "strip of windows");
            self.compositor.band.sides = sides;
        }
        self.place_bars();
    }
}

/// The main monitor: the chosen one, else the leftmost. The strip goes on
/// to its right, or to its left when nothing is there.
fn sides_of(mut all: Vec<((i32, i32), Side)>, chosen: Option<&str>) -> Option<Sides> {
    all.sort_by_key(|(place, _)| *place);
    let main = all
        .iter()
        .position(|(_, side)| Some(side.name.as_str()) == chosen)
        .unwrap_or(0);
    let next = if main + 1 < all.len() {
        main + 1
    } else {
        main.checked_sub(1)?
    };
    Some(Sides {
        main: all[main].1.clone(),
        next: all[next].1.clone(),
    })
}

#[cfg(test)]
#[path = "band_tests.rs"]
mod tests;
