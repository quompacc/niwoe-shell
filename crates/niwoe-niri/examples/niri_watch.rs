//! Print niri's workspaces and windows on every change: `cargo run --example niri_watch`.
use niwoe_niri::{socket_path, spawn_event_stream, Model};

fn main() -> std::io::Result<()> {
    let mut model = Model::default();
    let handle = spawn_event_stream(&socket_path()?, move |event| {
        let change = model.apply(event);
        if change.workspaces || change.windows {
            for workspace in model.workspaces() {
                let windows: Vec<String> = model
                    .windows()
                    .into_iter()
                    .filter(|window| window.workspace_id == Some(workspace.id))
                    .map(|window| window.app_id.clone().unwrap_or_default())
                    .collect();
                println!(
                    "{}{} {:?} {} {:?}",
                    if workspace.is_focused { '*' } else { ' ' },
                    workspace.idx,
                    workspace.name,
                    workspace.output.as_deref().unwrap_or("-"),
                    windows
                );
            }
            println!("--");
        }
        true
    })?;
    let _ = handle.join();
    Ok(())
}
