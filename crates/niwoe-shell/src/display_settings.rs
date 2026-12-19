//! Monitors on the "Anzeige" page: read from niri, previewed through niri's
//! IPC, kept only when the user confirms.
//!
//! A change (mode, scale, rotation) is applied at once as a preview. If the
//! user does not press "Behalten" within [`CONFIRM_TIMEOUT`], the previous
//! setup comes back, so a mode the monitor cannot show fixes itself. Only a
//! confirmed setup is saved to config.toml and written to niri's
//! `generated/outputs.kdl`.

use std::fmt::Write as _;
use std::io;
use std::time::{Duration, Instant};

use niwoe_niri::{ConfiguredMode, ModeToSet, Output, OutputAction, ScaleToSet, Transform};

use crate::wayland::{OutputModeState, OutputWorkspaceState};

/// How long a preview lasts without confirmation (UEBERGABE, Phase 3).
pub(crate) const CONFIRM_TIMEOUT: Duration = Duration::from_secs(15);

/// What a change touches and what undoes it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct OutputSetup {
    /// Width, height and refresh in millihertz; `None` if the output is off.
    pub(crate) mode: Option<(u16, u16, u32)>,
    pub(crate) scale: f64,
    pub(crate) transform: Transform,
}

/// A previewed change waiting for "Behalten".
#[derive(Debug, Clone)]
pub(crate) struct Trial {
    pub(crate) output: String,
    pub(crate) previous: OutputSetup,
    pub(crate) wanted: OutputSetup,
    pub(crate) deadline: Instant,
}

impl Trial {
    /// Whole seconds left, for the countdown.
    pub(crate) fn seconds_left(&self, now: Instant) -> u64 {
        self.deadline
            .saturating_duration_since(now)
            .as_secs_f64()
            .ceil() as u64
    }
}

fn socket() -> io::Result<std::path::PathBuf> {
    niwoe_niri::socket_path()
}

/// niri's outputs, with names.
pub(crate) fn outputs() -> io::Result<Vec<Output>> {
    niwoe_niri::outputs(&socket()?)
}

/// The page's view of every output. `primary` is the output the user
/// marked; niri calls it `focus-at-startup`.
pub(crate) fn states(outputs: &[Output], primary: Option<&str>) -> Vec<OutputWorkspaceState> {
    outputs
        .iter()
        .enumerate()
        .map(|(index, output)| {
            let current = output.current_mode.and_then(|i| output.modes.get(i));
            let logical = output.logical.as_ref();
            OutputWorkspaceState {
                output_id: index as u32,
                output_name: Some(output.name.clone()),
                primary: primary == Some(output.name.as_str()),
                x: logical.map_or(0, |l| l.x),
                y: logical.map_or(0, |l| l.y),
                width: current.map_or(0, |m| m.width as i32),
                height: current.map_or(0, |m| m.height as i32),
                scale_millis: logical.map_or(1000, |l| (l.scale * 1000.0).round() as u32),
                transform: Some(
                    transform_label(logical.map_or(Transform::Normal, |l| l.transform)).into(),
                ),
                refresh_millihz: current.map(|m| m.refresh_rate as i32),
                modes: output
                    .modes
                    .iter()
                    .enumerate()
                    .map(|(i, mode)| OutputModeState {
                        width: mode.width as i32,
                        height: mode.height as i32,
                        refresh_millihz: Some(mode.refresh_rate as i32),
                        current: output.current_mode == Some(i),
                        preferred: mode.is_preferred,
                    })
                    .collect(),
                ..Default::default()
            }
        })
        .collect()
}

/// How the page names a rotation (see `next_output_transform`).
fn transform_label(transform: Transform) -> &'static str {
    match transform {
        Transform::Normal => "Normal",
        Transform::_90 => "90",
        Transform::_180 => "180",
        Transform::_270 => "270",
        Transform::Flipped => "Flipped",
        Transform::Flipped90 => "Flipped90",
        Transform::Flipped180 => "Flipped180",
        Transform::Flipped270 => "Flipped270",
    }
}

/// The rotation for a label from `next_output_transform`.
pub(crate) fn transform_from(label: Option<&str>) -> Transform {
    match label {
        Some("90") => Transform::_90,
        Some("180") => Transform::_180,
        Some("270") => Transform::_270,
        _ => Transform::Normal,
    }
}

