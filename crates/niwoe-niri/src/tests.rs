use super::*;
use std::os::unix::net::UnixListener;

fn workspace(id: u64, idx: u8, output: &str, focused: bool) -> Workspace {
    Workspace {
        id,
        idx,
        name: None,
        output: Some(output.into()),
        is_urgent: false,
        is_active: focused,
        is_focused: focused,
        active_window_id: None,
    }
}

fn window(id: u64, workspace_id: u64, focused: bool) -> Window {
    serde_json::from_value(serde_json::json!({
        "id": id,
        "title": format!("Fenster {id}"),
        "app_id": "kitty",
        "pid": null,
        "workspace_id": workspace_id,
        "is_focused": focused,
        "is_floating": false,
        "is_urgent": false,
        "layout": {
            "pos_in_scrolling_layout": null,
            "tile_size": [100.0, 100.0],
            "window_size": [100, 100],
            "tile_pos_in_workspace_view": null,
            "window_offset_in_tile": [0.0, 0.0]
        },
        "focus_timestamp": null
    }))
    .expect("window fixture matches niri-ipc")
}

#[test]
fn workspaces_are_ordered_by_output_and_index() {
    let mut model = Model::default();
    let change = model.apply(Event::WorkspacesChanged {
        workspaces: vec![
            workspace(7, 2, "DP-1", false),
            workspace(3, 1, "HDMI-A-1", false),
            workspace(5, 1, "DP-1", true),
        ],
    });
    assert_eq!(
        change,
        Change {
            workspaces: true,
            windows: false
        }
    );
    let ids: Vec<u64> = model.workspaces().iter().map(|w| w.id).collect();
    assert_eq!(ids, [5, 7, 3]);
    assert_eq!(model.focused_workspace().map(|w| w.id), Some(5));
}

#[test]
fn window_focus_follows_events() {
    let mut model = Model::default();
    model.apply(Event::WorkspacesChanged {
        workspaces: vec![
            workspace(1, 1, "DP-1", true),
            workspace(2, 2, "DP-1", false),
        ],
    });
    let change = model.apply(Event::WindowsChanged {
        windows: vec![window(11, 2, false), window(10, 1, true)],
    });
    assert!(change.windows && !change.workspaces);
    let ids: Vec<u64> = model.windows().iter().map(|w| w.id).collect();
    assert_eq!(ids, [10, 11]);
    model.apply(Event::WindowFocusChanged { id: Some(11) });
    assert_eq!(model.focused_window().map(|w| w.id), Some(11));
    model.apply(Event::WindowClosed { id: 11 });
    assert_eq!(model.windows().len(), 1);
}

fn socket_in_tempdir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("niwoe-niri-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("niri.sock")
}

#[test]
fn run_action_sends_one_request_and_reads_the_reply() {
    let path = socket_in_tempdir("action");
    let listener = UnixListener::bind(&path).unwrap();
    let server = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        reader
            .get_mut()
            .write_all(b"{\"Ok\":\"Handled\"}\n")
            .unwrap();
        line
    });
    run_action(
        &path,
        Action::FocusWorkspace {
            reference: WorkspaceReferenceArg::Index(3),
            skip_animation: false,
        },
    )
    .unwrap();
    let request: serde_json::Value = serde_json::from_str(&server.join().unwrap()).unwrap();
    assert_eq!(
        request,
        serde_json::json!({"Action": {"FocusWorkspace": {"reference": {"Index": 3}, "skip_animation": false}}})
    );
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn niri_errors_are_reported() {
    let path = socket_in_tempdir("error");
    let listener = UnixListener::bind(&path).unwrap();
    let server = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        reader
            .get_mut()
            .write_all(b"{\"Err\":\"no such workspace\"}\n")
            .unwrap();
    });
    let error = run_action(&path, previous_window()).unwrap_err();
    server.join().unwrap();
    assert!(error.to_string().contains("no such workspace"));
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn event_stream_delivers_events_and_ends_with_the_socket() {
    let path = socket_in_tempdir("events");
    let listener = UnixListener::bind(&path).unwrap();
    let socket = path.clone();
    let server = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        assert_eq!(line.trim(), "\"EventStream\"");
        let out = reader.get_mut();
        out.write_all(b"{\"Ok\":\"Handled\"}\n").unwrap();
        out.write_all(b"{\"SomethingFromTheFuture\":{}}\n").unwrap();
        out.write_all(b"{\"WindowFocusChanged\":{\"id\":4}}\n")
            .unwrap();
        std::fs::remove_file(&socket).unwrap();
    });
    let (tx, rx) = std::sync::mpsc::channel();
    let handle = spawn_event_stream(&path, move |event| tx.send(event).is_ok()).unwrap();
    server.join().unwrap();
    handle.join().unwrap();
    let events: Vec<Event> = rx.try_iter().collect();
    assert!(matches!(
        events.as_slice(),
        [Event::WindowFocusChanged { id: Some(4) }]
    ));
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn a_silent_niri_times_out_instead_of_blocking() {
    let path = socket_in_tempdir("silent");
    let listener = UnixListener::bind(&path).unwrap();
    let (done_tx, done_rx) = std::sync::mpsc::channel::<()>();
    let server = std::thread::spawn(move || {
        let (_stream, _) = listener.accept().unwrap();
        // Hold the connection open without answering.
        let _ = done_rx.recv();
    });
    let started = std::time::Instant::now();
    let error = run_action(&path, previous_window()).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::TimedOut);
    assert!(started.elapsed() < REQUEST_TIMEOUT * 3);
    done_tx.send(()).unwrap();
    server.join().unwrap();
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn reply_lines_are_bounded() {
    let mut endless = io::Cursor::new(vec![b'x'; 64]);
    let mut line = String::new();
    let error = read_bounded_line(&mut endless, 16, &mut line).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    assert!(line.len() <= 16);

    let mut fine = io::Cursor::new(b"{\"Ok\":\"Handled\"}\nrest".to_vec());
    line.clear();
    read_bounded_line(&mut fine, 64, &mut line).unwrap();
    assert_eq!(line, "{\"Ok\":\"Handled\"}\n");
}

