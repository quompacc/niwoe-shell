//! One login through greetd as a state machine, apart from the socket and
//! the screen, so every path can be tested.
//!
//! Enter with a typed password starts a session for the chosen user
//! (`create_session`). PAM may then ask any number of questions (greetd
//! warns against assuming a single password prompt): the first hidden
//! question gets the typed password, information and error messages are
//! shown and acknowledged, every further question is put to the user in
//! the pill. On success the session command is started; on an error the
//! session is cancelled and a new one begins with the next Enter.

use std::io;
use std::time::Duration;

use niwoe_sys::password;
use zeroize::Zeroizing;

use crate::greetd::{AuthKind, ErrorKind, Request, Response, Sink};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// No session; Enter starts one.
    Idle,
    /// A request is out, greetd has not answered yet.
    Waiting(Pending),
    /// PAM asked something the typed password does not answer.
    Asking(Echo),
    /// greetd starts the session once the greeter is gone.
    Started,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pending {
    Create,
    Answer,
    Start,
    Cancel,
}

/// Whether the answer to a question may be seen while it is typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Echo {
    Hidden,
    Visible,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// PAM said no: wrong password, locked or expired account.
    Denied,
    /// greetd could not create or start the session.
    Refused,
    /// The connection to greetd broke or took too long.
    Lost,
}

/// What a reply from greetd changed, for the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Nothing to show (a request went out, the wait goes on).
    Nothing,
    /// A question for the user is in the pill, or a message in the line.
    Changed,
    Failed(Failure),
    /// The session command was accepted: the greeter ends.
    Started,
}

/// How long greetd may take for each request. PAM sleeps a few seconds
/// after a wrong password (pam_faildelay); a hung greetd must not leave
/// the login waiting for ever.
pub fn timeout(pending: Pending) -> Duration {
    match pending {
        Pending::Create | Pending::Answer => Duration::from_secs(60),
        Pending::Start => Duration::from_secs(30),
        Pending::Cancel => Duration::from_secs(10),
    }
}

pub struct Flow {
    phase: Phase,
    /// The typed password, kept until PAM asks its first hidden question.
    answer: Zeroizing<String>,
    /// PAM's question while [`Phase::Asking`].
    question: String,
    /// PAM's last information or error message; true for an error.
    notice: Option<(String, bool)>,
    cmd: Vec<String>,
    env: Vec<String>,
}

impl Flow {
    /// A flow that starts `cmd` (argv) with `env` (`NAME=value`) on success.
    pub fn new(cmd: Vec<String>, env: Vec<String>) -> Flow {
        Flow {
            phase: Phase::Idle,
            answer: password::new(),
            question: String::new(),
            notice: None,
            cmd,
            env,
        }
    }

