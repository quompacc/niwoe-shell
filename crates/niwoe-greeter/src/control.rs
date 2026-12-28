//! Between input, greetd and the screen: a key or click goes through the
//! [`View`](crate::view::View), its command through the
//! [`Flow`](crate::flow::Flow) to greetd, greetd's reply back to the view.

use std::time::Instant;

use niwoe_sys::password;

use crate::flow::{Failure, Outcome, Phase};
use crate::greetd::{Client, IpcError};
use crate::picture;
use crate::sessions::{self, Session};
use crate::view::{Command, Key, Status, Target};
use crate::wayland::{AppState, Backend, Exit};

pub fn key(state: &mut AppState, key: Key) {
    // The preview has a way out; the real login has none.
    let preview = matches!(state.backend, Backend::Preview);
    if preview && key == Key::Escape && state.view.field.is_empty() {
        state.exit = Some(Exit::Closed);
        return;
    }
    let command = state.view.key(key, state.flow.phase());
    run(state, command);
}

pub fn click(state: &mut AppState) {
    let target = state.view.hover;
    let command = state.view.click(target, state.flow.phase());
    run(state, command);
}

/// The pointer moved to `at` on the surface it is over (`None`: it left).
pub fn pointer_moved(state: &mut AppState, at: Option<(f64, f64)>) {
    let on_card = state
        .screens
        .first()
        .is_some_and(|first| state.pointer_on.as_ref() == Some(&first.surface));
    let target = match (at, state.screens.first()) {
        (Some((x, y)), Some(first)) if on_card => {
            let targets = picture::targets(
                first.width,
                first.height,
                state.view.can_switch(),
                state.view.armed,
                &state.layout,
                state.view.session().map(Session::label),
            );
            picture::target_at(&targets, x, y)
        }
        _ => None,
    };
    let before = state.view.hover;
    if state.view.hover(target) && (shows_hover(before) || shows_hover(target)) {
        state.content_changed();
    }
}

/// Whether the pointer over `target` changes its look.
fn shows_hover(target: Option<Target>) -> bool {
    matches!(
        target,
        Some(Target::SwitchUser | Target::Session | Target::Power(_))
    )
}

fn run(state: &mut AppState, command: Command) {
    match command {
        Command::None => return,
        Command::Redraw => {}
        Command::Submit => submit(state),
        Command::UserChanged | Command::Cancel => {
            if command == Command::UserChanged {
                state.user_changed();
            }
            let result = match &mut state.backend {
                Backend::Greetd {
                    client: Some(client),
                    ..
                } => state.flow.cancel(client),
                _ => Ok(()),
            };
            if let Err(error) = result {
                lost(state, &IpcError::Io(error));
            }
            state.arm_deadline();
        }
        Command::Power(power) => {
            if matches!(state.backend, Backend::Preview) {
                tracing::info!(?power, "preview: power action not done");
                state.view.status = Status::Preview;
            } else {
                crate::power::request(power);
            }
        }
    }
    state.content_changed();
}

fn submit(state: &mut AppState) {
    let user = state.view.user().to_string();
    if let Some(session) = state.view.session() {
        state.flow.choose(session.command(&state.start));
    }
    let client = match &mut state.backend {
        Backend::Preview => {
            // Never a real login: the field empties, the line says why.
            password::clear(&mut state.view.field);
            state.view.status = Status::Preview;
            return;
        }
        Backend::Greetd { socket, client } => {
            if client.is_none() {
                match Client::connect(socket) {
                    Ok(new) => *client = Some(new),
                    Err(error) => {
                        tracing::error!(?socket, %error, "greetd not reachable");
                        password::clear(&mut state.view.field);
                        state.view.status = Status::Failed(Failure::Lost);
                        return;
                    }
                }
            }
            client.as_mut().expect("connected above")
        }
    };
    let sent = state.flow.submit(client, &user, &mut state.view.field);
    if let Err(error) = sent {
        lost(state, &IpcError::Io(error));
        return;
    }
    state.view.status = Status::Ready;
    state.arm_deadline();
}

/// greetd's socket is readable.
pub fn greetd_ready(state: &mut AppState) {
    loop {
        let Backend::Greetd {
            client: Some(client),
            ..
        } = &mut state.backend
        else {
            return;
        };
        let response = match client.receive() {
            Ok(Some(response)) => response,
            Ok(None) => return,
            Err(error) => {
                lost(state, &error);
                return;
            }
        };
        match state.flow.respond(client, response) {
            Ok(outcome) => on_outcome(state, outcome),
            Err(error) => lost(state, &IpcError::Io(error)),
        }
        state.arm_deadline();
        state.content_changed();
    }
}

fn on_outcome(state: &mut AppState, outcome: Outcome) {
    match outcome {
        Outcome::Nothing | Outcome::Changed => {}
        Outcome::Failed(failure) => {
            password::clear(&mut state.view.field);
            state.view.status = Status::Failed(failure);
        }
        Outcome::Started => {
            tracing::info!(user = state.view.user(), "session accepted by greetd");
            if let Err(error) = state.memory.remember(state.view.user()) {
                tracing::warn!(%error, "last user not remembered");
            }
            if let Some(session) = state.view.session() {
                let user = state.view.user();
                if let Err(error) = sessions::remember(&state.memory, user, session) {
                    tracing::warn!(%error, "session not remembered");
                }
            }
            state.exit = Some(Exit::Session);
        }
    }
}

/// The deadline for greetd's answer passed.
pub fn check_deadline(state: &mut AppState, now: Instant) {
    if state.deadline.is_some_and(|deadline| now >= deadline) {
        tracing::error!(phase = ?state.flow.phase(), "greetd did not answer in time");
        lost(state, &IpcError::Io(std::io::ErrorKind::TimedOut.into()));
    }
}

/// The connection is unusable: drop it (greetd cancels the session of a
/// closed connection) and start over with the next Enter.
fn lost(state: &mut AppState, error: &IpcError) {
    tracing::error!(%error, "greetd connection lost");
    if let Backend::Greetd { client, .. } = &mut state.backend {
        *client = None;
    }
    state.flow.reset();
    state.deadline = None;
    password::clear(&mut state.view.field);
    if state.flow.phase() != Phase::Started {
        state.view.status = Status::Failed(Failure::Lost);
    }
    state.content_changed();
}
