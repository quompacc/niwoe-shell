//! Bluetooth status + control for the Settings "Bluetooth" page.
//!
//! Reads adapter state and the device list from `bluetoothctl` (BlueZ). The
//! read-only snapshot (adapter present, powered, scanning, devices) is cheap
//! and safe on the event loop. Mutations — power on/off, scan on/off, and
//! pair/connect/remove by address — block for seconds, so they run on a
//! background thread (mirrors the nmcli pattern). Parsers and argv builders are
//! pure and unit-tested; the runtime paths are verified against a virtual
//! `btvirt` adapter on the dev VM (see the bluetooth-test-setup memory).

use std::process::Command;
use std::time::Duration;

use niwoe_i18n::t;

/// bluetoothctl reads answer at once unless bluetoothd is wedged.
const READ_TIMEOUT: Duration = Duration::from_secs(3);
/// Connecting waits for the remote device.
const ACTION_TIMEOUT: Duration = Duration::from_secs(30);

/// A Bluetooth device as listed by `bluetoothctl`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BluetoothDevice {
    pub address: String,
    pub name: String,
    pub paired: bool,
    pub connected: bool,
    /// Percent, from a connected device that tells it.
    pub battery: Option<u8>,
}

impl BluetoothDevice {
    /// Its name, else its address, and the battery.
    pub(crate) fn label(&self) -> String {
        let name = if self.name.is_empty() {
            &self.address
        } else {
            &self.name
        };
        match self.battery {
            Some(percent) => format!("{name} · {percent} %"),
            None => name.clone(),
        }
    }
}

/// Snapshot of the default adapter and its known devices.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BluetoothSnapshot {
    /// False when no adapter / bluetoothctl is present.
    pub adapter_present: bool,
    pub powered: bool,
    pub scanning: bool,
    /// Device, pairing and connection reads all succeeded. Unknown state must
    /// not offer a pair action as though an existing pairing were absent.
    pub device_status_available: bool,
    pub devices: Vec<BluetoothDevice>,
}

impl BluetoothSnapshot {
    /// What the status tile says: the connected device, or how many.
    pub(crate) fn tile_detail(&self) -> String {
        if !self.powered {
            return t!("Off").to_string();
        }
        let connected: Vec<_> = self.devices.iter().filter(|d| d.connected).collect();
        match connected[..] {
            [] => t!("On##tile").to_string(),
            [device] => device.label(),
            _ => t!("{count} devices", count = connected.len()),
        }
    }

    /// Poll the current state. Best-effort and read-only; returns an
    /// adapter-absent snapshot if bluetoothctl is missing or errors.
    pub fn poll() -> Self {
        let Some(show) = run_bluetoothctl(&["show"]) else {
            return Self::default();
        };
        // `show` without a controller prints nothing useful; treat an output
        // without a "Controller" line as no adapter.
        if !show.contains("Controller") {
            return Self::default();
        }
        let devices = run_bluetoothctl(&["devices"]);
        let paired = devices
            .as_ref()
            .and_then(|_| run_bluetoothctl(&["devices", "Paired"]));
        let connected = devices
            .as_ref()
            .and_then(|_| run_bluetoothctl(&["devices", "Connected"]));
        let mut snapshot = snapshot_from_reads(
            &show,
            devices.as_deref(),
            paired.as_deref(),
            connected.as_deref(),
        );
        for device in snapshot.devices.iter_mut().filter(|d| d.connected) {
            device.battery =
                run_bluetoothctl(&["info", &device.address]).and_then(|info| battery(&info));
        }
        snapshot
    }
}

fn snapshot_from_reads(
    show: &str,
    list: Option<&str>,
    paired: Option<&str>,
    connected: Option<&str>,
) -> BluetoothSnapshot {
    let (Some(powered), Some(scanning)) = (
        read_show_flag(show, "Powered:"),
        read_show_flag(show, "Discovering:"),
    ) else {
        return BluetoothSnapshot::default();
    };
    if !show.contains("Controller") {
        return BluetoothSnapshot::default();
    }
    let devices = list
        .zip(paired)
        .zip(connected)
        .map(|((list, paired), connected)| {
            parse_devices(
                list,
                &parse_device_addresses(paired),
                &parse_device_addresses(connected),
            )
        });
    BluetoothSnapshot {
        adapter_present: true,
        powered,
        scanning,
        device_status_available: devices.is_some(),
        devices: devices.unwrap_or_default(),
    }
}

/// `Battery Percentage: 0x64 (100)` in `bluetoothctl info`.
fn battery(info: &str) -> Option<u8> {
    info.lines()
        .find_map(|line| line.trim().strip_prefix("Battery Percentage:"))
        .and_then(|value| value.split_once('('))
        .and_then(|(_, percent)| percent.trim_end().strip_suffix(')'))
        .and_then(|percent| percent.parse().ok())
        .filter(|percent| *percent <= 100)
}

