use niwoe_i18n::t;
use std::{
    io::Write,
    process::{Command, Stdio},
};

use super::{ConnectionKind, NetworkState};

const GENERAL_ARGS: [&str; 5] = ["-t", "-f", "STATE,CONNECTIVITY", "general", "status"];
const DEVICE_ARGS: [&str; 5] = [
    "-t",
    "-f",
    "TYPE,STATE,CONNECTION,DEVICE",
    "device",
    "status",
];
const WIFI_ARGS: [&str; 6] = ["-t", "-f", "IN-USE,SIGNAL,SSID", "dev", "wifi", "list"];
pub(super) const CONNECTION_LIST_ARGS: [&str; 5] =
    ["-t", "-f", "NAME,TYPE,DEVICE", "connection", "show"];
pub(super) const WIFI_SCAN_ARGS: [&str; 6] = [
    "-t",
    "-f",
    "IN-USE,SIGNAL,SECURITY,BSSID,SSID",
    "dev",
    "wifi",
    "list",
];

/// A saved NetworkManager connection profile, as shown on the Settings
/// network page. `active` mirrors whether the profile currently has a device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectionProfile {
    pub name: String,
    /// Human-facing type label ("Ethernet", "WLAN", "VPN", …).
    pub type_label: String,
    pub active: bool,
}

/// A Wi-Fi network from a scan, as shown on the Settings network page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WifiNetwork {
    pub ssid: String,
    /// Signal strength 0..=100.
    pub signal: u8,
    /// True when the network advertises any security (WPA/WEP/802.1X).
    pub secured: bool,
    /// True when this is the currently-connected network (nmcli IN-USE "*").
    pub in_use: bool,
    /// The access point listed for this SSID (`AA:BB:CC:DD:EE:FF`); used to
    /// connect when the SSID cannot be passed to nmcli as an argument.
    pub bssid: String,
}

pub struct NetworkController {
    last_state: NetworkState,
}

impl NetworkController {
    pub fn new() -> Self {
        Self {
            last_state: NetworkState::Offline,
        }
    }

    /// Take a state read on a worker; true when it differs from the last.
    pub fn apply(&mut self, next: NetworkState) -> bool {
        let changed = next != self.last_state;
        self.last_state = next;
        changed
    }

    pub fn state(&self) -> &NetworkState {
        &self.last_state
    }
}

/// Read the primary connection from NetworkManager. Runs up to three
/// nmcli calls with a timeout each, so call it off the event loop.
pub fn read_state() -> NetworkState {
    let general_output = run_nmcli(&GENERAL_ARGS);
    let device_output = run_nmcli(&DEVICE_ARGS);

    let mut next = match (general_output, device_output) {
        (Some(general), Some(device)) => parse_state(&general, &device),
        _ => NetworkState::Offline,
    };

    if matches!(
        next,
        NetworkState::Connected {
            kind: ConnectionKind::Wifi { .. },
            ..
        }
    ) {
        let signal = run_nmcli(&WIFI_ARGS)
            .as_deref()
            .and_then(parse_wifi_signal_from_scan);
        if let NetworkState::Connected {
            kind: ConnectionKind::Wifi { signal: current },
            ..
        } = &mut next
        {
            *current = signal;
        }
    }

    next
}