pub(crate) fn setup_of(output: &Output) -> OutputSetup {
    let logical = output.logical.as_ref();
    OutputSetup {
        mode: output
            .current_mode
            .and_then(|i| output.modes.get(i))
            .map(|m| (m.width, m.height, m.refresh_rate)),
        scale: logical.map_or(1.0, |l| l.scale),
        transform: logical.map_or(Transform::Normal, |l| l.transform),
    }
}

/// Put `setup` on the output through niri's IPC (a preview until saved).
pub(crate) fn apply(output: &str, setup: &OutputSetup) -> io::Result<()> {
    let path = socket()?;
    if let Some((width, height, millihz)) = setup.mode {
        let mode = ConfiguredMode {
            width,
            height,
            refresh: Some(millihz as f64 / 1000.0),
        };
        niwoe_niri::configure_output(
            &path,
            output,
            OutputAction::Mode {
                mode: ModeToSet::Specific(mode),
            },
        )?;
    }
    niwoe_niri::configure_output(
        &path,
        output,
        OutputAction::Scale {
            scale: ScaleToSet::Specific(setup.scale),
        },
    )?;
    niwoe_niri::configure_output(
        &path,
        output,
        OutputAction::Transform {
            transform: setup.transform,
        },
    )?;
    Ok(())
}

/// niri's `output` sections for what the user confirmed.
pub(crate) fn outputs_kdl(entries: &[niwoe_config::OutputEntry]) -> String {
    let mut out = String::from("// Written by NIWOE settings. Changes here are overwritten.\n");
    for entry in entries {
        let _ = writeln!(
            out,
            "output {} {{",
            niwoe_niri::config::kdl_string(&entry.name)
        );
        if let Some(mode) = &entry.mode {
            let _ = write!(out, "    mode \"{}x{}", mode.width, mode.height);
            if let Some(millihz) = mode.refresh_millihz {
                let _ = write!(out, "@{}.{:03}", millihz / 1000, millihz % 1000);
            }
            out.push_str("\"\n");
        }
        let _ = writeln!(out, "    scale {}", kdl_number(entry.scale));
        let transform = match entry.transform.as_deref() {
            Some("90") => "90",
            Some("180") => "180",
            Some("270") => "270",
            _ => "normal",
        };
        let _ = writeln!(out, "    transform \"{transform}\"");
        if entry.primary {
            out.push_str("    focus-at-startup\n");
        }
        out.push_str("}\n");
    }
    out
}

fn kdl_number(value: f64) -> String {
    let text = format!("{value}");
    if text.contains('.') {
        text
    } else {
        format!("{text}.0")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use niwoe_config::{OutputEntry, OutputModeConfig};

    #[test]
    fn confirmed_outputs_become_kdl() {
        let mut entry = OutputEntry::defaults_for("DP-1");
        entry.mode = Some(OutputModeConfig {
            width: 2560,
            height: 1440,
            refresh_millihz: Some(143_912),
        });
        entry.scale = 1.25;
        entry.transform = Some("90".into());
        entry.primary = true;
        let kdl = outputs_kdl(&[entry]);
        assert!(kdl.contains("output \"DP-1\" {"));
        assert!(kdl.contains("mode \"2560x1440@143.912\""));
        assert!(kdl.contains("scale 1.25"));
        assert!(kdl.contains("transform \"90\""));
        assert!(kdl.contains("focus-at-startup"));
        let plain = outputs_kdl(&[OutputEntry::defaults_for("HDMI-A-1")]);
        assert!(plain.contains("scale 1.0") && plain.contains("transform \"normal\""));
        assert!(!plain.contains("mode") && !plain.contains("focus-at-startup"));
    }

    #[test]
    fn the_countdown_rounds_up() {
        let now = Instant::now();
        let trial = Trial {
            output: "DP-1".into(),
            previous: OutputSetup {
                mode: None,
                scale: 1.0,
                transform: Transform::Normal,
            },
            wanted: OutputSetup {
                mode: None,
                scale: 2.0,
                transform: Transform::Normal,
            },
            deadline: now + Duration::from_millis(14_200),
        };
        assert_eq!(trial.seconds_left(now), 15);
        assert_eq!(trial.seconds_left(now + Duration::from_secs(20)), 0);
    }

    #[test]
    fn rotations_round_trip_through_their_labels() {
        for label in ["90", "180", "270"] {
            assert_eq!(transform_label(transform_from(Some(label))), label);
        }
        assert_eq!(transform_from(None), Transform::Normal);
    }
}