/// Parse a `Key: value` flag from `bluetoothctl show`, true iff value is "yes".
#[cfg(test)]
pub(crate) fn parse_show_flag(show: &str, key: &str) -> bool {
    read_show_flag(show, key).unwrap_or(false)
}

fn read_show_flag(show: &str, key: &str) -> Option<bool> {
    show.lines()
        .map(str::trim)
        .find_map(|line| line.strip_prefix(key))
        .and_then(|v| match v.trim().to_ascii_lowercase().as_str() {
            "yes" => Some(true),
            "no" => Some(false),
            _ => None,
        })
}

/// Parse `Device <ADDR> <NAME>` lines into devices, flagging paired/connected
/// from the supplied address sets.
pub(crate) fn parse_devices(
    list: &str,
    paired: &[String],
    connected: &[String],
) -> Vec<BluetoothDevice> {
    list.lines()
        .filter_map(|line| {
            let rest = line.trim().strip_prefix("Device ")?;
            let (address, name) = rest.split_once(' ')?;
            let address = address.trim().to_string();
            if address.is_empty() {
                return None;
            }
            Some(BluetoothDevice {
                paired: paired.iter().any(|a| a == &address),
                connected: connected.iter().any(|a| a == &address),
                address,
                name: name.trim().to_string(),
                battery: None,
            })
        })
        .collect()
}

/// Extract just the addresses from `Device <ADDR> <NAME>` lines.
pub(crate) fn parse_device_addresses(list: &str) -> Vec<String> {
    list.lines()
        .filter_map(|line| {
            let rest = line.trim().strip_prefix("Device ")?;
            let addr = rest.split_whitespace().next()?;
            (!addr.is_empty()).then(|| addr.to_string())
        })
        .collect()
}

// ── Mutations (run off the event loop) ───────────────────────────────────────

/// `bluetoothctl power on|off` argv.
pub(crate) fn power_args(on: bool) -> Vec<String> {
    vec![
        "power".to_string(),
        if on { "on" } else { "off" }.to_string(),
    ]
}

/// `bluetoothctl pairable on|off` argv.
fn pairable_args(on: bool) -> Vec<String> {
    let word = if on { "on" } else { "off" };
    vec!["pairable".to_string(), word.to_string()]
}

/// `bluetoothctl --timeout <secs> scan on` argv. A plain one-shot `scan on`
/// does NOT persist discovery — bluetoothctl ties the scan to its D-Bus
/// connection, which ends when the process exits. `--timeout` keeps the
/// process (and thus discovery) alive for the given window, then auto-stops.
pub(crate) fn scan_args(secs: u32) -> Vec<String> {
    vec![
        "--timeout".to_string(),
        secs.to_string(),
        "scan".to_string(),
        "on".to_string(),
    ]
}

/// How long a single discovery run lasts (seconds).
pub const SCAN_DURATION_SECS: u32 = 10;

