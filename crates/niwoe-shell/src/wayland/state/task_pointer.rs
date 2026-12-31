//! The pointer over the taskbar: the name of what is under it, and pinned
//! programs put in another order by dragging.

use std::time::{Duration, Instant};

use niwoe_i18n::t;
use smithay_client_toolkit::seat::pointer::{PointerEvent, PointerEventKind};
use smithay_client_toolkit::shell::wlr_layer::KeyboardInteractivity;
use smithay_client_toolkit::shell::WaylandSurface;
use wayland_client::{protocol::wl_output::WlOutput, QueueHandle};

use crate::bar_place::Along;
use crate::wayland::screens::Screen;
use crate::wayland::shared_popup::{Hint, MenuOf, SharedPopup};
use crate::wayland::{ClickAction, CommitReason, NiwoeShell, Popup, RepaintReason};

const T: niwoe_tokens::Taskbar = niwoe_tokens::Taskbar::DEFAULT;
const LEFT_BUTTON: u32 = 0x110;
/// The pointer rests this long before the name appears; from one button to
/// the next it changes at once.
const HINT_DELAY: Duration = Duration::from_millis(500);
/// Time to get from a button to the previews above it.
const LEAVE_DELAY: Duration = Duration::from_millis(300);

/// What the pointer does on the taskbar.
#[derive(Default)]
pub(crate) struct TaskPointer {
    /// The button under the pointer: its left edge and width.
    over: Option<(i32, i32)>,
    /// The monitor it is on.
    output: Option<WlOutput>,
    /// When the name of that button appears.
    hint_at: Option<Instant>,
    /// When the previews go, unless the pointer reaches them.
    pub(crate) leave_at: Option<Instant>,
    /// The previews the compositor was asked for last.
    pub(crate) told: Vec<niwoe_niri::Preview>,
    drag: Option<Drag>,
    /// The button whose menu was opened last.
    pub(crate) menu: Option<usize>,
}

/// A program the left button went down on.
struct Drag {
    task: usize,
    from_x: f64,
    /// Moved far enough: letting go is no click any more.
    moved: bool,
    /// Its menu was open: the press closes it, letting go does nothing more.
    closes: bool,
}

impl TaskPointer {
    pub(crate) fn hint_at(&self) -> Option<Instant> {
        self.hint_at
    }
}

