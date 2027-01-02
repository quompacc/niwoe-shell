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
    /// How bright the built-in screen is, in percent; `None` without one.
    pub(crate) brightness: Option<u8>,
    pub(crate) idle_timeout_secs: Option<u64>,
    /// Lock the session when idle blanking powers the monitors off.
    pub(crate) lock_on_idle: bool,
    /// Suspend by itself after so many seconds without input.
    pub(crate) suspend_after_secs: Option<u64>,
    pub(crate) idle: crate::idle::Idle,
    /// Suspend available, restart pending: shown in the session menus.
    pub(crate) session: crate::system_power::SessionAbilities,
}

impl PowerState {
    /// Watch for idle time as the settings say now.
    pub(crate) fn follow_idle(&mut self) {
        self.idle.set(crate::idle::Settings {
            blank_after: self.idle_timeout_secs,
            lock_on_idle: self.lock_on_idle,
            suspend_after: self.suspend_after_secs,
        });
    }

    /// What the Power page shows beside the screen's own settings.
    pub(crate) fn page(&self) -> crate::settings_view::PowerPage {
        crate::settings_view::PowerPage {
            profile: self.profile,
            can_suspend: self.session.can_suspend,
            suspend_after: self.suspend_after_secs,
        }
    }
}