/// A Bluetooth address: six hex pairs separated by colons.
pub(crate) fn is_valid_address(addr: &str) -> bool {
    let parts: Vec<&str> = addr.split(':').collect();
    parts.len() == 6
        && parts
            .iter()
            .all(|p| p.len() == 2 && p.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// `bluetoothctl <verb> <addr>` argv for connect/disconnect/trust.
pub(crate) fn device_args(verb: &str, addr: &str) -> Vec<String> {
    vec![verb.to_string(), addr.to_string()]
}

/// Set adapter power. Off-thread: the controller change is not instant.
pub fn set_power(on: bool) {
    run_bluetoothctl_background(power_args(on));
}

/// Run a timed discovery (`SCAN_DURATION_SECS`). Off-thread: the background
/// thread blocks for the whole scan window, which must never be the event loop.
pub fn start_scan() {
    run_bluetoothctl_background(scan_args(SCAN_DURATION_SECS));
}

/// Pair, then trust and connect a device by address. Off-thread: it waits for
/// the other device and for the user, who may have a code to compare or to
/// type (`bluetooth_pairing`).
///
/// The adapter has to be `pairable` meanwhile: else the kernel turns every
/// pairing into one without bonding, also our own, and its key is lost with
/// the connection. Afterwards it is as it was, so nobody pairs from outside.
pub fn pair_device(addr: &str) {
    if !is_valid_address(addr) {
        tracing::warn!("bluetooth: ignoring pair request for a malformed address");
        return;
    }
    let addr = addr.to_string();
    std::thread::spawn(move || {
        let show = run_bluetoothctl(&["show"]).unwrap_or_default();
        let closed = read_show_flag(&show, "Pairable:") == Some(false);
        if closed {
            run_bluetoothctl_blocking(&pairable_args(true));
        }
        let paired = crate::bluetooth_pairing::pair(controller(&show), &addr);
        if closed {
            run_bluetoothctl_blocking(&pairable_args(false));
        }
        if paired {
            for verb in ["trust", "connect"] {
                run_bluetoothctl_blocking(&device_args(verb, &addr));
            }
        }
        action_done();
    });
}

/// The address in the first line of `bluetoothctl show`.
fn controller(show: &str) -> &str {
    show.lines()
        .find_map(|line| line.trim().strip_prefix("Controller "))
        .and_then(|rest| rest.split_whitespace().next())
        .unwrap_or_default()
}

/// Try once to reach the headphones or speakers paired before, unless some
/// are connected. They call the computer themselves only when they are
/// switched on after it. Blocking: for a worker.
pub(crate) fn reconnect_audio() {
    let list = |filter: &str| {
        run_bluetoothctl(&["devices", filter])
            .map(|list| parse_device_addresses(&list))
            .unwrap_or_default()
    };
    let audio = |addr: &String| {
        is_valid_address(addr)
            && run_bluetoothctl(&["info", addr]).is_some_and(|info| wants_reconnect(&info))
    };
    if list("Connected").iter().any(audio) {
        return;
    }
    for addr in list("Bonded").iter().filter(|addr| audio(addr)) {
        run_bluetoothctl_blocking(&device_args("connect", addr));
        if list("Connected").contains(addr) {
            return;
        }
    }
}

/// A trusted audio device in `bluetoothctl info`.
fn wants_reconnect(info: &str) -> bool {
    let icon = info
        .lines()
        .find_map(|line| line.trim().strip_prefix("Icon:"));
    read_show_flag(info, "Trusted:") == Some(true)
        && icon.is_some_and(|icon| icon.trim().starts_with("audio-"))
}

/// Connect an already-paired device by address. Off-thread.
pub fn connect_device(addr: &str) {
    if !is_valid_address(addr) {
        tracing::warn!("bluetooth: ignoring connect request for a malformed address");
        return;
    }
    run_bluetoothctl_background(device_args("connect", addr));
}

/// End the connection to a device; it stays paired. Off-thread.
pub(crate) fn disconnect_device(addr: &str) {
    if !is_valid_address(addr) {
        tracing::warn!("bluetooth: ignoring disconnect request for a malformed address");
        return;
    }
    run_bluetoothctl_background(device_args("disconnect", addr));
}

fn run_bluetoothctl(args: &[&str]) -> Option<String> {
    let mut command = Command::new("bluetoothctl");
    command.env("LC_ALL", "C").args(args);
    let output = crate::process::output_with_timeout(&mut command, READ_TIMEOUT)?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8(output.stdout).ok()
}

/// Set when a background bluetoothctl action finished or BlueZ reported a
/// change, so what is on screen reads the real state.
static ACTION_DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// BlueZ reported a change (`bluetooth_watch`).
pub(crate) fn changed() {
    action_done();
}

fn action_done() {
    ACTION_DONE.store(true, std::sync::atomic::Ordering::Release);
    crate::wake::wake();
}

/// Whether an action finished since the last call.
pub(crate) fn take_action_done() -> bool {
    ACTION_DONE.swap(false, std::sync::atomic::Ordering::AcqRel)
}

fn run_bluetoothctl_background(args: Vec<String>) {
    std::thread::spawn(move || {
        run_bluetoothctl_blocking(&args);
        action_done();
    });
}

fn run_bluetoothctl_blocking(args: &[String]) {
    let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let mut command = Command::new("bluetoothctl");
    command.env("LC_ALL", "C").args(&arg_refs);
    match crate::process::output_with_timeout(&mut command, ACTION_TIMEOUT) {
        Some(output) if output.status.success() => {}
        Some(output) => tracing::warn!("bluetoothctl {:?} exited with {}", args, output.status),
        None => tracing::warn!("bluetoothctl {:?} did not run or timed out", args),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn failed_device_or_pairing_reads_are_unknown_and_cannot_offer_guesswork() {
        let show = "Controller AA:BB:CC:DD:EE:FF\nPowered: yes\nDiscovering: no\n";
        let list = "Device AA:BB:CC:DD:EE:FF Headphones\n";
        for reads in [
            (None, Some(""), Some("")),
            (Some(list), None, Some("")),
            (Some(list), Some(""), None),
        ] {
            let result = super::snapshot_from_reads(show, reads.0, reads.1, reads.2);
            assert!(result.adapter_present && result.powered);
            assert!(!result.device_status_available && result.devices.is_empty());
        }
        let empty = super::snapshot_from_reads(show, Some(""), Some(""), Some(""));
        assert!(empty.device_status_available && empty.devices.is_empty());
        let connected = super::snapshot_from_reads(show, Some(list), Some(list), Some(list));
        assert!(
            connected.device_status_available
                && connected.devices[0].paired
                && connected.devices[0].connected
        );
        assert!(
            !super::snapshot_from_reads(
                "Controller AA\nPowered: invalid\nDiscovering: no\n",
                Some(""),
                Some(""),
                Some("")
            )
            .adapter_present
        );
        assert!(
            !super::snapshot_from_reads(
                "Controller AA\nDiscovering: no\n",
                Some(""),
                Some(""),
                Some("")
            )
            .adapter_present
        );
    }
    use super::*;

    #[test]
    fn parse_show_flag_reads_yes_no() {
        let show = "Controller 00:AA:01:00:00:00 (public)\n\tPowered: yes\n\tDiscovering: no\n";
        assert!(parse_show_flag(show, "Powered:"));
        assert!(!parse_show_flag(show, "Discovering:"));
        assert!(!parse_show_flag(show, "Missing:"));
    }

    #[test]
    fn parse_devices_flags_paired_and_connected() {
        let list = "Device AA:BB:CC:DD:EE:FF My Headphones\nDevice 11:22:33:44:55:66 Keyboard\n";
        let paired = vec!["AA:BB:CC:DD:EE:FF".to_string()];
        let connected = vec!["AA:BB:CC:DD:EE:FF".to_string()];
        let devices = parse_devices(list, &paired, &connected);
        assert_eq!(devices.len(), 2);
        assert_eq!(devices[0].address, "AA:BB:CC:DD:EE:FF");
        assert_eq!(devices[0].name, "My Headphones");
        assert!(devices[0].paired && devices[0].connected);
        assert_eq!(devices[1].name, "Keyboard");
        assert!(!devices[1].paired && !devices[1].connected);
    }

    #[test]
    fn parse_device_addresses_extracts_addrs() {
        let list =
            "Device AA:BB:CC:DD:EE:FF My Headphones\ngarbage line\nDevice 11:22:33:44:55:66 Kbd\n";
        assert_eq!(
            parse_device_addresses(list),
            vec![
                "AA:BB:CC:DD:EE:FF".to_string(),
                "11:22:33:44:55:66".to_string()
            ]
        );
    }

    #[test]
    fn the_adapter_in_use_is_named_first() {
        let show = "Controller 00:AA:01:00:00:00 (public)\n\tName: Controller x\n";
        assert_eq!(controller(show), "00:AA:01:00:00:00");
        assert_eq!(controller("No default controller available\n"), "");
    }

    #[test]
    fn address_validation() {
        assert!(is_valid_address("AA:BB:CC:DD:EE:FF"));
        assert!(is_valid_address("aa:bb:cc:dd:ee:0f"));
        assert!(!is_valid_address("--help"));
        assert!(!is_valid_address("AA:BB"));
        assert!(!is_valid_address("AA:BB:CC:DD:EE:GG"));
        assert!(!is_valid_address("AA:BB:CC:DD:EE:FF:00"));
        assert!(!is_valid_address(""));
    }

    #[test]
    fn the_tile_names_the_connected_device() {
        let device = |name: &str, connected| BluetoothDevice {
            address: "AA:BB:CC:DD:EE:FF".into(),
            name: name.into(),
            paired: true,
            connected,
            battery: None,
        };
        let mut state = BluetoothSnapshot {
            adapter_present: true,
            powered: true,
            devices: vec![device("Keyboard", false), device("Headphones", true)],
            ..Default::default()
        };
        assert_eq!(state.tile_detail(), "Headphones");
        state.devices[1].battery = battery("\tBattery Percentage: 0x64 (100)\n");
        assert_eq!(state.tile_detail(), "Headphones · 100 %");
        state.devices[0].connected = true;
        assert!(state.tile_detail().contains('2'));
        state.powered = false;
        assert_eq!(state.tile_detail(), t!("Off"));
    }

    #[test]
    fn only_trusted_audio_devices_are_called() {
        let info = "Device AA\n\tIcon: audio-headset\n\tTrusted: yes\n";
        assert!(wants_reconnect(info));
        assert!(!wants_reconnect(&info.replace("yes", "no")));
        assert!(!wants_reconnect(&info.replace("audio-headset", "phone")));
    }

    #[test]
    fn argv_builders() {
        assert_eq!(pairable_args(true), vec!["pairable", "on"]);
        assert_eq!(pairable_args(false), vec!["pairable", "off"]);
        assert_eq!(power_args(true), vec!["power", "on"]);
        assert_eq!(power_args(false), vec!["power", "off"]);
        assert_eq!(scan_args(10), vec!["--timeout", "10", "scan", "on"]);
        assert_eq!(device_args("trust", "AA:BB"), vec!["trust", "AA:BB"]);
    }
}