impl NiwoeShell {
    /// Follow the pointer on the taskbar. The click on a program acts when
    /// the button comes up, so that a drag is none.
    pub(crate) fn taskbar_pointer(&mut self, qh: &QueueHandle<Self>, event: &PointerEvent) {
        let Some(index) = self.screens.iter().position(|s| s.has_bar(&event.surface)) else {
            return;
        };
        let x = event.position.0;
        match event.kind {
            PointerEventKind::Press { button, .. } => {
                self.drop_hint();
                if button == LEFT_BUTTON {
                    let menu = self.shared_popup.status_notifier_menu();
                    let menu = menu.filter(|menu| matches!(menu.of, MenuOf::Task(_)));
                    let open = menu.and(self.bar.pointer.menu);
                    self.bar.pointer.drag = self.task_under(index, event).map(|task| Drag {
                        task,
                        from_x: x,
                        moved: false,
                        closes: open == Some(task),
                    });
                }
            }
            PointerEventKind::Release { button, .. } if button == LEFT_BUTTON => {
                let Some(drag) = self.bar.pointer.drag.take() else {
                    return;
                };
                if drag.moved {
                    self.save_pinned_apps();
                } else if !drag.closes && self.task_under(index, event) == Some(drag.task) {
                    self.handle_panel_click(qh, ClickAction::Task(drag.task));
                }
            }
            PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. } => {
                if self.bar.pointer.drag.is_some() {
                    self.drag_task(qh, index, x);
                } else {
                    self.point_at(index, event);
                }
            }
            PointerEventKind::Leave { .. } => {
                self.bar.pointer.drag = None;
                self.bar.pointer.over = None;
                self.leave_hint();
            }
            _ => {}
        }
    }

    fn task_under(&self, screen: usize, event: &PointerEvent) -> Option<usize> {
        let (x, y) = event.position;
        let zone = self.screens[screen]
            .clicks
            .iter()
            .find(|zone| zone.rect.contains(x, y))?;
        match zone.action {
            ClickAction::Task(task) => Some(task),
            _ => None,
        }
    }

    /// Take the pinned program along to the place of the one at `x`.
    fn drag_task(&mut self, qh: &QueueHandle<Self>, screen: usize, x: f64) {
        let Some(drag) = &mut self.bar.pointer.drag else {
            return;
        };
        drag.moved |= (x - drag.from_x).abs() >= f64::from(T.drag_threshold);
        if !drag.moved {
            return;
        }
        let screen = &self.screens[screen];
        let pin = |task: usize| screen.tasks.get(task).and_then(|task| task.pin);
        let places = screen.clicks.iter().filter_map(|zone| match zone.action {
            ClickAction::Task(task) => Some((task, pin(task)?, zone.rect.x + zone.rect.w)),
            _ => None,
        });
        let Some(from) = pin(drag.task) else {
            return;
        };
        let Some((task, to)) = place_at(places, x) else {
            return;
        };
        if from == to || from.max(to) >= self.bar.pinned_apps.len() {
            return;
        }
        drag.task = task;
        let app = self.bar.pinned_apps.remove(from);
        self.bar.pinned_apps.insert(to, app);
        self.draw_panel(qh, RepaintReason::Pointer);
    }

    /// The pointer rests on or moved to a button: its name is due.
    fn point_at(&mut self, screen: usize, event: &PointerEvent) {
        let (x, y) = event.position;
        let zone = self.screens[screen]
            .clicks
            .iter()
            .find(|zone| zone.rect.contains(x, y));
        let over = zone.map(|zone| (zone.rect.x, zone.rect.w));
        if over == self.bar.pointer.over {
            return;
        }
        self.bar.pointer.over = over;
        self.bar.pointer.output = Some(self.screens[screen].output.clone());
        let shown = self.shared_popup.is_hint() || self.shared_popup.preview().is_some();
        if over.is_none() {
            self.leave_hint();
        } else if shown {
            self.show_hint();
        } else {
            self.bar.pointer.hint_at = Some(Instant::now() + HINT_DELAY);
            self.reschedule_tick();
        }
    }

    pub(crate) fn tick_hint(&mut self, now: Instant) {
        if self.bar.pointer.leave_at.is_some_and(|at| now >= at) {
            self.drop_hint();
        }
        if self.bar.pointer.hint_at.is_some_and(|at| now >= at) {
            self.bar.pointer.hint_at = None;
            // The popup opens on the pointer's monitor.
            self.seat.pointer_output = self.bar.pointer.output.clone();
            self.show_hint();
            self.seat.pointer_output = None;
        }
    }

    /// No name now, and none on its way.
    pub(crate) fn drop_hint(&mut self) {
        self.bar.pointer.hint_at = None;
        self.bar.pointer.leave_at = None;
        self.close_hint();
    }

    /// The pointer left the button: a name goes at once, previews wait for
    /// it to come up to them.
    pub(crate) fn leave_hint(&mut self) {
        if self.shared_popup.preview().is_none() {
            self.drop_hint();
            return;
        }
        self.bar.pointer.hint_at = None;
        self.bar.pointer.leave_at = Some(Instant::now() + LEAVE_DELAY);
        self.reschedule_tick();
    }

    /// Show the name of the button under the pointer, or the windows of its
    /// program, unless a window of
    /// the shell is open: that one matters more.
    fn show_hint(&mut self) {
        let busy = self.launcher.state.open
            || self.calendar.open
            || self.workspace_popup.open
            || self.desktop_menu.open
            || !matches!(
                self.shared_popup,
                SharedPopup::None | SharedPopup::Hint(_) | SharedPopup::Preview(_)
            );
        let found = self.bar.pointer.over.and_then(|(left, width)| {
            let screen = self.popup_screen()?;
            let zone = screen.clicks.iter().find(|zone| zone.rect.x == left)?;
            let label = self.name_of(screen, &zone.action)?;
            let windows = match zone.action {
                ClickAction::Task(at) => screen.tasks.get(at)?.windows().cloned().collect(),
                _ => Vec::new(),
            };
            let place = (left + width / 2, screen.panel.width as i32);
            Some((label, windows, place))
        });
        let Some((label, windows, (middle, bar))) = found.filter(|_| !busy) else {
            self.drop_hint();
            return;
        };
        self.bar.pointer.leave_at = None;
        if self.show_preview(windows, middle, bar) {
            return;
        }
        let text = crate::popup_card::measure(&self.font, &label, T.hint_max_width);
        let width = (text + 2 * T.hint_padding).min(T.hint_max_width);
        let left = hint_left(middle, width, bar);
        self.place_popup(Popup::Shared);
        let hint = Hint {
            label,
            width: width as u32,
            along: Along::Left(left - crate::POPUP_SHADOW_PAD),
        };
        self.shared_popup = SharedPopup::Hint(hint);
        self.place_hint();
        let layer = &self.surfaces.network.layer;
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        if self.surfaces.network.configured {
            self.draw_hint(RepaintReason::Pointer);
        } else {
            layer.commit();
        }
    }

    /// The hint's place and size; sent before its map and with a configure.
    pub(crate) fn place_hint(&mut self) {
        let SharedPopup::Hint(hint) = &self.shared_popup else {
            return;
        };
        let layer = &self.surfaces.network.layer;
        crate::bar_place::popup(layer, hint.along);
        layer.set_exclusive_zone(0);
        layer.set_size(
            crate::popup_surface_w(hint.width),
            crate::popup_surface_h(T.hint_height as u32),
        );
    }

    pub(crate) fn close_hint(&mut self) {
        if !self.shared_popup.is_hint() && self.shared_popup.preview().is_none() {
            return;
        }
        self.shared_popup = SharedPopup::None;
        self.unmap_network_popup(CommitReason::Input);
    }

    /// What a button of the taskbar is called. The clock and the
    /// workspaces speak for themselves.
    fn name_of(&self, screen: &Screen, action: &ClickAction) -> Option<String> {
        let name = match action {
            ClickAction::Task(index) => return Some(screen.tasks.get(*index)?.name.clone()),
            ClickAction::ActivateStatusNotifierItem(index) => {
                let title = self.tray.items.get(*index)?.title.as_deref()?.trim();
                return (!title.is_empty()).then(|| title.to_string());
            }
            ClickAction::ToggleWeather => {
                let now = niwoe_sys::local_time::unix_now();
                let place = self.weather.choice.place.as_ref()?;
                let sky = self.weather.shown(now)?.0.sky.words();
                return Some(format!("{}: {sky}", place.name));
            }
            ClickAction::ToggleLauncher => t!("Hub"),
            ClickAction::ToggleNetworkPopup => t!("Quick settings and notifications"),
            ClickAction::ToggleSessionMenu => t!("Session"),
            ClickAction::StopSharing => t!("Stop sharing##screen"),
            ClickAction::TakeScreenshot => t!("Take a screenshot"),
            _ => return None,
        };
        Some(name.to_string())
    }
}

