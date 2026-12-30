//! Bluetooth headphones that connect get the sound at once: who switches
//! them on wants to hear with them. WirePlumber alone stays with an output
//! that was chosen by hand before.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Headphones that change to their headset mode for a call go and come
/// back; that is no new connection.
const SAME: Duration = Duration::from_secs(10);

/// The outputs over Bluetooth that were seen, by their node's name, and
/// since when they are gone.
#[derive(Default)]
pub(super) struct Headphones {
    seen: HashMap<String, Option<Instant>>,
    /// Whether the first look was taken.
    started: bool,
}

impl Headphones {
    /// Looks at the outputs there are now and gives the sound to new ones.
    pub(super) fn follow(&mut self) {
        let Some(status) = super::wpctl::status_by_node() else {
            return;
        };
        // The shell started again within a session: they are not new.
        let known = !self.started && !first_of_session();
        if let Some(id) = self.came(&status, Instant::now(), known) {
            tracing::info!(id, "headphones connected; the sound goes to them");
            super::set_default_device(id);
        }
    }

    /// The output that came since the last look, unless all are `known`.
    fn came(&mut self, status: &str, now: Instant, known: bool) -> Option<u32> {
        self.started = true;
        let here = super::wpctl::bluetooth_outputs(status);
        self.seen.retain(|name, gone| {
            if !here.iter().any(|(_, there)| there == name) {
                gone.get_or_insert(now);
            }
            gone.is_none_or(|since| now.duration_since(since) < SAME)
        });
        let mut new = None;
        for (id, name) in here {
            if self.seen.insert(name, None).is_none() && !known {
                new = Some(id);
            }
        }
        new
    }
}

/// Whether this is the shell's first start in this session.
fn first_of_session() -> bool {
    let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from) else {
        return false;
    };
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(dir.join("niwoe-headphones"))
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status(bluetooth: Option<u32>) -> String {
        let own = bluetooth.map_or(String::new(), |id| {
            format!(" │      {id}. bluez_output.AA_BB_CC_DD_EE_FF.1 [vol: 0.50]\n")
        });
        format!(
            "Audio\n ├─ Sinks:\n │  *   58. alsa_output.pci-0000_01_00.1.hdmi-stereo [vol: 0.87]\n{own} │  \n ├─ Sources:\n"
        )
    }

    #[test]
    fn who_connects_gets_the_sound_once() {
        let (mut heads, start) = (Headphones::default(), Instant::now());
        let at = |s| start + Duration::from_secs(s);
        assert_eq!(heads.came(&status(None), at(0), false), None);
        assert_eq!(heads.came(&status(Some(86)), at(1), false), Some(86));
        // Another output chosen by hand stays, however long that is ago.
        assert_eq!(heads.came(&status(Some(86)), at(900), false), None);
        // The headset mode for a call.
        assert_eq!(heads.came(&status(None), at(901), false), None);
        assert_eq!(heads.came(&status(Some(90)), at(903), false), None);
        // Switched off and on again.
        assert_eq!(heads.came(&status(None), at(910), false), None);
        assert_eq!(heads.came(&status(Some(95)), at(960), false), Some(95));
    }

    #[test]
    fn a_shell_that_starts_again_changes_nothing() {
        let (mut heads, now) = (Headphones::default(), Instant::now());
        assert_eq!(heads.came(&status(Some(86)), now, true), None);
        assert_eq!(heads.came(&status(Some(86)), now, false), None);
    }
}
