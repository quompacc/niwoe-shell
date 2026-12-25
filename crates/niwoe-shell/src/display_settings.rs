//! Monitors on the "Anzeige" page: read from niri, previewed through niri's
//! IPC, kept only when the user confirms.
//!
//! A change (mode, scale, rotation, place) is applied at once as a preview. If the
//! user does not press "Behalten" within [`CONFIRM_TIMEOUT`], the previous
//! setup comes back, so a mode the monitor cannot show fixes itself. Only a
//! confirmed setup is saved to config.toml and written to niri's
//! `generated/outputs.kdl`.

use std::fmt::Write as _;
use std::io;
use std::time::{Duration, Instant};

use niwoe_niri::{
    ConfiguredMode, ConfiguredPosition, ModeToSet, Output, OutputAction, PositionToSet, ScaleToSet,
    Transform,
};

use crate::output_layout::{self, Place};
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
    /// `None` with a single output: niri places it.
    pub(crate) position: Option<(i32, i32)>,
}

impl OutputSetup {
    fn place(&self) -> Place {
        let (width, height, _) = self.mode.unwrap_or_default();
        let (width, height) = logical_size(width.into(), height.into(), self.scale, self.transform);
        let (x, y) = self.position.unwrap_or_default();
        Place {
            x,
            y,
            width,
            height,
        }
    }
}

/// Size on the desktop. Rounded up like niri does for what it shows, so
/// a neighbour placed at the edge never overlaps.
fn logical_size(width: i32, height: i32, scale: f64, transform: Transform) -> (i32, i32) {
    let length = |pixels: i32| (f64::from(pixels) / scale.max(0.1) - 1e-6).ceil() as i32;
    match transform {
        Transform::_90 | Transform::_270 | Transform::Flipped90 | Transform::Flipped270 => {
            (length(height), length(width))
        }
        _ => (length(width), length(height)),
    }
}

/// Every output that is on, by name.
pub(crate) type Setups = Vec<(String, OutputSetup)>;

pub(crate) fn setups_of(outputs: &[Output]) -> Setups {
    let on: Vec<&Output> = outputs.iter().filter(|o| o.logical.is_some()).collect();
    on.iter()
        .map(|output| {
            let mut setup = setup_of(output);
            // A mirrored one stands out of the way, not where the user put it.
            let away = |(x, _)| crate::wayland::displays::is_away(x);
            if on.len() < 2 || setup.position.is_some_and(away) {
                setup.position = None;
            }
            (output.name.clone(), setup)
        })
        .collect()
}

fn places(setups: &Setups) -> Vec<Place> {
    setups.iter().map(|(_, setup)| setup.place()).collect()
}

fn put(setups: &mut Setups, places: &[Place]) {
    if setups.len() < 2 || setups.iter().any(|(_, s)| s.position.is_none()) {
        return;
    }
    for ((_, setup), place) in setups.iter_mut().zip(places) {
        setup.position = Some((place.x, place.y));
    }
}

/// Change output `index`; the others move along with its size.
pub(crate) fn change(setups: &mut Setups, index: usize, change: impl FnOnce(&mut OutputSetup)) {
    let before = places(setups);
    let Some((_, setup)) = setups.get_mut(index) else {
        return;
    };
    change(setup);
    let new = setup.place();
    if (new.width, new.height) != (before[index].width, before[index].height) {
        let after = output_layout::resized(&before, index, new.width, new.height);
        put(setups, &after);
    }
}

/// Rearrange the outputs.
pub(crate) fn arrange(setups: &mut Setups, arrange: impl FnOnce(&[Place]) -> Vec<Place>) {
    let after = arrange(&places(setups));
    put(setups, &after);
}

/// Where the page's outputs stand.
pub(crate) fn places_of(outputs: &[OutputWorkspaceState]) -> Vec<Place> {
    outputs
        .iter()
        .map(|output| {
            let (width, height) = logical_size(
                output.width,
                output.height,
                f64::from(output.scale_millis) / 1000.0,
                transform_from(output.transform.as_deref()),
            );
            Place {
                x: output.x,
                y: output.y,
                width,
                height,
            }
        })
        .collect()
}

