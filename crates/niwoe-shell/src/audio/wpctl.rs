//! Linux audio backend: PipeWire via the `wpctl` CLI.

use std::process::Command;

use super::{AudioDevice, AudioServiceState, AudioSnapshot, Flow};

/// Hard deadline for wpctl calls on the event loop. Healthy wpctl answers in
/// well under 100 ms; a wedged PipeWire/WirePlumber must not be able to stall
/// the whole shell (P2-1, AUDIT_2026-08-19).
const WPCTL_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(2);

pub(super) fn snapshot() -> AudioSnapshot {
    let Some(output) = run_wpctl_status() else {
        return AudioSnapshot::unavailable();
    };
    parse_wpctl_status(&output, describe)
}

pub(super) fn set_volume(flow: Flow, percent: u8) {
    run_wpctl(&set_volume_args(flow, percent));
}

pub(super) fn toggle_mute(flow: Flow) {
    run_wpctl(&set_mute_args(flow));
}

pub(super) fn set_default(id: u32) {
    run_wpctl(&set_default_args(id));
}

/// `describe` reads the devices `wpctl status` only names among its filters.
fn parse_wpctl_status(
    output: &str,
    describe: impl Fn(AudioDevice) -> Option<AudioDevice>,
) -> AudioSnapshot {
    // A successful process exit alone does not make its output a device list.
    // Empty but structurally valid sections remain a genuine empty snapshot.
    if !["Sinks:", "Sources:"]
        .iter()
        .all(|section| output.lines().any(|line| line.trim().ends_with(section)))
    {
        return AudioSnapshot::unavailable();
    }
    let mut outputs = parse_section_devices(output, "Sinks:", "");
    let mut inputs = parse_section_devices(output, "Sources:", "");
    // The microphone of Bluetooth headphones is one: WirePlumber keeps a
    // stand-in for it and switches to the headset mode once it is used.
    for (class, devices) in [
        ("[Audio/Sink]", &mut outputs),
        ("[Audio/Source]", &mut inputs),
    ] {
        let filters = parse_section_devices(output, "Filters:", class);
        devices.extend(filters.into_iter().filter_map(&describe));
    }
    let default_output = outputs.iter().find(|device| device.is_default).cloned();
    let default_input = inputs.iter().find(|device| device.is_default).cloned();

    AudioSnapshot {
        mic_test: Default::default(),
        service: AudioServiceState::Running,
        default_output,
        default_input,
        outputs,
        inputs,
        listening: parse_listening(output),
    }
}

/// The programs with a running link from a microphone. One that records
/// what the computer plays is linked to the monitor of an output.
fn parse_listening(output: &str) -> Vec<String> {
    let sound = output.split("\nVideo").next().unwrap_or_default();
    let streams = sound.split_once("Streams:").map_or("", |(_, rest)| rest);
    let mut program = None;
    let mut found: Vec<String> = Vec::new();
    for line in streams.lines() {
        let Some((_, port)) = line.split_once(" < ") else {
            if !line.contains(" > ") {
                program = parse_device_line(line).map(|device| device.name);
            }
            continue;
        };
        let own = port.rsplit_once(':').map_or(port, |(_, name)| name);
        if own.starts_with("monitor_") || !port.contains("[active]") {
            continue;
        }
        if let Some(name) = program.take() {
            if !found.contains(&name) {
                found.push(name);
            }
        }
    }
    found
}

/// The devices of a section whose lines end with `end`.
fn parse_section_devices(output: &str, section: &str, end: &str) -> Vec<AudioDevice> {
    let mut in_section = false;
    let mut devices = Vec::new();
    for raw_line in output.lines() {
        let line = raw_line.trim();
        if line.ends_with(section) {
            in_section = true;
            continue;
        }
        if !in_section {
            continue;
        }
        if line.ends_with(':') {
            break;
        }
        if !line.ends_with(end) {
            continue;
        }
        if let Some(device) = parse_device_line(line) {
            devices.push(device);
        }
    }
    devices
}

