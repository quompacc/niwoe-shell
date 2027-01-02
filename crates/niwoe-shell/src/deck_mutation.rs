//! Bounded background mutations. No persistent worker or idle backend polling.
use std::sync::mpsc::{self, Receiver, TryRecvError};

use crate::{
    audio::{AudioSnapshot, Flow},
    power_profile::PowerProfile,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Status {
    #[default]
    Idle,
    Pending,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AudioChange {
    Volume(u8),
    Mute(bool),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct AudioRequest {
    pub flow: Flow,
    pub device: u32,
    pub change: AudioChange,
}

impl AudioRequest {
    fn confirmed(self, snapshot: &AudioSnapshot) -> bool {
        snapshot.default_of(self.flow).is_some_and(|device| {
            device.id == self.device
                && match self.change {
                    AudioChange::Volume(value) => device.volume_percent == Some(value),
                    AudioChange::Mute(value) => device.muted == value,
                }
        })
    }

    fn run(self) -> (AudioSnapshot, bool) {
        let before = AudioSnapshot::poll();
        if !before
            .default_of(self.flow)
            .is_some_and(|d| d.id == self.device)
        {
            return (before, false);
        }
        if !self.confirmed(&before) {
            match self.change {
                AudioChange::Volume(value) => crate::audio::set_volume(self.flow, value),
                AudioChange::Mute(_) => crate::audio::toggle_mute(self.flow),
            }
        }
        let observed = AudioSnapshot::poll();
        let confirmed = self.confirmed(&observed);
        (observed, confirmed)
    }
}

/// One worker plus at most one replacement volume request. Other requests do
/// not queue while busy; controls communicate that via their pending state.
pub(crate) struct Job<T> {
    receiver: Option<Receiver<(T, bool)>>,
    pub status: Status,
}

impl<T> Default for Job<T> {
    fn default() -> Self {
        Self {
            receiver: None,
            status: Status::Idle,
        }
    }
}

impl<T: Send + 'static> Job<T> {
    fn start(&mut self, work: impl FnOnce() -> (T, bool) + Send + 'static) {
        let (tx, rx) = mpsc::sync_channel(1);
        match std::thread::Builder::new()
            .name("deck-mutation".into())
            .spawn(move || {
                let _ = tx.send(work());
                crate::wake::wake();
            }) {
            Ok(_) => {
                self.receiver = Some(rx);
                self.status = Status::Pending;
            }
            Err(_) => self.status = Status::Failed,
        }
    }

    pub fn poll(&mut self) -> Option<Option<T>> {
        match self.receiver.as_ref()?.try_recv() {
            Ok((observed, confirmed)) => {
                self.receiver = None;
                self.status = if confirmed {
                    Status::Idle
                } else {
                    Status::Failed
                };
                Some(Some(observed))
            }
            Err(TryRecvError::Disconnected) => {
                self.receiver = None;
                self.status = Status::Failed;
                Some(None)
            }
            Err(TryRecvError::Empty) => None,
        }
    }
}

#[derive(Default)]
pub(crate) struct DeckMutation {
    pub audio: Job<AudioSnapshot>,
    pub power: Job<Option<PowerProfile>>,
    pub session: Job<crate::system_power::SessionAbilities>,
    /// The light of the built-in screen, in percent.
    pub brightness: Job<Option<u8>>,
    queued_brightness: Option<u8>,
    queued_volume: Option<AudioRequest>,
    requested_volume: Option<(Flow, u8)>,
}

impl DeckMutation {
    pub fn asked_volume(&self) -> Option<(Flow, u8)> {
        self.requested_volume
    }

    /// The volume asked for and not yet confirmed.
    pub fn requested_volume(&self, flow: Flow) -> Option<u8> {
        let asked = self.requested_volume.filter(|(of, _)| *of == flow);
        asked.map(|(_, volume)| volume)
    }

    pub fn audio(&mut self, request: AudioRequest) {
        if let AudioChange::Volume(value) = request.change {
            self.requested_volume = Some((request.flow, value));
        }
        if self.audio.status == Status::Pending {
            if matches!(request.change, AudioChange::Volume(_)) {
                self.queued_volume = Some(request);
            }
        } else {
            self.audio.start(move || request.run());
        }
    }

    pub fn poll_audio(&mut self) -> Option<Option<AudioSnapshot>> {
        let completed = self.audio.poll()?;
        if let Some(request) = self.queued_volume.take() {
            self.audio.start(move || request.run());
        } else {
            self.requested_volume = None;
        }
        Some(completed)
    }

    /// Set the light; of what comes faster than it can be set, the last.
    pub fn brightness(&mut self, percent: u8) {
        if self.brightness.status == Status::Pending {
            self.queued_brightness = Some(percent);
            return;
        }
        self.brightness.start(move || {
            let now = niwoe_ctl::backlight::set(percent);
            (now.or_else(niwoe_ctl::backlight::read), now.is_some())
        });
    }

    pub fn read_brightness(&mut self) {
        if self.brightness.status != Status::Pending {
            self.brightness
                .start(|| (niwoe_ctl::backlight::read(), true));
        }
    }

    /// What the light is now, once nothing more waits to be set.
    pub fn poll_brightness(&mut self) -> Option<Option<u8>> {
        let completed = self.brightness.poll()?;
        if let Some(percent) = self.queued_brightness.take() {
            self.brightness(percent);
            return None;
        }
        completed
    }

    /// Read the active profile without changing it.
    pub fn read_power(&mut self) {
        if self.power.status != Status::Pending {
            self.power.start(|| (crate::power_profile::current(), true));
        }
    }

    /// Read what the session menus may offer (suspend, restart pending).
    pub fn read_session(&mut self) {
        if self.session.status != Status::Pending {
            self.session
                .start(|| (crate::system_power::SessionAbilities::read(), true));
        }
    }

    pub fn power(&mut self, profile: PowerProfile) {
        if self.power.status != Status::Pending {
            self.power.start(move || {
                let accepted = crate::power_profile::set(profile);
                let observed = crate::power_profile::current();
                (observed, accepted && observed == Some(profile))
            });
        }
    }
}

#[cfg(test)]
#[path = "deck_mutation_tests.rs"]
mod tests;
