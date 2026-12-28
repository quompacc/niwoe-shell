//! The login's input as a state machine: which user, what is typed, what
//! the line below the pill says, which power pill waits for its second
//! choice. Keys and clicks come in, commands for the main loop go out;
//! greetd itself is the [`Flow`](crate::flow::Flow)'s business.

use niwoe_i18n::t;
use niwoe_scene::{FieldText, Tone};
use niwoe_sys::password;
use zeroize::Zeroizing;

use crate::flow::{Echo, Failure, Pending, Phase};
use crate::sessions::Session;

/// A key the login acts on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Enter,
    Backspace,
    Escape,
    /// Arrow up and down: the previous or next user.
    Up,
    Down,
    /// Arrow left or right: the other session.
    Sideways,
    Char(char),
}

/// Something on the screen that takes a click.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Submit,
    SwitchUser,
    Session,
    Power(Power),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Power {
    Reboot,
    PowerOff,
}

/// What the main loop has to do after an input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    None,
    /// Only the picture changed.
    Redraw,
    /// Hand the typed text to the flow.
    Submit,
    /// Another user: a half-done session must be cancelled.
    UserChanged,
    /// Esc while PAM asks: cancel the session.
    Cancel,
    /// Chosen twice: do it.
    Power(Power),
}

/// What happened to the last attempt, for the line below the pill.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Ready,
    Failed(Failure),
    /// Enter in the preview: nobody is logged in there.
    Preview,
}

pub struct View {
    /// The login names.
    pub users: Vec<String>,
    /// The names on the card, in the same order.
    shown: Vec<String>,
    pub user: usize,
    /// What each user chose to start; empty when there is nothing to choose.
    sessions: Vec<Session>,
    pub field: Zeroizing<String>,
    pub status: Status,
    pub caps_lock: bool,
    /// The power pill chosen once.
    pub armed: Option<Power>,
    /// The target under the pointer.
    pub hover: Option<Target>,
}

impl View {
    pub fn new(users: Vec<String>, shown: Vec<String>, last: Option<&str>) -> View {
        let user = last
            .and_then(|name| users.iter().position(|u| u == name))
            .unwrap_or(0);
        View {
            users,
            shown,
            user,
            sessions: Vec::new(),
            field: password::new(),
            status: Status::Ready,
            caps_lock: false,
            armed: None,
            hover: None,
        }
    }

    /// The login name of the user on the card, for greetd.
    pub fn user(&self) -> &str {
        self.users.get(self.user).map_or("", String::as_str)
    }

    /// The name on the card.
    pub fn shown(&self) -> &str {
        self.shown
            .get(self.user)
            .map_or(self.user(), String::as_str)
    }

    pub fn can_switch(&self) -> bool {
        self.users.len() > 1
    }

    /// Offer the choice between the sessions, with each user's last one.
    pub fn offer(&mut self, sessions: Vec<Session>) {
        self.sessions = sessions;
    }

    /// What the user on the card starts, if there is a choice.
    pub fn session(&self) -> Option<Session> {
        self.sessions.get(self.user).copied()
    }

    fn other_session(&mut self) -> Command {
        match self.sessions.get_mut(self.user) {
            Some(session) => {
                *session = session.other();
                Command::Redraw
            }
            None => Command::None,
        }
    }

    /// A key while the flow is in `phase`.
    pub fn key(&mut self, key: Key, phase: Phase) -> Command {
        let was_armed = self.armed.take().is_some();
        let busy = matches!(phase, Phase::Waiting(_) | Phase::Started);
        let changed = |c: Command| match c {
            Command::None if was_armed => Command::Redraw,
            c => c,
        };
        if busy {
            return changed(Command::None);
        }
        let command = match key {
            Key::Enter if !self.field.is_empty() => Command::Submit,
            Key::Enter => Command::None,
            Key::Backspace => {
                password::backspace(&mut self.field);
                self.status = Status::Ready;
                Command::Redraw
            }
            Key::Escape if !self.field.is_empty() => {
                password::clear(&mut self.field);
                self.status = Status::Ready;
                Command::Redraw
            }
            Key::Escape if matches!(phase, Phase::Asking(_)) => Command::Cancel,
            Key::Escape => Command::None,
            Key::Up => self.switch(-1),
            Key::Down => self.switch(1),
            Key::Sideways => self.other_session(),
            Key::Char(ch) if !ch.is_control() && password::push(&mut self.field, ch) => {
                self.status = Status::Ready;
                Command::Redraw
            }
            Key::Char(_) => Command::None,
        };
        changed(command)
    }

