//! A display preview that outlives the shell.
//!
//! The 15 s preview of a monitor change lives in the shell's memory. If the
//! shell dies during it, niri would keep the previewed mode (possibly a
//! black screen) until its config next changes. So while a preview runs,
//! the setup it replaced is written to `$XDG_RUNTIME_DIR/niwoe/display-trial`;
//! "Behalten" or "Zurücknehmen" remove the file, and a shell that finds it
//! at start puts that setup back.

use std::path::PathBuf;

use crate::display_settings::OutputSetup;

const FILE_NAME: &str = "display-trial";

fn path() -> Option<PathBuf> {
    let runtime = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?);
    runtime
        .is_absolute()
        .then(|| runtime.join("niwoe").join(FILE_NAME))
}

fn encode(output: &str, setup: &OutputSetup) -> String {
    serde_json::json!({
        "output": output,
        "mode": setup.mode.map(|(width, height, millihz)| [
            u32::from(width),
            u32::from(height),
            millihz,
        ]),
        "scale": setup.scale,
        "transform": serde_json::to_value(setup.transform).unwrap_or_default(),
    })
    .to_string()
}

fn decode(text: &str) -> Option<(String, OutputSetup)> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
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
    Some((
        output,
        OutputSetup {
            mode,
            scale,
            transform,
        },
    ))
}

/// A preview of `output` started; `previous` is what undoes it.
pub(crate) fn remember(output: &str, previous: &OutputSetup) {
    let Some(path) = path() else {
        return;
    };
    let text = encode(output, previous);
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
        Some((output, previous)) => match crate::display_settings::apply(&output, &previous) {
            Ok(()) => tracing::warn!("output {output}: unconfirmed preview undone"),
            Err(error) => tracing::warn!("output {output}: preview not undone: {error}"),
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
        };
        let (output, back) = decode(&encode("DP-1", &setup)).unwrap();
        assert_eq!(output, "DP-1");
        assert_eq!(back, setup);
        let off = OutputSetup {
            mode: None,
            scale: 1.0,
            transform: Transform::Normal,
        };
        assert_eq!(decode(&encode("HDMI-A-1", &off)).unwrap().1, off);
    }

    #[test]
    fn broken_files_are_rejected() {
        assert!(decode("").is_none());
        assert!(decode("{\"output\":\"DP-1\"}").is_none());
        assert!(decode(
            "{\"output\":\"DP-1\",\"mode\":[70000,1,1],\"scale\":1.0,\"transform\":\"Normal\"}"
        )
        .is_none());
    }
}
