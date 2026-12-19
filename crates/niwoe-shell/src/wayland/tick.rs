//! One timer for everything the shell does at a set time.
//!
//! The timer sleeps until the earliest pending deadline: the next minute for
//! the clock, the end of the volume OSD, a notification's expiry, the next
//! frame of the power countdown, the next audio check while PipeWire is
//! still starting, or the next network refresh while quick settings are open. Code that creates a new deadline calls
//! [`NiwoeShell::reschedule_tick`]; an idle shell wakes once a minute.

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use smithay_client_toolkit::reexports::calloop::{
    timer::{TimeoutAction, Timer},
    LoopHandle, RegistrationToken,
};
use wayland_client::QueueHandle;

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
    token: Option<RegistrationToken>,
}

/// The instant the local wall clock reaches the next full minute.
fn next_minute(now: Instant) -> Instant {
    let since_epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let into_minute = Duration::from_nanos((since_epoch.as_nanos() % 60_000_000_000) as u64);
    // A few milliseconds late, so the formatted time has already changed.
    now + (Duration::from_secs(60) - into_minute) + Duration::from_millis(5)
}

impl NiwoeShell {
    /// Start the timer. Called once, after the shell is built.
    pub(crate) fn install_tick(
        &mut self,
        handle: LoopHandle<'static, NiwoeShell>,
        qh: QueueHandle<NiwoeShell>,
    ) {
        self.tick_timer.handle = Some(handle);
        self.tick_timer.qh = Some(qh);
        self.reschedule_tick();
    }

    /// Re-arm the timer for the earliest deadline. Call after creating one.
    pub(crate) fn reschedule_tick(&mut self) {
        let (Some(handle), Some(qh)) = (self.tick_timer.handle.clone(), self.tick_timer.qh.clone())
        else {
            return;
        };
        if let Some(token) = self.tick_timer.token.take() {
            handle.remove(token);
        }
        let timer = Timer::from_deadline(self.next_deadline(Instant::now()));
        let inserted = handle.insert_source(timer, move |_, _, shell| {
            shell.tick(&qh);
            TimeoutAction::ToInstant(shell.next_deadline(Instant::now()))
        });
        match inserted {
            Ok(token) => self.tick_timer.token = Some(token),
            Err(error) => tracing::warn!("tick timer not scheduled: {error}"),
        }
    }

    pub(crate) fn next_deadline(&self, now: Instant) -> Instant {
        let mut next = next_minute(now);
        let mut consider = |at: Instant| next = next.min(at.max(now));
        if self.volume_osd_open {
            if self.audio_volume_dragging {
                consider(now + RECHECK);
            } else if let Some(hide_at) = self.volume_osd_hide_at {
                consider(hide_at);
            }
        }
        for notification in &self.notifications {
            if let Some(ttl) = notification.expires_in {
                consider(notification.created_at + ttl);
            }
        }
        if self.armed_power.is_some() {
            consider(now + COUNTDOWN_FRAME);
        }
        if !self.audio_settled && now < self.audio_poll_until {
            consider(now + RECHECK);
        }
        if let Some(trial) = &self.display_trial {
            // Once a second for the countdown, and exactly at the end.
            consider(trial.deadline.min(now + RECHECK));
        }
        if self.network_popup_open {
            consider(self.network_polled_at + crate::network_watch::POPUP_REFRESH);
        }
        next
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_next_minute_is_at_most_a_minute_away() {
        let now = Instant::now();
        let next = next_minute(now);
        assert!(next > now);
        assert!(next <= now + Duration::from_secs(60) + Duration::from_millis(5));
    }
}