fn event(json: serde_json::Value) -> Event {
    serde_json::from_value(json).expect("event fixture matches niri-ipc")
}

#[test]
fn events_for_unknown_ids_ask_for_a_resync_instead_of_panicking() {
    let mut model = Model::default();
    model.apply(Event::WorkspacesChanged {
        workspaces: vec![workspace(1, 1, "DP-1", true)],
    });
    model.apply(Event::WindowsChanged {
        windows: vec![window(10, 1, true)],
    });
    assert!(!model.take_resync());
    let strays = [
        Event::WindowClosed { id: 99 },
        Event::WorkspaceActivated {
            id: 42,
            focused: true,
        },
        Event::WorkspaceActiveWindowChanged {
            workspace_id: 42,
            active_window_id: Some(10),
        },
        event(
            serde_json::json!({"WindowLayoutsChanged": {"changes": [[99, {
                "pos_in_scrolling_layout": null,
                "tile_size": [1.0, 1.0],
                "window_size": [1, 1],
                "tile_pos_in_workspace_view": null,
                "window_offset_in_tile": [0.0, 0.0]
            }]]}}),
        ),
        Event::KeyboardLayoutSwitched { idx: 1 },
        Event::CastStopped { stream_id: 5 },
    ];
    for stray in strays {
        assert_eq!(model.apply(stray), Change::default());
        assert!(model.take_resync(), "a stray event marks the model stale");
        assert!(!model.take_resync(), "the mark is taken once");
    }
    // The model is untouched and still follows fitting events.
    assert_eq!(model.windows().len(), 1);
    model.apply(Event::WindowClosed { id: 10 });
    assert!(model.windows().is_empty());
    assert!(!model.take_resync());
}

#[test]
fn unknown_events_are_skipped_and_broken_known_ones_are_not() {
    assert!(matches!(
        events::classify("{\"WindowFocusChanged\":{\"id\":4}}"),
        events::Line::Event(_)
    ));
    assert!(matches!(
        events::classify("{\"SomethingFromTheFuture\":{\"x\":1}}"),
        events::Line::Unknown
    ));
    assert!(matches!(
        events::classify("\"FutureUnitEvent\""),
        events::Line::Unknown
    ));
    assert!(matches!(
        events::classify("{\"WindowClosed\":{\"id\":\"eleven\"}}"),
        events::Line::Broken
    ));
    assert!(matches!(
        events::classify("{\"WindowsChanged\":{\"windows\":[{\"id\":1}]}}"),
        events::Line::Broken
    ));
    assert!(matches!(
        events::classify("not json\n"),
        events::Line::Broken
    ));
}

/// Accept one event-stream client and answer the handshake.
fn accept_subscriber(listener: &UnixListener) -> UnixStream {
    let (stream, _) = listener.accept().unwrap();
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    assert_eq!(line.trim(), "\"EventStream\"");
    let mut stream = reader.into_inner();
    stream.write_all(b"{\"Ok\":\"Handled\"}\n").unwrap();
    stream
}

fn send_event(stream: &mut UnixStream, event: &Event) {
    let mut line = serde_json::to_string(event).unwrap();
    line.push('\n');
    stream.write_all(line.as_bytes()).unwrap();
}