pub(crate) fn parse_state(general: &str, device: &str) -> NetworkState {
    let Some(general_line) = general.lines().map(str::trim).find(|line| !line.is_empty()) else {
        return NetworkState::Offline;
    };
    let general_fields = parse_terse_fields(general_line);
    if general_fields.len() < 2 {
        return NetworkState::Offline;
    }

    // nmcli emits multi-word states like "connected (local only)" or
    // "connected (site only)" when there's a working LAN connection but
    // limited or no internet. The device loop below already does the
    // same lenient check on per-device STATE; accept any "connected*"
    // here too so a local-only LAN still shows in the tray instead of
    // being misreported as Disconnected.
    let state = general_fields[0].to_ascii_lowercase();
    if !state.starts_with("connected") {
        return NetworkState::Disconnected;
    }

    let mut wifi_connection: Option<String> = None;
    let mut vpn_connection: Option<String> = None;
    let mut other_connection: Option<String> = None;

    for raw_line in device.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let fields = parse_terse_fields(line);
        if fields.len() < 4 {
            continue;
        }

        let kind = fields[0].to_ascii_lowercase();
        let dev_state = fields[1].to_ascii_lowercase();
        if !dev_state.starts_with("connected") || kind == "loopback" {
            continue;
        }

        let connection_name = fields[2].clone();
        match kind.as_str() {
            "ethernet" => {
                return NetworkState::Connected {
                    kind: ConnectionKind::Ethernet,
                    connection_name,
                };
            }
            "wifi" | "wireless" => {
                if wifi_connection.is_none() {
                    wifi_connection = Some(connection_name);
                }
            }
            "vpn" => {
                if vpn_connection.is_none() {
                    vpn_connection = Some(connection_name);
                }
            }
            _ => {
                if other_connection.is_none() {
                    other_connection = Some(connection_name);
                }
            }
        }
    }

    if let Some(connection_name) = wifi_connection {
        return NetworkState::Connected {
            kind: ConnectionKind::Wifi { signal: None },
            connection_name,
        };
    }
    if let Some(connection_name) = vpn_connection {
        return NetworkState::Connected {
            kind: ConnectionKind::Vpn,
            connection_name,
        };
    }
    if let Some(connection_name) = other_connection {
        return NetworkState::Connected {
            kind: ConnectionKind::Other,
            connection_name,
        };
    }

    NetworkState::Disconnected
}

/// Parse `nmcli -t -f NAME,TYPE,DEVICE connection show`. A profile counts as
/// active when its DEVICE field is non-empty (nmcli leaves it blank for
/// inactive profiles). Loopback is filtered out.
pub(crate) fn parse_saved_connections(output: &str) -> Vec<ConnectionProfile> {
    let mut profiles = Vec::new();
    for raw_line in output.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let fields = parse_terse_fields(line);
        if fields.len() < 3 {
            continue;
        }
        let name = fields[0].clone();
        let kind = fields[1].to_ascii_lowercase();
        let device = fields[2].trim();
        if kind == "loopback" || name.is_empty() {
            continue;
        }
        let type_label = match kind.as_str() {
            k if k.contains("ethernet") => "Ethernet",
            k if k.contains("wireless") || k == "wifi" => "WLAN",
            k if k.contains("vpn") || k.contains("wireguard") => "VPN",
            k if k.contains("bridge") => "Bridge",
            k if k.contains("tun") => t!("Tunnel"),
            _ => t!("Other"),
        };
        profiles.push(ConnectionProfile {
            name,
            type_label: type_label.to_string(),
            active: !device.is_empty(),
        });
    }
    profiles
}

/// Build the argv to activate a saved profile by name:
/// `nmcli connection up id <name>`. Pure so it can be unit-tested without
/// spawning; `id` disambiguates a name from a UUID/path.
pub(crate) fn activate_connection_args(name: &str) -> Vec<String> {
    vec![
        "connection".to_string(),
        "up".to_string(),
        "id".to_string(),
        name.to_string(),
    ]
}

/// Activate a saved profile by name. Runs nmcli on a background thread because
/// bringing a link up can block for seconds (DHCP, auth) and must never stall
/// the single-threaded shell event loop. Best-effort: logs on failure.
pub fn activate_connection(name: &str) {
    run_nmcli_background(NmcliInvocation::args(activate_connection_args(name)));
}

/// Parse `nmcli -t -f IN-USE,SIGNAL,SECURITY,BSSID,SSID dev wifi list`. Skips rows
/// with an empty SSID (hidden networks). De-duplicates by SSID keeping the
/// strongest signal, and sorts strongest-first.
const WIFI_LIST_FIELDS: usize = 5;

