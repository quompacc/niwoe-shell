//! The timers for everything the shell does at a set time.
//!
//! The wall-clock minute (clock, battery and what else [`NiwoeShell::tick`]
//! reads) comes from a [`MinuteTimer`] on `CLOCK_REALTIME`, so it is right
//! after a resume. Everything else (the end of the volume OSD, a
//! notification's expiry, the next frame of the power countdown, the next
//! audio check while PipeWire is still starting, the display trial, the
//! next network refresh while its popup is open) shares one monotonic timer
//! that sleeps until the earliest of those deadlines and is not armed at
//! all without one. Code that creates a new deadline calls
//! [`NiwoeShell::reschedule_tick`]; an idle shell wakes once a minute.

use std::time::{Duration, Instant};

use smithay_client_toolkit::reexports::calloop::{
    generic::Generic,
    timer::{TimeoutAction, Timer},
    Interest, LoopHandle, Mode, PostAction, RegistrationToken,
};
use wayland_client::QueueHandle;

use super::minute_timer::MinuteTimer;
use super::NiwoeShell;

/// Frame interval of the power-button countdown ring.
const COUNTDOWN_FRAME: Duration = Duration::from_millis(250);
/// Re-check interval while PipeWire is not ready yet, and while the OSD
/// slider is dragged (its hide time restarts on release).
const RECHECK: Duration = Duration::from_secs(1);

#[derive(Default)]
pub(crate) struct TickTimer {
    handle: Option<LoopHandle<'static, NiwoeShell>>,
    qh: Option<QueueHandle<NiwoeShell>>,
    /// The monotonic timer, while a deadline is pending.
    token: Option<RegistrationToken>,
    /// Counts re-arms, so a firing timer knows it was replaced meanwhile.
    generation: u64,
}

impl NiwoeShell {
    /// Start the timers. Called once, after the shell is built.
    pub(crate) fn install_tick(
        &mut self,
        handle: LoopHandle<'static, NiwoeShell>,
        qh: QueueHandle<NiwoeShell>,
    ) {
        match MinuteTimer::new() {
            Ok(timer) => {
                let tick_qh = qh.clone();
                let source = Generic::new(timer, Interest::READ, Mode::Level);
                let inserted = handle.insert_source(source, move |_, timer, shell| {
                    timer.drain();
                    shell.tick(&tick_qh);
                    // Deadlines made during the tick get their timer here.
                    shell.reschedule_tick();
                    Ok(PostAction::Continue)
                });
                if let Err(error) = inserted {
                    tracing::warn!("minute timer not registered: {error}");
                }
            }
            Err(error) => tracing::warn!("minute timer unavailable: {error}"),
        }
        self.tick_timer.handle = Some(handle);
        self.tick_timer.qh = Some(qh);
        self.reschedule_tick();
    }

    /// Re-arm the monotonic timer for the earliest deadline, or leave it
    /// off without one. Call after creating a deadline.
    pub(crate) fn reschedule_tick(&mut self) {
        let (Some(handle), Some(qh)) = (self.tick_timer.handle.clone(), self.tick_timer.qh.clone())
        else {
            return;
        };
        if let Some(token) = self.tick_timer.token.take() {
            handle.remove(token);
        }
        self.tick_timer.generation = self.tick_timer.generation.wrapping_add(1);
        let Some(deadline) = self.next_deadline(Instant::now()) else {
            return;
        };
        let generation = self.tick_timer.generation;
        let inserted = handle.insert_source(Timer::from_deadline(deadline), move |_, _, shell| {
            shell.tick(&qh);
            if shell.tick_timer.generation != generation {
                // The tick re-armed: that new timer carries on.
                return TimeoutAction::Drop;
            }
            match shell.next_deadline(Instant::now()) {
                Some(next) => TimeoutAction::ToInstant(next),
                None => {
                    shell.tick_timer.token = None;
                    TimeoutAction::Drop
                }
            }
        });
        match inserted {
            Ok(token) => self.tick_timer.token = Some(token),
            Err(error) => tracing::warn!("tick timer not scheduled: {error}"),
        }
    }

    /// The earliest monotonic deadline; `None` when nothing is pending.
    pub(crate) fn next_deadline(&self, now: Instant) -> Option<Instant> {
        let mut next: Option<Instant> = None;
        let mut consider = |at: Instant| {
            let at = at.max(now);
            next = Some(next.map_or(at, |next| next.min(at)));
        };
        if self.shared_popup.is_osd() {
            if self.audio.volume_dragging {
                consider(now + RECHECK);
            } else if let Some(hide_at) = self.audio.osd_hide_at {
                consider(hide_at);
            }
        }
        if let Some(at) = self.clipboard.refill_at() {
            consider(at);
        }
        if let Some(at) = self.bar.pointer.leave_at {
            consider(at);
        }
        if let Some(at) = self.bar.pointer.hint_at() {
            consider(at);
        }
        if let Some(at) = self.notifications.center.next_deadline(now) {
            consider(at);
        }
        if self.power.armed.is_some() {
            consider(now + COUNTDOWN_FRAME);
        }
        if !self.audio.settled && now < self.audio.poll_until {
            consider(now + RECHECK);
        }
        if let Some(trial) = &self.settings.display_trial {
            // Once a second for the countdown, and exactly at the end.
            consider(trial.deadline.min(now + RECHECK));
        }
        next
    }
}
