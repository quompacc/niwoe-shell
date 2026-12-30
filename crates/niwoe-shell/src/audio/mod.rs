//! Audio status and control for the panel and settings.
//!
//! The backend drives PipeWire through `wpctl`.

mod headphones;
pub(crate) mod mic_test;
pub(crate) mod watch;
mod wpctl;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AudioSnapshot {
    pub(crate) mic_test: mic_test::MicTest,
    pub(crate) service: AudioServiceState,
    pub(crate) default_output: Option<AudioDevice>,
    pub(crate) default_input: Option<AudioDevice>,
    pub(crate) outputs: Vec<AudioDevice>,
    pub(crate) inputs: Vec<AudioDevice>,
    /// Programs that record from a microphone right now.
    pub(crate) listening: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AudioServiceState {
    Running,
    Unavailable,
}

/// Which way the sound goes: out of the machine or into it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Flow {
    Out,
    In,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AudioDevice {
    pub(crate) id: u32,
    pub(crate) name: String,
    pub(crate) volume_percent: Option<u8>,
    pub(crate) muted: bool,
    pub(crate) is_default: bool,
}

impl AudioSnapshot {
    pub(crate) fn poll() -> Self {
        Self {
            mic_test: mic_test::state(),
            ..wpctl::snapshot()
        }
    }

    pub(crate) fn default_of(&self, flow: Flow) -> Option<&AudioDevice> {
        match flow {
            Flow::Out => self.default_output.as_ref(),
            Flow::In => self.default_input.as_ref(),
        }
    }

    /// Shows a volume that was asked for before it is confirmed.
    pub(crate) fn show_volume(&mut self, flow: Flow, percent: u8) {
        let device = match flow {
            Flow::Out => self.default_output.as_mut(),
            Flow::In => self.default_input.as_mut(),
        };
        if let Some(device) = device {
            device.volume_percent = Some(percent);
        }
    }

    pub(crate) fn unavailable() -> Self {
        Self {
            mic_test: Default::default(),
            service: AudioServiceState::Unavailable,
            default_output: None,
            default_input: None,
            outputs: Vec::new(),
            inputs: Vec::new(),
            listening: Vec::new(),
        }
    }

    /// True once the audio stack is up *and* a default sink is known — i.e. the
    /// snapshot reflects real device state rather than a startup race. The panel
    /// re-polls on each tick until this holds (see `NiwoeShell::tick`), so a
    /// late-starting PipeWire/WirePlumber no longer leaves a stale muted icon.
    pub(crate) fn is_settled(&self) -> bool {
        self.service == AudioServiceState::Running && self.default_output.is_some()
    }

    /// Whether the same output became louder, quieter, muted or audible
    /// since `before`. Another output is no change of the volume.
    pub(crate) fn volume_differs(&self, before: &AudioSnapshot) -> bool {
        match (&self.default_output, &before.default_output) {
            (Some(now), Some(old)) => {
                now.id == old.id
                    && old.volume_percent.is_some()
                    && (now.volume_percent, now.muted) != (old.volume_percent, old.muted)
            }
            _ => false,
        }
    }

    /// Whether the same microphone was switched off or on since `before`.
    pub(crate) fn microphone_switched(&self, before: &AudioSnapshot) -> bool {
        match (&self.default_input, &before.default_input) {
            (Some(now), Some(old)) => now.id == old.id && now.muted != old.muted,
            _ => false,
        }
    }

    pub(crate) fn panel_label(&self) -> String {
        let Some(output) = self.default_output.as_ref() else {
            return "AUD".to_string();
        };
        if output.muted {
            return "MUT".to_string();
        }
        output
            .volume_percent
            .map(|volume| format!("{}%", volume))
            .unwrap_or_else(|| "AUD".to_string())
    }

    pub(crate) fn icon_name(&self) -> &'static str {
        let Some(output) = self.default_output.as_ref() else {
            return "audio-volume-muted-symbolic";
        };
        if output.muted {
            return "audio-volume-muted-symbolic";
        }
        match output.volume_percent {
            Some(0) => "audio-volume-muted-symbolic",
            Some(value) if value < 35 => "audio-volume-low-symbolic",
            Some(value) if value < 70 => "audio-volume-medium-symbolic",
            Some(_) => "audio-volume-high-symbolic",
            None => "audio-volume-medium-symbolic",
        }
    }
}

/// Result of the latest [`change_in_background`], picked up on wake.
static CHANGED: std::sync::Mutex<Option<AudioSnapshot>> = std::sync::Mutex::new(None);

