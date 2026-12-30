//! What the monitors are for. The main one carries the bar and the
//! workspaces. The next one goes on with its strip of windows (see
//! [`super::band`]), or all others show the same picture ([`crate::mirror`]).

use std::fmt::Write as _;

use niwoe_config::DisplayUse;
use niwoe_niri::config::kdl_string;
use niwoe_niri::{Action, Window, WorkspaceReferenceArg as To};

use super::band::{come_together, Now};
use super::minimize::HIDDEN;
use super::NiwoeShell;

/// Where a mirrored monitor stands: far off, so the pointer does not get
/// lost on it.
const AWAY: i32 = 100_000;

/// A monitor, in logical pixels.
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
    /// All but the main one when they show its picture; else none.
    pub(crate) mirrors: Vec<String>,
}

/// The place of a mirrored monitor is not one the user chose.
pub(crate) fn is_away(x: i32) -> bool {
    x >= AWAY
}

/// The main monitor: the chosen one, else the leftmost. The strip goes on
/// to its right, or to its left when nothing is there.
fn sides_of(
    mut all: Vec<((i32, i32), Side)>,
    chosen: Option<&str>,
    display_use: DisplayUse,
) -> Option<Sides> {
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
    let others = all.iter().map(|(_, side)| &side.name);
    let mirrors = match display_use {
        DisplayUse::Extend => Vec::new(),
        DisplayUse::Mirror => others
            .filter(|name| **name != all[main].1.name)
            .cloned()
            .collect(),
    };
    Some(Sides {
        main: all[main].1.clone(),
        next: all[next].1.clone(),
        mirrors,
    })
}

/// niri's rules for this use of the monitors, for `generated/outputs.kdl`.
/// `strip`: the windows stand side by side, not free.
fn rules(sides: Option<&Sides>, strip: bool) -> String {
    let Some(sides) = sides else {
        return String::new();
    };
    if sides.mirrors.is_empty() {
        // With the focus niri scrolls to a new window, also when it goes to
        // the next monitor a moment later. The shell gives it the focus once
        // it is in its place.
        let rule = "\nwindow-rule {\n    open-focused false\n}\n";
        return if strip { rule.into() } else { String::new() };
    }
    let mut out = String::new();
    for output in &sides.mirrors {
        let _ = write!(
            out,
            "\nwindow-rule {{\n    match app-id={} title={}\n    open-on-output {}\n    \
             open-fullscreen true\n    open-focused false\n}}\n",
            kdl_string(&format!("^{}$", exactly(crate::mirror::APP_ID))),
            kdl_string(&format!("^{}$", exactly(&crate::mirror::title(output)))),
            kdl_string(output),
        );
    }
    out
}

