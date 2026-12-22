//! A display preview that outlives the shell.
//!
//! The 15 s preview of a monitor change lives in the shell's memory. If the
//! shell dies during it, niri would keep the previewed mode (possibly a
//! black screen) until its config next changes. So while a preview runs,
//! the setup of all outputs before it is written to `$XDG_RUNTIME_DIR/niwoe/display-trial`;
//! "Behalten" or "Zurücknehmen" remove the file, and a shell that finds it
//! at start puts that setup back.

use std::path::PathBuf;

use crate::display_settings::{OutputSetup, Setups};

const FILE_NAME: &str = "display-trial";

fn path() -> Option<PathBuf> {
    let runtime = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?);
    runtime
        .is_absolute()
        .then(|| runtime.join("niwoe").join(FILE_NAME))
}

fn encode(setups: &Setups) -> String {
    let outputs = setups
        .iter()
        .map(|(output, setup)| encode_one(output, setup));
    serde_json::Value::Array(outputs.collect()).to_string()
}

fn encode_one(output: &str, setup: &OutputSetup) -> serde_json::Value {
    serde_json::json!({
        "output": output,
        "mode": setup.mode.map(|(width, height, millihz)| [
            u32::from(width),
            u32::from(height),
            millihz,
        ]),
        "scale": setup.scale,
        "transform": serde_json::to_value(setup.transform).unwrap_or_default(),
        "position": setup.position,
    })
}

fn decode(text: &str) -> Option<Setups> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    value.as_array()?.iter().map(decode_one).collect()
}

fn decode_one(value: &serde_json::Value) -> Option<(String, OutputSetup)> {
    let output = value.get("output")?.as_str()?.to_string();
    let mode = match value.get("mode")? {
        serde_json::Value::Null => None,
        serde_json::Value::Array(parts) => {
            let part = |i: usize| parts.get(i).and_then(serde_json::Value::as_u64);
            Some((
                u16::try_from(part(0)?).ok()?,
                u16::try_from(part(1)?).ok()?,
                u32::try_from(part(2)?).ok()?,
            ))
        }
        _ => return None,
    };
    let scale = value.get("scale")?.as_f64()?;
    let transform = serde_json::from_value(value.get("transform")?.clone()).ok()?;
    let position = serde_json::from_value(value.get("position")?.clone()).ok()?;
    Some((
        output,
        OutputSetup {
            mode,
            scale,
            transform,
            position,
        },
    ))
}

/// A preview started; `previous` is what undoes it.
pub(crate) fn remember(previous: &Setups) {
    let Some(path) = path() else {
        return;
    };
    let text = encode(previous);
    if let Err(error) = niwoe_config::atomic_file::write_atomic(&path, text.as_bytes(), 0o600) {
        tracing::warn!(
            "display preview not recorded at {}: {error}",
            path.display()
        );
    }
}

/// The preview was kept or undone.
pub(crate) fn forget() {
    if let Some(path) = path() {
        match std::fs::remove_file(&path) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => tracing::warn!("{}: {error}", path.display()),
        }
    }
}

/// At start: undo a preview an earlier shell left running.
pub(crate) fn restore_after_crash() {
    let Some(path) = path() else {
        return;
    };
    let Ok(text) = std::fs::read_to_string(&path) else {
        return;
    };
    match decode(&text) {
        Some(previous) => match crate::display_settings::apply(&previous) {
            Ok(()) => tracing::warn!("unconfirmed display preview undone"),
            Err(error) => tracing::warn!("display preview not undone: {error}"),
        },
        None => tracing::warn!("{}: unreadable, ignored", path.display()),
    }
    // One attempt: a later session must not get an old setup back.
    forget();
}

#[cfg(test)]
mod tests {
    use super::*;
    use niwoe_niri::Transform;

    #[test]
    fn a_setup_round_trips() {
        let setup = OutputSetup {
            mode: Some((2560, 1440, 143_912)),
            scale: 1.25,
            transform: Transform::Flipped270,
            position: Some((-20, 1440)),
        };
        let off = OutputSetup {
            mode: None,
            scale: 1.0,
            transform: Transform::Normal,
            position: None,
        };
        let setups = vec![("DP-1".to_string(), setup), ("HDMI-A-1".to_string(), off)];
        assert_eq!(decode(&encode(&setups)), Some(setups));
    }

    #[test]
    fn broken_files_are_rejected() {
        assert!(decode("").is_none());
        assert!(decode("[{\"output\":\"DP-1\"}]").is_none());
        assert!(decode(
            "[{\"output\":\"DP-1\",\"mode\":[70000,1,1],\"scale\":1.0,\"transform\":\"Normal\",\"position\":null}]"
        )
        .is_none());
    }
}