/// Run a wpctl change and a fresh poll off the event loop; each wpctl call
/// may wait up to its timeout when PipeWire hangs. [`take_changed`] then
/// returns the new state.
pub(crate) fn change_in_background(change: impl FnOnce() + Send + 'static) {
    let spawned = std::thread::Builder::new()
        .name("niwoe-audio-change".into())
        .spawn(move || {
            change();
            show_state();
        });
    if let Err(error) = spawned {
        tracing::warn!("audio change not started: {error}");
    }
}

/// Read the state on this worker thread and hand it to the event loop.
fn show_state() {
    let snapshot = AudioSnapshot::poll();
    if let Ok(mut slot) = CHANGED.lock() {
        *slot = Some(snapshot);
    }
    crate::wake::wake();
}

/// The audio state after the last background change, once.
pub(crate) fn take_changed() -> Option<AudioSnapshot> {
    CHANGED.lock().ok()?.take()
}

/// Set the volume of the default output or microphone to `percent`
/// (0..=100). Best-effort: a failing backend never breaks the caller.
pub(crate) fn set_volume(flow: Flow, percent: u8) {
    wpctl::set_volume(flow, percent);
}

/// Toggle mute on the default output or microphone. Best-effort.
pub(crate) fn toggle_mute(flow: Flow) {
    wpctl::toggle_mute(flow);
}

/// Make the device with the given id the default of its kind. Best-effort.
pub(crate) fn set_default_device(id: u32) {
    wpctl::set_default(id);
}

#[cfg(test)]
mod tests {
    use super::{AudioServiceState, AudioSnapshot};

    #[test]
    fn unavailable_snapshot_uses_muted_panel_fallback() {
        let snapshot = AudioSnapshot::unavailable();
        assert_eq!(snapshot.service, AudioServiceState::Unavailable);
        assert_eq!(snapshot.panel_label(), "AUD");
        assert_eq!(snapshot.icon_name(), "audio-volume-muted-symbolic");
    }

    #[test]
    fn only_the_same_output_changes_its_volume() {
        let state = |id, volume_percent, muted| AudioSnapshot {
            default_output: Some(super::AudioDevice {
                id,
                name: "x".into(),
                volume_percent,
                muted,
                is_default: true,
            }),
            ..AudioSnapshot::unavailable()
        };
        let before = state(1, Some(40), false);
        assert!(state(1, Some(45), false).volume_differs(&before));
        assert!(state(1, Some(40), true).volume_differs(&before));
        assert!(!state(1, Some(40), false).volume_differs(&before));
        assert!(!state(2, Some(80), false).volume_differs(&before));
        assert!(!before.volume_differs(&AudioSnapshot::unavailable()));
        assert!(!AudioSnapshot::unavailable().volume_differs(&before));
    }

    #[test]
    fn only_the_same_microphone_is_switched() {
        let state = |id, muted| AudioSnapshot {
            default_input: Some(super::AudioDevice {
                id,
                name: "x".into(),
                volume_percent: Some(50),
                muted,
                is_default: true,
            }),
            ..AudioSnapshot::unavailable()
        };
        assert!(state(1, true).microphone_switched(&state(1, false)));
        assert!(!state(1, true).microphone_switched(&state(1, true)));
        assert!(!state(2, true).microphone_switched(&state(1, false)));
        assert!(!state(1, true).microphone_switched(&AudioSnapshot::unavailable()));
    }

    #[test]
    fn unavailable_snapshot_is_not_settled() {
        // The startup-race state: stack down / no default sink -> keep re-polling.
        assert!(!AudioSnapshot::unavailable().is_settled());
    }

    #[test]
    fn running_with_default_output_is_settled() {
        use super::{AudioDevice, AudioServiceState};
        let snapshot = AudioSnapshot {
            mic_test: Default::default(),
            service: AudioServiceState::Running,
            default_output: Some(AudioDevice {
                id: 1,
                name: "Speakers".to_string(),
                volume_percent: Some(65),
                muted: false,
                is_default: true,
            }),
            default_input: None,
            outputs: Vec::new(),
            inputs: Vec::new(),
            listening: Vec::new(),
        };
        assert!(snapshot.is_settled());
    }

    #[test]
    fn running_without_default_output_is_not_settled() {
        // PipeWire up but WirePlumber hasn't selected a sink yet -> not settled.
        let snapshot = AudioSnapshot {
            mic_test: Default::default(),
            service: AudioServiceState::Running,
            default_output: None,
            default_input: None,
            outputs: Vec::new(),
            inputs: Vec::new(),
            listening: Vec::new(),
        };
        assert!(!snapshot.is_settled());
    }
}