pub(crate) fn parse_wifi_networks(output: &str) -> Vec<WifiNetwork> {
    let mut best: std::collections::BTreeMap<String, WifiNetwork> =
        std::collections::BTreeMap::new();
    for line in output.lines() {
        // The SSID is the last field and may carry significant spaces: the
        // line is not trimmed.
        if line.trim().is_empty() {
            continue;
        }
        let fields = parse_terse_fields(line);
        // IN-USE,SIGNAL,SECURITY,BSSID,SSID. nmcli escapes the colons inside
        // BSSID and SSID, so anything but exactly five fields is malformed.
        if fields.len() != WIFI_LIST_FIELDS {
            continue;
        }
        let in_use = fields[0].trim() == "*";
        let signal = fields[1].trim().parse::<u8>().unwrap_or(0).min(100);
        // SECURITY is blank for open networks; "--" can also appear.
        let sec = fields[2].trim();
        let secured = !sec.is_empty() && sec != "--";
        let bssid = fields[3].clone();
        let ssid = fields[4].clone();
        if ssid.is_empty() {
            continue;
        }
        let candidate = WifiNetwork {
            ssid: ssid.clone(),
            signal,
            secured,
            in_use,
            bssid,
        };
        // Prefer the in-use BSS for an SSID, then the strongest signal, so a
        // connected network keeps its in_use flag even if another BSS of the
        // same name is stronger.
        best.entry(ssid)
            .and_modify(|existing| {
                let better =
                    (candidate.in_use, candidate.signal) > (existing.in_use, existing.signal);
                if better {
                    *existing = candidate.clone();
                }
            })
            .or_insert(candidate);
    }
    let mut networks: Vec<WifiNetwork> = best.into_values().collect();
    networks.sort_by(|a, b| b.signal.cmp(&a.signal).then(a.ssid.cmp(&b.ssid)));
    networks
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NmcliInvocation {
    args: Vec<String>,
    stdin: Option<String>,
}

impl NmcliInvocation {
    fn args(args: Vec<String>) -> Self {
        Self { args, stdin: None }
    }
}

/// Build the nmcli invocation to connect to a Wi-Fi network. Passwords are
/// supplied through stdin to nmcli --ask, never through argv. The network is
/// named by its SSID, or by its BSSID when nmcli would misread the SSID
/// (see [`ssid_is_safe_argument`]); `None` when neither can be passed.
/// Pure for unit testing.
pub(crate) fn connect_wifi_invocation(
    network: &WifiNetwork,
    password: Option<&str>,
) -> Option<NmcliInvocation> {
    let target = if ssid_is_safe_argument(&network.ssid) {
        &network.ssid
    } else if is_bssid(&network.bssid) {
        &network.bssid
    } else {
        return None;
    };
    let mut args = Vec::new();
    let stdin = password.map(|pw| format!("{pw}\n"));
    if stdin.is_some() {
        args.push("--ask".to_string());
    }
    args.extend([
        "device".to_string(),
        "wifi".to_string(),
        "connect".to_string(),
        target.clone(),
    ]);
    Some(NmcliInvocation { args, stdin })
}

/// Whether nmcli takes `ssid` as the network to connect to. nmcli has no `--`
/// escape: in any position it reads a word starting with `-` whose rest
/// begins `ask` or `show-secrets` (`-a`, `--as`, `-s`) as an option, and a
/// last word that begins `help` (`h`, `-he`) as a request for help. Every
/// SSID starting with `-` and every prefix of `help` is refused here, which
/// is more than needed but leaves no doubt.
pub(crate) fn ssid_is_safe_argument(ssid: &str) -> bool {
    !ssid.is_empty() && !ssid.starts_with('-') && !"help".starts_with(ssid) && !ssid.contains('\0')
}

/// Six hex pairs separated by colons, which nmcli can never read as an
/// option.
fn is_bssid(text: &str) -> bool {
    let parts: Vec<&str> = text.split(':').collect();
    parts.len() == 6
        && parts
            .iter()
            .all(|part| part.len() == 2 && part.bytes().all(|byte| byte.is_ascii_hexdigit()))
}

/// Connect to a Wi-Fi network on a background thread. Passwords are piped to
/// nmcli stdin so they do not appear in the process table or warning logs.
pub fn connect_wifi(network: &WifiNetwork, password: Option<&str>) {
    let Some(invocation) = connect_wifi_invocation(network, password) else {
        tracing::warn!("nmcli: no safe way to name this network; not connecting");
        return;
    };
    run_nmcli_background(invocation);
}

/// Run nmcli with owned args on a detached thread, logging non-zero/spawn
/// failures. Shared by the activate/connect actions.
fn run_nmcli_background(invocation: NmcliInvocation) {
    std::thread::spawn(move || {
        let mut command = Command::new("nmcli");
        command.env("LC_ALL", "C").args(&invocation.args);
        if invocation.stdin.is_some() {
            command.stdin(Stdio::piped());
        }

        let status = if let Some(stdin_body) = invocation.stdin {
            match command.spawn() {
                Ok(mut child) => {
                    if let Some(mut stdin) = child.stdin.take() {
                        if let Err(err) = stdin.write_all(stdin_body.as_bytes()) {
                            tracing::warn!(
                                "failed to write nmcli stdin for {:?}: {}",
                                redact_nmcli_args(&invocation.args),
                                err
                            );
                        }
                    }
                    child.wait()
                }
                Err(err) => Err(err),
            }
        } else {
            command.status()
        };

        match status {
            Ok(status) if status.success() => {}
            Ok(status) => tracing::warn!(
                "nmcli {:?} exited with {}",
                redact_nmcli_args(&invocation.args),
                status
            ),
            Err(err) => tracing::warn!(
                "failed to run nmcli {:?}: {}",
                redact_nmcli_args(&invocation.args),
                err
            ),
        }
        // Success or not, the page should show the real state now.
        ACTION_DONE.store(true, std::sync::atomic::Ordering::Release);
        crate::wake::wake();
    });
}

/// Set when a background nmcli action finished.
static ACTION_DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether an action finished since the last call.
pub(crate) fn take_action_done() -> bool {
    ACTION_DONE.swap(false, std::sync::atomic::Ordering::AcqRel)
}

fn redact_nmcli_args(args: &[String]) -> Vec<String> {
    let mut out = Vec::with_capacity(args.len());
    let mut redact_next = false;
    for arg in args {
        if redact_next {
            out.push("<redacted>".to_string());
            redact_next = false;
            continue;
        }
        out.push(arg.clone());
        if arg == "password" || arg == "passwd-file" {
            redact_next = true;
        }
    }
    out
}

/// Hard deadline for read-only nmcli queries on the event loop. Healthy nmcli
/// answers in well under 100 ms; a wedged NetworkManager/D-Bus must not be
/// able to stall the whole shell (P2-1, AUDIT_2026-08-19).
const NMCLI_READ_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(2);

pub(super) fn run_nmcli(args: &[&str]) -> Option<String> {
    let mut command = Command::new("nmcli");
    command.env("LC_ALL", "C").args(args);
    let output = crate::process::output_with_timeout(&mut command, NMCLI_READ_TIMEOUT)?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8(output.stdout).ok()
}

pub(super) fn parse_terse_fields(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut escaped = false;

    for ch in line.chars() {
        if escaped {
            current.push(ch);
            escaped = false;
            continue;
        }
        match ch {
            '\\' => escaped = true,
            ':' => {
                fields.push(current);
                current = String::new();
            }
            _ => current.push(ch),
        }
    }
    fields.push(current);
    fields
}

fn parse_wifi_signal_from_scan(output: &str) -> Option<u8> {
    for raw_line in output.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let fields = parse_terse_fields(line);
        if fields.len() < 3 {
            continue;
        }
        if fields[0].trim() != "*" {
            continue;
        }
        let parsed = fields[1].trim().parse::<u8>().ok()?;
        return Some(parsed.min(100));
    }
    None
}

#[cfg(test)]
#[path = "nmcli_tests.rs"]
mod tests;
