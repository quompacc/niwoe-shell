// Polkit authentication agent — system-bus side.
//
// Implements `org.freedesktop.PolicyKit1.AuthenticationAgent`, registers
// itself with `org.freedesktop.PolicyKit1.Authority` for the current
// `unix-session`, and serializes incoming BeginAuthentication requests
// onto a calloop channel for the UI main loop to handle.
//
// On the way back, the UI's `Outcome` ends BeginAuthentication. The
// setuid `polkit-agent-helper-1` that ran PAM has already answered
// polkitd, which is what grants the action.

use std::collections::HashMap;
use std::io;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use smithay_client_toolkit::reexports::calloop::channel as cchannel;
use tokio::sync::oneshot;
use tracing::{debug, error, info, warn};
use zbus::{
    interface,
    message::Header,
    proxy,
    zvariant::{OwnedValue, Value},
};

mod registration;

pub const AGENT_OBJECT_PATH: &str = "/org/freedesktop/PolicyKit1/AuthenticationAgent";

const POLKIT_BUS_NAME: &str = "org.freedesktop.PolicyKit1";

/// One polkit identity (we only support unix-user; unix-group is rare
/// for end-user auth flows).
#[derive(Clone, Debug)]
pub struct Identity {
    pub uid: u32,
    /// The login name, for PAM.
    pub username: String,
    /// The full name, for the dialog.
    pub shown: String,
}

/// A pending auth request, forwarded from the dbus thread to the UI loop.
pub struct AuthRequest {
    pub action_id: String,
    pub message: String,
    pub cookie: String,
    pub identities: Vec<Identity>,
    /// UI loop sends the user's outcome back here. Dropping it (or sending
    /// `Cancelled`) makes BeginAuthentication return without granting.
    pub reply: oneshot::Sender<Outcome>,
}

/// Result of a single BeginAuthentication round.
pub enum Outcome {
    /// PAM succeeded. Response2 an polkitd macht der setuid-Helper, nicht
    /// der Agent.
    Authenticated,
    /// User dismissed or PAM failed after retries. polkitd treats this
    /// as "not authorised".
    Cancelled,
}

/// Cancellations from polkit (CancelAuthentication) are forwarded as
/// the bare cookie; UI maps it to whichever popup is currently showing.
pub enum DbusEvent {
    BeginAuth(AuthRequest),
    /// Another program needs a password (`ask.rs`).
    Ask(crate::ask::Question),
    Cancel {
        cookie: String,
    },
}

#[derive(Clone)]
struct AgentService {
    tx: cchannel::Sender<DbusEvent>,
    /// cookie -> oneshot tx (used by CancelAuthentication to wake the
    /// pending BeginAuthentication future)
    pending: Arc<Mutex<HashMap<String, oneshot::Sender<()>>>>,
    /// Unique bus name of the current polkit authority; only it may call
    /// the agent. Kept up to date by `registration::maintain`.
    authority_owner: Arc<Mutex<Option<String>>>,
}

#[interface(name = "org.freedesktop.PolicyKit1.AuthenticationAgent")]
impl AgentService {
    /// polkitd → agent. We forward to the UI loop and await its reply
    /// via a oneshot. If the user authenticates, we call
    /// AuthenticationAgentResponse2 on polkitd BEFORE returning.
    #[allow(clippy::too_many_arguments)]
    async fn begin_authentication(
        &self,
        #[zbus(header)] header: Header<'_>,
        action_id: String,
        message: String,
        icon_name: String,
        details: HashMap<String, String>,
        cookie: String,
        identities: Vec<(String, HashMap<String, OwnedValue>)>,
    ) -> zbus::fdo::Result<()> {
        self.check_caller(&header)?;
        check_cookie(&cookie)?;
        // The dialog shows no per-action icon.
        drop(icon_name);
        let ids = parse_identities(&identities);
        if ids.is_empty() {
            warn!(action_id, "polkit: no usable identities, declining");
            return Ok(());
        }
        info!(
            action_id = %action_id,
            identities = ids.len(),
            "polkit: BeginAuthentication received"
        );

        let (reply_tx, reply_rx) = oneshot::channel();
        let (cancel_tx, mut cancel_rx) = oneshot::channel();

        {
            let mut pending = self.pending.lock().unwrap();
            pending.insert(cookie.clone(), cancel_tx);
        }

        // The dialog shows a title and polkit's message, not the command
        // or action (decision of the user, 21.12.2026: only the password
        // is asked). polkitd passes only its own details here
        // (`polkit.caller-pid`, …); the package names are in the message.
        drop(details);
        let req = AuthRequest {
            action_id,
            message,
            cookie: cookie.clone(),
            identities: ids,
            reply: reply_tx,
        };
        if let Err(e) = self.tx.send(DbusEvent::BeginAuth(req)) {
            warn!(error = ?e, "polkit: UI channel closed; declining auth");
            self.pending.lock().unwrap().remove(&cookie);
            return Ok(());
        }

        let outcome = tokio::select! {
            r = reply_rx => r.unwrap_or(Outcome::Cancelled),
            _ = &mut cancel_rx => Outcome::Cancelled,
        };

        self.pending.lock().unwrap().remove(&cookie);

        // No Response2 call here: the setuid `polkit-agent-helper-1`
        // that did PAM also called Response on polkitd as root. We just
        // return — the BeginAuthentication reply tells polkitd we're
        // done. On Cancel we still return Ok(()) without the helper
        // having called Response, so polkitd treats the action as not
        // authorised.
        let _ = outcome;
        Ok(())
    }