fn parse_device_line(line: &str) -> Option<AudioDevice> {
    // `wpctl status` draws its tree with Unicode box characters (│ ├ └ ─,
    // U+2500..U+2502) as well as the ASCII variants older builds used. Strip
    // both so the leading marker collapses to the `*` default flag / numeric id.
    let trimmed = line
        .trim_start_matches(['|', '`', '-', ' ', '\t', '│', '├', '└', '─'])
        .trim();
    let is_default = trimmed.starts_with('*');
    let trimmed = trimmed.trim_start_matches('*').trim();
    let (id_text, rest) = trimmed.split_once('.')?;
    let id = id_text.trim().parse::<u32>().ok()?;
    let rest = rest.trim();
    let (name, meta) = if let Some((name, meta)) = rest.rsplit_once('[') {
        (name.trim(), Some(meta.trim_end_matches(']').trim()))
    } else {
        (rest, None)
    };
    if name.is_empty() {
        return None;
    }
    let volume_percent = meta.and_then(parse_volume_percent);
    let muted = meta
        .map(|meta| meta.to_ascii_lowercase().contains("muted"))
        .unwrap_or(false);
    Some(AudioDevice {
        id,
        name: name.to_string(),
        volume_percent,
        muted,
        is_default,
    })
}

fn parse_volume_percent(meta: &str) -> Option<u8> {
    let (_, tail) = meta.split_once("vol:")?;
    let number = tail.split_whitespace().next()?;
    let value = number.trim().parse::<f32>().ok()?;
    Some((value * 100.0).round().clamp(0.0, 150.0) as u8)
}

/// Name, volume and mute of a device known only by its node.
fn describe(device: AudioDevice) -> Option<AudioDevice> {
    let id = device.id.to_string();
    let name = parse_description(&read_wpctl(&["inspect", &id])?)?;
    let volume = read_wpctl(&["get-volume", &id])?;
    Some(AudioDevice {
        name,
        volume_percent: parse_volume_percent(
            &volume.to_ascii_lowercase().replace("volume:", "vol:"),
        ),
        muted: volume.contains("MUTED"),
        ..device
    })
}

fn parse_description(inspected: &str) -> Option<String> {
    let line = inspected.lines().find_map(|line| {
        let line = line.trim_start_matches(['*', ' ']);
        line.strip_prefix("node.description = ")
    })?;
    let name = line.trim().trim_matches('"');
    (!name.is_empty()).then(|| name.to_string())
}

/// `wpctl status` with the nodes' own names instead of their titles.
pub(super) fn status_by_node() -> Option<String> {
    read_wpctl(&["status", "--name"])
}

/// The outputs over Bluetooth in [`status_by_node`].
pub(super) fn bluetooth_outputs(status: &str) -> Vec<(u32, String)> {
    let sound = status.split("\nVideo").next().unwrap_or_default();
    let mut outputs = parse_section_devices(sound, "Sinks:", "");
    outputs.extend(parse_section_devices(sound, "Filters:", "[Audio/Sink]"));
    outputs.retain(|output| output.name.starts_with("bluez_output"));
    outputs.into_iter().map(|o| (o.id, o.name)).collect()
}

fn run_wpctl_status() -> Option<String> {
    read_wpctl(&["status"])
}

fn read_wpctl(args: &[&str]) -> Option<String> {
    let mut command = Command::new("wpctl");
    command.env("LC_ALL", "C").args(args);
    let output = crate::process::output_with_timeout(&mut command, WPCTL_TIMEOUT)?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8(output.stdout).ok()
}

/// The default target understood by wpctl. Targeting the symbolic default
/// (rather than a numeric id baked into a widget id) keeps the write robust
/// across device hotplug and re-poll.
fn default_target(flow: Flow) -> String {
    match flow {
        Flow::Out => "@DEFAULT_AUDIO_SINK@",
        Flow::In => "@DEFAULT_AUDIO_SOURCE@",
    }
    .to_string()
}