/// The left edge of a hint `width` wide over `middle`, kept on the monitor.
pub(crate) fn hint_left(middle: i32, width: i32, bar: i32) -> i32 {
    let last = (bar - width - T.card_gap).max(T.card_gap);
    (middle - width / 2).clamp(T.card_gap, last)
}

/// The place `x` belongs to among buttons given as (task, pin, right edge)
/// from left to right; beyond the last one it is the last.
fn place_at(places: impl Iterator<Item = (usize, usize, i32)>, x: f64) -> Option<(usize, usize)> {
    let mut last = None;
    for (task, pin, right) in places {
        last = Some((task, pin));
        if x < f64::from(right) {
            break;
        }
    }
    last
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dragged_program_lands_where_the_pointer_is() {
        let places = [(0, 0, 98), (1, 1, 144), (3, 3, 190)];
        let at = |x: f64| place_at(places.into_iter(), x).unwrap();
        assert_eq!(at(-20.0), (0, 0));
        assert_eq!(at(97.9), (0, 0));
        assert_eq!(at(98.0), (1, 1));
        assert_eq!(at(150.0), (3, 3));
        assert_eq!(at(1900.0), (3, 3));
        assert_eq!(place_at(std::iter::empty(), 5.0), None);
    }

    #[test]
    fn a_hint_stays_on_the_monitor() {
        assert_eq!(hint_left(26, 80, 1920), T.card_gap);
        assert_eq!(hint_left(960, 100, 1920), 910);
        assert_eq!(hint_left(1900, 100, 1920), 1920 - 100 - T.card_gap);
        assert_eq!(hint_left(50, 300, 200), T.card_gap);
    }
}