    /// polkitd → agent. Wake the matching BeginAuthentication future so
    /// it returns; also tell the UI to close its popup.
    async fn cancel_authentication(
        &self,
        #[zbus(header)] header: Header<'_>,
        cookie: String,
    ) -> zbus::fdo::Result<()> {
        self.check_caller(&header)?;
        check_cookie(&cookie)?;
        debug!("polkit: CancelAuthentication");
        if let Some(tx) = self.pending.lock().unwrap().remove(&cookie) {
            let _ = tx.send(());
        }
        let _ = self.tx.send(DbusEvent::Cancel { cookie });
        Ok(())
    }
}

#[proxy(
    interface = "org.freedesktop.PolicyKit1.Authority",
    default_service = "org.freedesktop.PolicyKit1",
    default_path = "/org/freedesktop/PolicyKit1/Authority"
)]
trait Authority {
    fn register_authentication_agent(
        &self,
        subject: &(String, HashMap<String, Value<'_>>),
        locale: &str,
        object_path: &str,
    ) -> zbus::Result<()>;

    fn unregister_authentication_agent(
        &self,
        subject: &(String, HashMap<String, Value<'_>>),
        object_path: &str,
    ) -> zbus::Result<()>;
}

impl AgentService {
    fn new(tx: cchannel::Sender<DbusEvent>) -> Self {
        Self {
            tx,
            pending: Arc::new(Mutex::new(HashMap::new())),
            authority_owner: Arc::new(Mutex::new(None)),
        }
    }

    fn set_authority_owner(&self, owner: Option<String>) {
        *self.authority_owner.lock().unwrap() = owner;
    }

    /// Only the current polkit authority may drive the agent.
    fn check_caller(&self, header: &Header<'_>) -> zbus::fdo::Result<()> {
        let sender = header.sender().map(|name| name.as_str());
        let owner = self.authority_owner.lock().unwrap();
        if caller_allowed(sender, owner.as_deref()) {
            Ok(())
        } else {
            warn!(
                ?sender,
                "polkit: agent call from a sender that is not the authority; rejected"
            );
            Err(zbus::fdo::Error::AccessDenied(
                "only the polkit authority may call this agent".into(),
            ))
        }
    }

    fn cancel_pending(&self) {
        let pending = std::mem::take(&mut *self.pending.lock().unwrap());
        for (cookie, cancel) in pending {
            let _ = cancel.send(());
            let _ = self.tx.send(DbusEvent::Cancel { cookie });
        }
    }
}

fn caller_allowed(sender: Option<&str>, owner: Option<&str>) -> bool {
    matches!((sender, owner), (Some(sender), Some(owner)) if sender == owner)
}

/// The cookie goes to the helper as one line on its stdin; a control
/// character (above all a newline) would add protocol lines.
fn check_cookie(cookie: &str) -> zbus::fdo::Result<()> {
    if cookie.chars().any(char::is_control) {
        return Err(zbus::fdo::Error::InvalidArgs(
            "cookie contains control characters".into(),
        ));
    }
    Ok(())
}

fn unix_session_subject(session_id: &str) -> (String, HashMap<String, Value<'static>>) {
    let mut details: HashMap<String, Value<'static>> = HashMap::new();
    details.insert(
        "session-id".to_string(),
        Value::from(session_id.to_string()),
    );
    ("unix-session".to_string(), details)
}

fn parse_identities(raw: &[(String, HashMap<String, OwnedValue>)]) -> Vec<Identity> {
    raw.iter()
        .filter_map(|(kind, details)| {
            if kind != "unix-user" {
                return None;
            }
            let uid = details.get("uid").and_then(|v| u32::try_from(v).ok())?;
            let account = niwoe_sys::account::Account::of(uid);
            let shown = account.as_ref().map(|account| account.shown());
            let username = account.map_or_else(|| format!("uid={uid}"), |account| account.name);
            let shown = shown.unwrap_or_else(|| username.clone());
            Some(Identity {
                uid,
                username,
                shown,
            })
        })
        .collect()
}

/// Spawn the polkit agent on its own OS thread (single-thread tokio
/// runtime, same pattern as niwoe-shell's notifications daemon).
/// Returns the calloop receiver end that the UI loop should drain.
///
/// `session_id` is the polkit subject id from `XDG_SESSION_ID` (logind).
pub fn spawn(
    session_id: String,
    locale: String,
) -> std::io::Result<(cchannel::Sender<DbusEvent>, cchannel::Channel<DbusEvent>)> {
    let (tx, rx) = cchannel::channel::<DbusEvent>();
    let others = tx.clone();
    let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<(), String>>();
    let failure_tx = ready_tx.clone();
    std::thread::Builder::new()
        .name("polkit-dbus".to_string())
        .spawn(move || {
            let rt = match tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                Ok(rt) => rt,
                Err(e) => {
                    let _ = failure_tx.send(Err(e.to_string()));
                    error!(error = %e, "polkit: tokio runtime build failed; agent disabled");
                    return;
                }
            };
            rt.block_on(async move {
                if let Err(e) = run(tx, session_id, locale, ready_tx).await {
                    let _ = failure_tx.send(Err(e.to_string()));
                    error!(error = %e, "polkit: dbus serve failed; agent disabled");
                }
            });
        })?;
    match ready_rx.recv_timeout(Duration::from_secs(10)) {
        Ok(Ok(())) => Ok((others, rx)),
        Ok(Err(error)) => Err(io::Error::other(format!(
            "polkit D-Bus registration failed: {error}"
        ))),
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "polkit D-Bus registration timed out",
        )),
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => Err(io::Error::new(
            io::ErrorKind::BrokenPipe,
            "polkit D-Bus registration thread stopped",
        )),
    }
}