/// A previewed change waiting for "Behalten".
#[derive(Debug, Clone)]
pub(crate) struct Trial {
    pub(crate) previous: Setups,
    pub(crate) wanted: Setups,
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
/// marked; niri calls it `focus-at-startup`. `here` shows the page.
pub(crate) fn states(
    outputs: &[Output],
    primary: Option<&str>,
    here: Option<&str>,
) -> Vec<OutputWorkspaceState> {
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
                focused: here == Some(output.name.as_str()),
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

/// How the page names a rotation.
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

/// The rotation for the page's label.
pub(crate) fn transform_from(label: Option<&str>) -> Transform {
    match label {
        Some("90") => Transform::_90,
        Some("180") => Transform::_180,
        Some("270") => Transform::_270,
        _ => Transform::Normal,
    }
}

fn setup_of(output: &Output) -> OutputSetup {
    let logical = output.logical.as_ref();
    OutputSetup {
        mode: output
            .current_mode
            .and_then(|i| output.modes.get(i))
            .map(|m| (m.width, m.height, m.refresh_rate)),
        scale: logical.map_or(1.0, |l| l.scale),
        transform: logical.map_or(Transform::Normal, |l| l.transform),
        position: logical.map(|l| (l.x, l.y)),
    }
}

/// Put the setups on their outputs through niri's IPC (a preview until
/// saved). One failure does not keep the others from being set.
pub(crate) fn apply(setups: &Setups) -> io::Result<()> {
    let mut result = Ok(());
    for (output, setup) in setups {
        if let Err(error) = apply_one(output, setup) {
            result = Err(io::Error::new(error.kind(), format!("{output}: {error}")));
        }
    }
    result
}

fn apply_one(output: &str, setup: &OutputSetup) -> io::Result<()> {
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
    if let Some((x, y)) = setup.position {
        niwoe_niri::configure_output(
            &path,
            output,
            OutputAction::Position {
                position: PositionToSet::Specific(ConfiguredPosition { x, y }),
            },
        )?;
    }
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
        if let niwoe_config::OutputPositionConfig::Coord { x, y } = entry.position {
            let _ = writeln!(out, "    position x={x} y={y}");
        }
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
        entry.position = niwoe_config::OutputPositionConfig::Coord { x: -5, y: 1440 };
        let kdl = outputs_kdl(&[entry]);
        assert!(kdl.contains("output \"DP-1\" {"));
        assert!(kdl.contains("mode \"2560x1440@143.912\""));
        assert!(kdl.contains("scale 1.25"));
        assert!(kdl.contains("transform \"90\""));
        assert!(kdl.contains("focus-at-startup"));
        assert!(kdl.contains("position x=-5 y=1440"));
        let plain = outputs_kdl(&[OutputEntry::defaults_for("HDMI-A-1")]);
        assert!(plain.contains("scale 1.0") && plain.contains("transform \"normal\""));
        assert!(!plain.contains("position"));
        assert!(!plain.contains("mode") && !plain.contains("focus-at-startup"));
    }

    #[test]
    fn a_new_scale_or_rotation_moves_the_neighbour() {
        let setup = |x| OutputSetup {
            mode: Some((3840, 2160, 60_000)),
            scale: 1.5,
            transform: Transform::Normal,
            position: Some((x, 0)),
        };
        let mut setups: Setups = vec![("A".into(), setup(0)), ("B".into(), setup(2560))];
        change(&mut setups, 0, |s| s.scale = 1.75);
        assert_eq!(setups[1].1.position, Some((2195, 0)));
        change(&mut setups, 0, |s| s.scale = 1.5);
        assert_eq!(setups[1].1.position, Some((2560, 0)));
        change(&mut setups, 0, |s| s.transform = Transform::_90);
        assert_eq!(setups[1].1.position, Some((1440, 0)));
        // A lone output is left to niri.
        let mut one: Setups = vec![("A".into(), setup(0))];
        one[0].1.position = None;
        change(&mut one, 0, |s| s.scale = 2.0);
        assert_eq!(one[0].1.position, None);
    }

    #[test]
    fn the_countdown_rounds_up() {
        let now = Instant::now();
        let trial = Trial {
            previous: Vec::new(),
            wanted: Vec::new(),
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
