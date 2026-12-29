//! Carry out what the strip of windows over two monitors asks for.

use super::band::Now;

/// Steps after one event; more would mean two rules undo each other.
pub(super) const MAX_STEPS: usize = 120;

impl super::NiwoeShell {
    /// After every event: keep the strip in order.
    pub(crate) fn tend_band(&mut self) {
        let Ok(path) = niwoe_niri::socket_path() else {
            return;
        };
        // It lays windows on every monitor by itself.
        if niwoe_niri::is_niwoe(&path) {
            return;
        }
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
                self.compositor.band.stuck = None;
                return;
            };
            let same = Some(format!("{step:?}"));
            if self.compositor.band.stuck == same {
                return;
            }
            places = now.places();
            tracing::debug!(?step, "strip");
            // The same again: niri did not do it.
            if last == same {
                tracing::warn!(?step, "strip: a step had no effect");
                self.compositor.band.stuck = same;
                return;
            }
            self.compositor.band.stuck = None;
            last = same;
            if !step.into_iter().all(|action| self.niri_action(action)) {
                return;
            }
            if menu {
                // What is typed belongs to the open menu.
                if let Some(sides) = &self.compositor.band.sides {
                    self.focus_monitor(&sides.main.name);
                }
            }
        }
        tracing::warn!("strip: not in order after {MAX_STEPS} steps");
        self.compositor.band.gave_up = Some(places);
    }
}
