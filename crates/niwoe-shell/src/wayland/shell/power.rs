//! Battery, power profile, idle blanking and the armed power button.

pub(crate) struct PowerState {
    // Hover tracking
    // Current popup window IDs (ordered for display)
    // Cache: window_id -> (width, height, xrgb8888 bytes)
    // Icon center x for the currently open popup, used to recenter on resize
    // Power-button arming for confirm-twice destructive actions.
    // Stores button id + arm timestamp. None = no button is armed.
    pub(crate) armed: Option<(String, std::time::Instant)>,
    pub(crate) battery: niwoe_sysfs::BatterySnapshot,
    /// Active power profile (Eco/Standard/Full), used to tint the battery icon.
    pub(crate) profile: Option<crate::power_profile::PowerProfile>,
    pub(crate) idle_timeout_secs: Option<u64>,
    /// Lock the session when idle blanking powers the monitors off.
    pub(crate) lock_on_idle: bool,
    pub(crate) idle: crate::idle::Idle,
    /// Suspend available, restart pending: shown in the session menus.
    pub(crate) session: crate::system_power::SessionAbilities,
}