fn set_volume_args(flow: Flow, percent: u8) -> Vec<String> {
    let level = (percent.min(100) as f32) / 100.0;
    vec![
        "set-volume".to_string(),
        default_target(flow),
        format!("{:.2}", level),
    ]
}

fn set_mute_args(flow: Flow) -> Vec<String> {
    vec![
        "set-mute".to_string(),
        default_target(flow),
        "toggle".to_string(),
    ]
}

fn set_default_args(id: u32) -> Vec<String> {
    vec!["set-default".to_string(), id.to_string()]
}

fn run_wpctl(args: &[String]) {
    let mut command = Command::new("wpctl");
    command.env("LC_ALL", "C").args(args);
    match crate::process::output_with_timeout(&mut command, WPCTL_TIMEOUT) {
        Some(output) if output.status.success() => {}
        Some(output) => tracing::warn!("wpctl {:?} exited with {}", args, output.status),
        None => tracing::warn!("wpctl {:?} failed or timed out", args),
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_description, set_default_args, set_mute_args, set_volume_args, Flow};

    fn parse_wpctl_status(output: &str) -> super::AudioSnapshot {
        super::parse_wpctl_status(output, |device| {
            assert_eq!(device.name, "bluez_input.AA:BB:CC:DD:EE:01");
            Some(super::AudioDevice {
                name: "Headphones".into(),
                ..device
            })
        })
    }

    #[test]
    fn the_microphone_of_headphones_stands_among_the_filters() {
        let snapshot = parse_wpctl_status(
            "Audio\n ├─ Sinks:\n │  *   84. Headphones   [vol: 0.31]\n │  \n ├─ Sources:\n │      48. Internes Audio  [vol: 1.00]\n │  \n ├─ Filters:\n │    - loopback-1876-18    \n │  *   69. bluez_input.AA:BB:CC:DD:EE:01      [Audio/Source]\n │      70. bluez_capture_internal.AA:BB:CC:DD:EE:01     [Stream/Input/Audio/Internal]\n │  \n └─ Streams:\n\nVideo\n └─ Filters:\n",
        );
        assert_eq!((snapshot.outputs.len(), snapshot.inputs.len()), (1, 2));
        let input = snapshot.default_input.unwrap();
        assert_eq!((input.id, input.name.as_str()), (69, "Headphones"));
    }

    #[test]
    fn a_program_listens_only_with_a_running_link_from_a_microphone() {
        let head = "Audio\n ├─ Sinks:\n ├─ Sources:\n └─ Streams:\n";
        let streams = "        81. Firefox                                                     \n             82. output_FL       > Speaker:playback_FL\t[active]\n        90. Signal\n             91. input_FL        < Mic (USB: 2):capture_FL\t[active]\n             92. input_FR        < Mic (USB: 2):capture_FR\t[active]\n        95. OBS\n             96. input_FL        < Speaker:monitor_FL\t[active]\n        97. Zoom\n             98. input_MONO      < Mic (USB: 2):capture_MONO\t[paused]\n";
        let video = "\nVideo\n └─ Streams:\n        70. Kamera\n             71. input_0 < Cam:out_0\t[active]\n";
        let snapshot = parse_wpctl_status(&format!("{head}{streams}{video}"));
        assert_eq!(snapshot.listening, ["Signal"]);
        assert!(parse_wpctl_status(head).listening.is_empty());
    }

    #[test]
    fn a_node_tells_its_name() {
        let node = "id 69, type PipeWire:Interface:Node\n  * media.class = \"Audio/Source\"\n  * node.description = \"Nothing Headphone (1)\"\n";
        assert_eq!(
            parse_description(node).as_deref(),
            Some("Nothing Headphone (1)")
        );
        assert_eq!(parse_description("id 69"), None);
    }

    #[test]
    fn malformed_success_is_unavailable_but_valid_empty_sections_are_running() {
        for output in ["", "unexpected provider response", "Audio\nSinks:\n"] {
            assert_eq!(
                parse_wpctl_status(output),
                super::AudioSnapshot::unavailable()
            );
        }
        let empty = parse_wpctl_status("Audio\nSinks:\nSources:\nFilters:\n");
        assert_eq!(empty.service, super::AudioServiceState::Running);
        assert!(empty.outputs.is_empty() && empty.inputs.is_empty());
    }

    #[test]
    fn parse_wpctl_status_extracts_default_sink_and_source() {
        let snapshot = parse_wpctl_status(
            "Audio\n  Sinks:\n  *   43. Built-in Audio Analog Stereo [vol: 0.58]\n      44. HDMI Audio [vol: 0.18 MUTED]\n  Sources:\n  *   55. Built-in Microphone [vol: 1.00]\n  Filters:\n",
        );

        let output = snapshot.default_output.as_ref().unwrap();
        assert_eq!(output.id, 43);
        assert_eq!(output.name, "Built-in Audio Analog Stereo");
        assert_eq!(output.volume_percent, Some(58));
        assert!(!output.muted);
        assert_eq!(snapshot.outputs.len(), 2);
        assert_eq!(snapshot.outputs[1].volume_percent, Some(18));
        assert!(snapshot.outputs[1].muted);

        let input = snapshot.default_input.as_ref().unwrap();
        assert_eq!(input.name, "Built-in Microphone");
        assert_eq!(input.volume_percent, Some(100));
    }

    #[test]
    fn parse_wpctl_status_handles_real_unicode_tree_output() {
        // Verbatim shape of `wpctl status` (WirePlumber 1.x): the device tree is
        // drawn with Unicode box characters (│ ├ └ ─) and a blank `│` separator
        // line between each section. Earlier the leading `│` defeated id parsing,
        // so every device dropped and the panel reported no audio.
        let snapshot = parse_wpctl_status(
            "Audio\n \u{251c}\u{2500} Devices:\n \u{2502}      42. Internes Audio  [alsa]\n \u{2502}  \n \u{251c}\u{2500} Sinks:\n \u{2502}  *   49. Internes Audio Analoges Stereo      [vol: 0.55]\n \u{2502}  \n \u{251c}\u{2500} Sources:\n \u{2502}  *   50. Internes Audio Analoges Stereo      [vol: 1.00]\n \u{2502}  \n \u{2514}\u{2500} Streams:\n",
        );

        let output = snapshot.default_output.as_ref().unwrap();
        assert_eq!(output.id, 49);
        assert_eq!(output.name, "Internes Audio Analoges Stereo");
        assert_eq!(output.volume_percent, Some(55));
        assert!(output.is_default);
        assert!(!output.muted);
        assert_eq!(snapshot.outputs.len(), 1);

        let input = snapshot.default_input.as_ref().unwrap();
        assert_eq!(input.id, 50);
        assert_eq!(input.volume_percent, Some(100));
    }

    #[test]
    fn set_volume_args_targets_default_sink_with_fractional_level() {
        assert_eq!(
            set_volume_args(Flow::Out, 75),
            vec!["set-volume", "@DEFAULT_AUDIO_SINK@", "0.75"]
        );
        assert_eq!(set_volume_args(Flow::Out, 0)[2], "0.00");
        assert_eq!(set_volume_args(Flow::Out, 100)[2], "1.00");
        assert_eq!(set_volume_args(Flow::Out, 250)[2], "1.00");
    }

    #[test]
    fn set_mute_args_toggles_default_sink() {
        assert_eq!(
            set_mute_args(Flow::Out),
            vec!["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"]
        );
        assert_eq!(set_mute_args(Flow::In)[1], "@DEFAULT_AUDIO_SOURCE@");
    }

    #[test]
    fn set_default_args_passes_numeric_id() {
        assert_eq!(set_default_args(55), vec!["set-default", "55"]);
    }
}