    /// Start this instead, from the next login on.
    pub fn choose(&mut self, cmd: Vec<String>) {
        self.cmd = cmd;
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// PAM's question, while it waits for the user's answer.
    pub fn question(&self) -> Option<(Echo, &str)> {
        match self.phase {
            Phase::Asking(echo) => Some((echo, self.question.trim())),
            _ => None,
        }
    }

    /// PAM's last message for the line below the pill; true for an error.
    pub fn notice(&self) -> Option<(&str, bool)> {
        self.notice
            .as_ref()
            .map(|(text, error)| (text.trim(), *error))
    }

    /// Enter: start a session for `user` with `typed` as the password, or
    /// answer PAM's question with it. `typed` is emptied either way; false
    /// when nothing was sent (busy, or nothing typed).
    pub fn submit(
        &mut self,
        sink: &mut impl Sink,
        user: &str,
        typed: &mut Zeroizing<String>,
    ) -> io::Result<bool> {
        match self.phase {
            Phase::Idle if !typed.is_empty() && !user.is_empty() => {
                // Swap the buffers: the password moves without a copy.
                std::mem::swap(&mut self.answer, typed);
                password::clear(typed);
                self.notice = None;
                self.phase = Phase::Waiting(Pending::Create);
                sink.send(&Request::CreateSession { username: user })?;
                Ok(true)
            }
            Phase::Asking(_) => {
                self.phase = Phase::Waiting(Pending::Answer);
                let sent = sink.send(&Request::PostAuthMessageResponse {
                    response: Some(typed.as_str()),
                });
                password::clear(typed);
                sent.map(|()| true)
            }
            _ => Ok(false),
        }
    }

    /// Give up the session that is being set up (Esc while PAM asks, or
    /// another user chosen).
    pub fn cancel(&mut self, sink: &mut impl Sink) -> io::Result<()> {
        match self.phase {
            Phase::Asking(_) | Phase::Waiting(Pending::Create | Pending::Answer) => {
                password::clear(&mut self.answer);
                self.phase = Phase::Waiting(Pending::Cancel);
                sink.send(&Request::CancelSession)
            }
            _ => Ok(()),
        }
    }

    /// The connection is gone: back to the start, nothing kept.
    pub fn reset(&mut self) {
        password::clear(&mut self.answer);
        self.question.clear();
        if self.phase != Phase::Started {
            self.phase = Phase::Idle;
        }
    }

    /// Handle greetd's reply to the request that is out.
    pub fn respond(&mut self, sink: &mut impl Sink, response: Response) -> io::Result<Outcome> {
        let Phase::Waiting(pending) = self.phase else {
            tracing::warn!("greetd replied without a request");
            return Ok(Outcome::Nothing);
        };
        match (pending, response) {
            (Pending::Cancel, response) => {
                if let Response::Error { description, .. } = response {
                    tracing::info!(%description, "cancel_session");
                }
                self.phase = Phase::Idle;
                Ok(Outcome::Nothing)
            }
            (
                Pending::Create | Pending::Answer,
                Response::AuthMessage {
                    auth_message_type,
                    auth_message,
                },
            ) => self.on_question(sink, auth_message_type, auth_message),
            (Pending::Create | Pending::Answer, Response::Success) => {
                password::clear(&mut self.answer);
                self.phase = Phase::Waiting(Pending::Start);
                sink.send(&Request::StartSession {
                    cmd: &self.cmd,
                    env: &self.env,
                })?;
                Ok(Outcome::Nothing)
            }
            (Pending::Start, Response::Success) => {
                self.phase = Phase::Started;
                Ok(Outcome::Started)
            }
            (Pending::Start, Response::AuthMessage { .. }) => {
                tracing::error!("greetd asked a question after start_session");
                self.fail(sink, Failure::Refused)
            }
            (
                pending,
                Response::Error {
                    error_type,
                    description,
                },
            ) => {
                // The description comes from greetd or PAM, never holds the
                // password, and helps to find a broken PAM setup.
                tracing::warn!(?pending, ?error_type, %description, "login failed");
                let failure = match error_type {
                    ErrorKind::AuthError => Failure::Denied,
                    ErrorKind::Error => Failure::Refused,
                };
                self.fail(sink, failure)
            }
        }
    }

    fn on_question(
        &mut self,
        sink: &mut impl Sink,
        kind: AuthKind,
        message: String,
    ) -> io::Result<Outcome> {
        match kind {
            AuthKind::Info | AuthKind::Error => {
                self.notice = Some((message, kind == AuthKind::Error));
                self.phase = Phase::Waiting(Pending::Answer);
                sink.send(&Request::PostAuthMessageResponse { response: None })?;
                Ok(Outcome::Changed)
            }
            // The typed password answers the first hidden question.
            AuthKind::Secret if !self.answer.is_empty() => {
                self.phase = Phase::Waiting(Pending::Answer);
                let sent = sink.send(&Request::PostAuthMessageResponse {
                    response: Some(self.answer.as_str()),
                });
                password::clear(&mut self.answer);
                sent.map(|()| Outcome::Nothing)
            }
            AuthKind::Secret | AuthKind::Visible => {
                self.question = message;
                self.phase = Phase::Asking(if kind == AuthKind::Secret {
                    Echo::Hidden
                } else {
                    Echo::Visible
                });
                Ok(Outcome::Changed)
            }
        }
    }

    /// greetd cancels a session on its own after an error, but a cancel is
    /// harmless and makes sure the next Enter starts fresh (greetd's own
    /// `agreety` does the same).
    fn fail(&mut self, sink: &mut impl Sink, failure: Failure) -> io::Result<Outcome> {
        password::clear(&mut self.answer);
        self.question.clear();
        self.phase = Phase::Waiting(Pending::Cancel);
        sink.send(&Request::CancelSession)?;
        Ok(Outcome::Failed(failure))
    }
}

#[cfg(test)]
#[path = "flow_tests.rs"]
mod tests;
