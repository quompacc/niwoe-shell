//! Whether the machine has a network link, read from `/sys/class/net`.
//!
//! This is the kernel's view (`operstate`), not NetworkManager's: it needs no
//! daemon and no subprocess, which keeps the lock screen small. A link that is
//! up may still lack an address or internet access.

use std::fs;

const NET: &str = "/sys/class/net";

/// The kind of link that is up, wired before wireless when both are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Link {
    Wired,
    Wireless,
}

impl Link {
    /// The link of this machine, `None` without one.
    pub fn read() -> Option<Link> {
        let entries = fs::read_dir(NET).ok()?;
        let mut links = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            links.push(Interface {
                // Virtual interfaces (lo, bridges, veth, tun) have no device.
                physical: path.join("device").exists(),
                wireless: path.join("wireless").exists() || path.join("phy80211").exists(),
                up: crate::battery::read_trim(&path.join("operstate")).as_deref() == Some("up"),
            });
        }
        pick(&links)
    }
}

#[derive(Debug, Clone, Copy)]
struct Interface {
    physical: bool,
    wireless: bool,
    up: bool,
}

fn pick(links: &[Interface]) -> Option<Link> {
    let up = |wireless: bool| {
        links
            .iter()
            .any(|link| link.physical && link.up && link.wireless == wireless)
    };
    if up(false) {
        Some(Link::Wired)
    } else if up(true) {
        Some(Link::Wireless)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn iface(physical: bool, wireless: bool, up: bool) -> Interface {
        Interface {
            physical,
            wireless,
            up,
        }
    }

    #[test]
    fn wired_wins_over_wireless() {
        let links = [iface(true, true, true), iface(true, false, true)];
        assert_eq!(pick(&links), Some(Link::Wired));
    }

    #[test]
    fn only_wireless_up() {
        let links = [iface(true, true, true), iface(true, false, false)];
        assert_eq!(pick(&links), Some(Link::Wireless));
    }

    #[test]
    fn virtual_links_do_not_count() {
        // lo and a bridge are up, the real card is down.
        let links = [
            iface(false, false, true),
            iface(false, false, true),
            iface(true, false, false),
        ];
        assert_eq!(pick(&links), None);
    }

    #[test]
    fn read_does_not_panic() {
        let _ = Link::read();
    }
}
