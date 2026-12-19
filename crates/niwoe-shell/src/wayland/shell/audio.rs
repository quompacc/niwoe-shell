//! Audio: the mixer snapshot, the startup re-poll, the volume OSD and the
//! audio popup's size.

use std::time::Instant;

pub(crate) struct AudioUi {
    pub(crate) popup_width: u32,
    pub(crate) popup_height: u32,
    /// True while the pointer is dragging the volume slider in the volume OSD, so
    /// motion events keep updating the level until the button is released.
    pub(crate) volume_dragging: bool,
    /// Latest locally-previewed Quick Settings volume while the pointer is
    /// dragging. The mixer is updated once on release to keep motion smooth.
    pub(crate) quick_settings_volume_pending: Option<u8>,
    /// Set by the IPC handler when a volume key arrives; the redraw pass (which
    /// has a QueueHandle) opens/refreshes the OSD surface.
    pub(crate) osd_pending: bool,
    /// When the OSD should auto-hide; reset on every volume change.
    pub(crate) osd_hide_at: Option<Instant>,
    pub(crate) osd_width: u32,
    pub(crate) osd_height: u32,
    pub(crate) snapshot: crate::audio::AudioSnapshot,
    /// Once true, the audio stack has settled (running + default sink) and the
    /// startup re-poll stops. Until then `tick()` re-polls audio every second so
    /// a late PipeWire/WirePlumber no longer leaves a stale muted icon (AUDIO-1).
    pub(crate) settled: bool,
    /// Deadline after which the startup audio re-poll gives up, bounding `wpctl`
    /// spawns on machines that never expose a sink (e.g. no audio hardware).
    pub(crate) poll_until: Instant,
    pub(crate) dirty: bool,
}