#[test]
fn a_broken_state_event_reconnects_for_the_full_state() {
    let path = socket_in_tempdir("resync-broken");
    let listener = UnixListener::bind(&path).unwrap();
    let socket = path.clone();
    let server = std::thread::spawn(move || {
        let mut first = accept_subscriber(&listener);
        send_event(
            &mut first,
            &Event::WorkspacesChanged {
                workspaces: vec![workspace(1, 1, "DP-1", true)],
            },
        );
        first
            .write_all(b"{\"WindowClosed\":{\"id\":\"eleven\"}}\n")
            .unwrap();
        let mut second = accept_subscriber(&listener);
        send_event(
            &mut second,
            &Event::WorkspacesChanged {
                workspaces: vec![workspace(2, 1, "DP-1", true)],
            },
        );
        std::fs::remove_file(&socket).unwrap();
    });
    let (tx, rx) = std::sync::mpsc::channel();
    let stream = spawn_event_stream(&path, move |event| tx.send(event).is_ok()).unwrap();
    server.join().unwrap();
    stream.join().unwrap();
    let ids: Vec<u64> = rx
        .try_iter()
        .filter_map(|event| match event {
            Event::WorkspacesChanged { workspaces } => Some(workspaces[0].id),
            _ => None,
        })
        .collect();
    assert_eq!(ids, [1, 2]);
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn resync_on_request_reconnects() {
    let path = socket_in_tempdir("resync-request");
    let listener = UnixListener::bind(&path).unwrap();
    let socket = path.clone();
    let (resynced_tx, resynced_rx) = std::sync::mpsc::channel();
    let server = std::thread::spawn(move || {
        let mut first = accept_subscriber(&listener);
        send_event(&mut first, &Event::WindowFocusChanged { id: Some(1) });
        let mut second = accept_subscriber(&listener);
        send_event(&mut second, &Event::WindowFocusChanged { id: Some(2) });
        resynced_tx.send(()).unwrap();
        std::fs::remove_file(&socket).unwrap();
        drop(first);
    });
    let (tx, rx) = std::sync::mpsc::channel();
    let stream = spawn_event_stream(&path, move |event| tx.send(event).is_ok()).unwrap();
    assert!(matches!(
        rx.recv().unwrap(),
        Event::WindowFocusChanged { id: Some(1) }
    ));
    stream.resync();
    resynced_rx.recv().unwrap();
    assert!(matches!(
        rx.recv().unwrap(),
        Event::WindowFocusChanged { id: Some(2) }
    ));
    server.join().unwrap();
    stream.join().unwrap();
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn a_closed_stream_reconnects_until_the_socket_is_gone() {
    let path = socket_in_tempdir("reconnect");
    let listener = UnixListener::bind(&path).unwrap();
    let socket = path.clone();
    let server = std::thread::spawn(move || {
        let mut first = accept_subscriber(&listener);
        send_event(&mut first, &Event::WindowFocusChanged { id: Some(1) });
        drop(first);
        let mut second = accept_subscriber(&listener);
        send_event(&mut second, &Event::WindowFocusChanged { id: Some(2) });
        // niri exits: its socket file goes away with the connection.
        std::fs::remove_file(&socket).unwrap();
    });
    let (tx, rx) = std::sync::mpsc::channel();
    let stream = spawn_event_stream(&path, move |event| tx.send(event).is_ok()).unwrap();
    server.join().unwrap();
    stream.join().unwrap();
    let ids: Vec<Option<u64>> = rx
        .try_iter()
        .filter_map(|event| match event {
            Event::WindowFocusChanged { id } => Some(id),
            _ => None,
        })
        .collect();
    assert_eq!(ids, [Some(1), Some(2)]);
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn our_own_compositor_is_known_by_its_socket() {
    let has = |path: &str| is_niwoe(Path::new(path));
    assert!(has("/run/user/1000/niwoe-compositor.wayland-1.sock"));
    assert!(!has("/run/user/1000/niri.wayland-1.42.sock"));
}

#[test]
fn the_keys_of_our_compositor_are_read() {
    let reply = r#"{"Ok":[{"group":"windows","key":"Mod+Q","title":"Close window"}]}"#;
    let keys = keys_of(reply).unwrap();
    assert_eq!(keys[0].key, "Mod+Q");
    assert!(keys_of(r#"{"Ok":[{"key":"Mod+Q"}]}"#).is_err());
    assert!(keys_of(r#"{"Err":"not known here"}"#).is_err());
}

fn previous_window() -> Action {
    Action::FocusWindowPrevious {
        scope: None,
        filter: None,
    }
}