    /// A click on `target` (or beside every target) while the flow is in
    /// `phase`.
    pub fn click(&mut self, target: Option<Target>, phase: Phase) -> Command {
        let busy = matches!(phase, Phase::Waiting(_) | Phase::Started);
        match target {
            Some(Target::Power(power)) if self.armed == Some(power) => {
                self.armed = None;
                Command::Power(power)
            }
            Some(Target::Power(power)) => {
                self.armed = Some(power);
                Command::Redraw
            }
            other => {
                let was_armed = self.armed.take().is_some();
                let command = match other {
                    Some(Target::Submit) if !busy => self.key(Key::Enter, phase),
                    Some(Target::SwitchUser) if !busy => self.switch(1),
                    Some(Target::Session) if !busy => self.other_session(),
                    _ => Command::None,
                };
                match command {
                    Command::None if was_armed => Command::Redraw,
                    c => c,
                }
            }
        }
    }

    /// The pointer moved onto `target`; true when that changes the picture.
    pub fn hover(&mut self, target: Option<Target>) -> bool {
        let changed = self.hover != target;
        self.hover = target;
        changed
    }

    fn switch(&mut self, step: isize) -> Command {
        if !self.can_switch() {
            return Command::None;
        }
        let n = self.users.len() as isize;
        self.user = (self.user as isize + step).rem_euclid(n) as usize;
        password::clear(&mut self.field);
        self.status = Status::Ready;
        Command::UserChanged
    }

    /// The pill: PAM's question or t!("Password"), dots or the visible answer.
    pub fn field_text<'a>(&'a self, question: Option<(Echo, &'a str)>) -> FieldText<'a> {
        let echo = question.map_or(Echo::Hidden, |(echo, _)| echo);
        if self.field.is_empty() {
            let prompt = question
                .map(|(_, q)| q.trim_end_matches(':').trim())
                .filter(|q| !q.is_empty())
                .unwrap_or(t!("Password"));
            return FieldText::Placeholder(prompt);
        }
        match echo {
            Echo::Hidden => FieldText::Dots(self.field.chars().count()),
            Echo::Visible => FieldText::Visible(&self.field),
        }
    }

    /// The message below the name: failure before PAM's error before Caps
    /// Lock before PAM's information. Mostly empty.
    pub fn line<'a>(&self, phase: Phase, notice: Option<(&'a str, bool)>) -> (&'a str, Tone) {
        match (self.status, phase) {
            (_, Phase::Waiting(Pending::Start) | Phase::Started) => {
                return (t!("Starting the session …"), Tone::Dim)
            }
            (_, Phase::Waiting(Pending::Create | Pending::Answer)) => {
                return (t!("Checking …"), Tone::Dim)
            }
            (Status::Failed(failure), _) => return (failure_text(failure), Tone::Error),
            (Status::Preview, _) => {
                return (t!("Preview: nobody is signed in here."), Tone::Warning)
            }
            _ => {}
        }
        match notice {
            Some((text, true)) if !text.is_empty() => (text, Tone::Error),
            _ if self.caps_lock => (t!("Caps Lock is on"), Tone::Warning),
            Some((text, false)) if !text.is_empty() => (text, Tone::Dim),
            _ => ("", Tone::Dim),
        }
    }
}

fn failure_text(failure: Failure) -> &'static str {
    match failure {
        Failure::Denied => t!("Wrong password"),
        Failure::Refused => t!("Signing in is not possible right now."),
        Failure::Lost => t!("No connection to the login service."),
    }
}

#[cfg(test)]
#[path = "view_tests.rs"]
mod tests;