async fn run(
    tx: cchannel::Sender<DbusEvent>,
    session_id: String,
    locale: String,
    ready_tx: std::sync::mpsc::Sender<Result<(), String>>,
) -> zbus::Result<()> {
    let service = AgentService::new(tx);

    // Session bus would not be reachable by polkitd (it lives on the
    // system bus). Instead we serve the agent interface on the SYSTEM
    // bus too — polkit calls us back via the unique bus name it sees
    // during RegisterAuthenticationAgent.
    let conn = zbus::connection::Builder::system()?
        .serve_at(AGENT_OBJECT_PATH, service.clone())?
        .build()
        .await?;

    let result = registration::maintain(&conn, &service, &session_id, &locale, ready_tx).await;
    service.cancel_pending();
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn owned_u32(v: u32) -> OwnedValue {
        OwnedValue::try_from(Value::U32(v)).expect("owned u32")
    }

    #[test]
    fn only_the_current_authority_may_call() {
        assert!(caller_allowed(Some(":1.5"), Some(":1.5")));
        assert!(!caller_allowed(Some(":1.6"), Some(":1.5")));
        assert!(!caller_allowed(None, Some(":1.5")));
        assert!(!caller_allowed(Some(":1.5"), None));
        assert!(!caller_allowed(None, None));
    }

    #[test]
    fn cookies_with_control_characters_are_rejected() {
        assert!(check_cookie("3-a1b2c3-1-4f5e").is_ok());
        assert!(check_cookie("cookie\nPAM_PROMPT").is_err());
        assert!(check_cookie("cookie\r").is_err());
        assert!(check_cookie("a\u{0}b").is_err());
    }

    #[test]
    fn unix_session_subject_carries_session_id() {
        let (kind, details) = unix_session_subject("c2");
        assert_eq!(kind, "unix-session");
        assert_eq!(
            details.get("session-id"),
            Some(&Value::from("c2".to_string()))
        );
    }

    #[test]
    fn parse_identities_keeps_unix_user_and_resolves_name() {
        // Eine uid, die es auf keinem System gibt, faellt auf "uid=N" zurueck.
        let uid = 4_000_000_000u32;
        let mut details = HashMap::new();
        details.insert("uid".to_string(), owned_u32(uid));
        let raw = vec![("unix-user".to_string(), details)];
        let ids = parse_identities(&raw);
        assert_eq!(ids.len(), 1);
        assert_eq!(ids[0].uid, uid);
        assert_eq!(ids[0].username, format!("uid={uid}"));
    }

    #[test]
    fn parse_identities_skips_non_unix_user() {
        let mut details = HashMap::new();
        details.insert("uid".to_string(), owned_u32(1000));
        let raw = vec![("unix-group".to_string(), details)];
        assert!(parse_identities(&raw).is_empty());
    }

    #[test]
    fn parse_identities_skips_entry_without_uid() {
        let raw = vec![("unix-user".to_string(), HashMap::new())];
        assert!(parse_identities(&raw).is_empty());
    }
}