/// `text` as a regular expression that matches only itself.
fn exactly(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if c.is_ascii_punctuation() && c != '-' && c != '_' {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// niri's whole `generated/outputs.kdl`.
fn kdl(entries: &[niwoe_config::OutputEntry], sides: Option<&Sides>, strip: bool) -> String {
    use niwoe_config::OutputPositionConfig::Coord;
    let mut entries = entries.to_vec();
    let mut unlisted = String::new();
    let mut place = |name: &str, x: i32, only_if_free: bool| {
        match entries.iter_mut().find(|entry| entry.name == name) {
            Some(entry) if only_if_free && matches!(entry.position, Coord { .. }) => {}
            Some(entry) => entry.position = Coord { x, y: 0 },
            // Only its place: the rest is niri's own choice until the user's.
            None => {
                let name = kdl_string(name);
                let _ = write!(unlisted, "output {name} {{\n    position x={x} y=0\n}}\n");
            }
        }
    };
    if let Some(sides) = sides.filter(|sides| !sides.mirrors.is_empty()) {
        // niri puts a monitor without a place beside the others, far off too.
        place(&sides.main.name, 0, true);
        for (index, output) in sides.mirrors.iter().enumerate() {
            place(output, AWAY * (index as i32 + 1), false);
        }
    }
    crate::display_settings::outputs_kdl(&entries) + &unlisted + &rules(sides, strip)
}

/// The next step while the others show the main monitor's picture: they
/// hold that picture and nothing else.
pub(super) fn keep_mirrored(now: &Now, sides: &Sides) -> Option<Vec<Action>> {
    let main = now.shown_on(&sides.main.name)?;
    let on = |window: &Window| {
        let on = |w: &&niwoe_niri::Workspace| Some(w.id) == window.workspace_id;
        now.workspaces.iter().find(on)
    };
    if let Some(step) = come_together(now) {
        return Some(step);
    }
    let elsewhere =
        |w: &&niwoe_niri::Workspace| w.output.as_deref().is_some_and(|o| o != sides.main.name);
    let named = |w: &&niwoe_niri::Workspace| w.name.is_some();
    if let Some(workspace) = now.workspaces.iter().filter(elsewhere).find(named) {
        let mut step = vec![Action::MoveWorkspaceToMonitor {
            output: sides.main.name.clone(),
            reference: Some(To::Id(workspace.id)),
        }];
        if main.name.as_deref() != Some(HIDDEN) {
            step.push(Action::FocusWorkspace {
                reference: To::Id(main.id),
                skip_animation: false,
            });
        }
        return Some(step);
    }
    for window in &now.windows {
        let Some(output) = crate::mirror::shows_on(window) else {
            continue;
        };
        let known = sides.mirrors.iter().any(|mirror| mirror == output);
        if known && on(window)?.output.as_deref() != Some(output) {
            return Some(vec![Action::MoveWindowToMonitor {
                id: Some(window.id),
                output: output.into(),
            }]);
        }
    }
    let stray = now.windows.iter().find(|window| {
        crate::mirror::shows_on(window).is_none() && on(window).filter(elsewhere).is_some()
    });
    if let Some(window) = stray {
        return Some(vec![Action::MoveWindowToWorkspace {
            window_id: Some(window.id),
            reference: To::Id(main.id),
            focus: false,
        }]);
    }
    // Keys go nowhere on a picture.
    let focused = now.workspaces.iter().find(|w| w.is_focused)?;
    elsewhere(&focused).then(|| {
        vec![Action::FocusMonitor {
            output: sides.main.name.clone(),
        }]
    })
}

impl NiwoeShell {
    /// The monitors changed, or what they are for.
    pub(crate) fn arrange_sides(&mut self) {
        let config = niwoe_config::NiwoeConfig::load();
        let chosen = config.outputs.iter().find(|o| o.primary).map(|o| &o.name);
        let mut away = false;
        // Not the outputs themselves: one that just went is still among them.
        let known = self.screens.iter().filter_map(|screen| {
            let info = self.output_state.info(&screen.output)?;
            let (width, height) = info.logical_size?;
            let side = Side {
                name: info.name?,
                width: width.into(),
                height: height.into(),
            };
            let place = info.logical_position?;
            away |= is_away(place.0);
            Some((place, side))
        });
        let known = known.collect();
        let display_use = match config.general.displays {
            DisplayUse::Mirror if !crate::mirror::possible() => DisplayUse::Extend,
            chosen => chosen,
        };
        let sides = sides_of(known, chosen.map(String::as_str), display_use);
        if sides != self.compositor.band.sides {
            tracing::info!(?sides, "use of the monitors");
            self.compositor.band.sides = sides;
            self.compositor.band.gave_up = None;
        }
        self.sync_outputs_kdl();
        let sides = self.compositor.band.sides.as_ref();
        self.mirrors.set(
            sides.map_or("", |sides| &sides.main.name),
            sides.map_or(&[], |sides| &sides.mirrors),
        );
        self.place_bars();
        // The pointer went along with the monitor it was on.
        if away && !std::mem::replace(&mut self.compositor.mirrors_away, away) {
            if let Some(sides) = &self.compositor.band.sides {
                self.niri_action(Action::FocusMonitor {
                    output: sides.main.name.clone(),
                });
            }
        }
        self.compositor.mirrors_away = away;
    }

    /// Hand niri the monitors and what they are for. Not during a preview:
    /// niri drops it when it reads its files again.
    pub(crate) fn sync_outputs_kdl(&mut self) {
        if self.settings.display_trial.is_some() {
            return;
        }
        let entries = niwoe_config::NiwoeConfig::load().outputs;
        let strip = !crate::bar_place::free_windows();
        let kdl = kdl(&entries, self.compositor.band.sides.as_ref(), strip);
        if self.compositor.outputs_kdl.as_ref() != Some(&kdl) {
            crate::niri_settings::write("outputs", kdl.clone());
            self.compositor.outputs_kdl = Some(kdl);
        }
    }
}

#[cfg(test)]
#[path = "displays_tests.rs"]
mod tests;
