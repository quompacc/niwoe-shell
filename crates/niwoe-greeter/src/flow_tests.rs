//! The flow against a scripted greetd on a socket pair.

use super::*;
use crate::greetd::{Client, IpcError};
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::thread::JoinHandle;

/// One step of the fake greetd: the request type it expects, a check of
/// the whole request, and the reply it sends (`None`: hang up instead).
type Step = (&'static str, fn(&serde_json::Value), Option<&'static str>);

fn any(_: &serde_json::Value) {}

fn read_request(stream: &mut UnixStream) -> Option<serde_json::Value> {
    let mut head = [0u8; 4];
    stream.read_exact(&mut head).ok()?;
    let mut body = vec![0u8; u32::from_ne_bytes(head) as usize];
    stream.read_exact(&mut body).ok()?;
    serde_json::from_slice(&body).ok()
}

fn reply(stream: &mut UnixStream, json: &str) {
    let mut bytes = (json.len() as u32).to_ne_bytes().to_vec();
    bytes.extend_from_slice(json.as_bytes());
    stream.write_all(&bytes).unwrap();
}

fn fake_greetd(script: Vec<Step>) -> (Client, JoinHandle<()>) {
    let (ours, mut theirs) = UnixStream::pair().unwrap();
    let server = std::thread::spawn(move || {
        for (kind, check, answer) in script {
            let request = read_request(&mut theirs).expect("a request");
            assert_eq!(request["type"], kind, "{request}");
            check(&request);
            match answer {
                Some(json) => reply(&mut theirs, json),
                None => return,
            }
        }
    });
    (Client::from_stream(ours).unwrap(), server)
}

/// Wait for greetd's reply and hand it to the flow.
fn next(flow: &mut Flow, client: &mut Client) -> Result<Outcome, IpcError> {
    loop {
        let mut pfd = libc::pollfd {
            fd: client.fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        // SAFETY: one valid pollfd on the stack.
        assert_eq!(
            unsafe { libc::poll(&mut pfd, 1, 5000) },
            1,
            "greetd answers"
        );
        if let Some(response) = client.receive()? {
            return Ok(flow.respond(client, response)?);
        }
    }
}

fn typed(s: &str) -> Zeroizing<String> {
    let mut out = password::new();
    for ch in s.chars() {
        password::push(&mut out, ch);
    }
    out
}

fn flow() -> Flow {
    Flow::new(vec!["niwoe-session".into()], vec![])
}

const SUCCESS: &str = r#"{"type":"success"}"#;
const PASSWORD: &str =
    r#"{"type":"auth_message","auth_message_type":"secret","auth_message":"Password: "}"#;

#[test]
fn the_right_password_starts_the_session() {
    let (mut client, server) = fake_greetd(vec![
        (
            "create_session",
            |r| assert_eq!(r["username"], "eduard"),
            Some(PASSWORD),
        ),
        (
            "post_auth_message_response",
            |r| assert_eq!(r["response"], "geheim"),
            Some(SUCCESS),
        ),
        (
            "start_session",
            |r| assert_eq!(r["cmd"], serde_json::json!(["niwoe-session"])),
            Some(SUCCESS),
        ),
    ]);
    let mut flow = flow();
    let mut field = typed("geheim");
    assert!(flow.submit(&mut client, "eduard", &mut field).unwrap());
    assert!(field.is_empty(), "the field is emptied at once");
    assert_eq!(flow.phase(), Phase::Waiting(Pending::Create));
    assert_eq!(next(&mut flow, &mut client).unwrap(), Outcome::Nothing);
    assert_eq!(next(&mut flow, &mut client).unwrap(), Outcome::Nothing);
    assert_eq!(flow.phase(), Phase::Waiting(Pending::Start));
    assert_eq!(next(&mut flow, &mut client).unwrap(), Outcome::Started);
    assert_eq!(flow.phase(), Phase::Started);
    server.join().unwrap();
}

#[test]
fn a_wrong_password_cancels_and_allows_a_new_try() {
    let denied =
        r#"{"type":"error","error_type":"auth_error","description":"pam_authenticate: AUTH_ERR"}"#;
    let (mut client, server) = fake_greetd(vec![
        ("create_session", any, Some(PASSWORD)),
        ("post_auth_message_response", any, Some(denied)),
        ("cancel_session", any, Some(SUCCESS)),
        ("create_session", any, None),
    ]);
    let mut flow = flow();
    flow.submit(&mut client, "eduard", &mut typed("falsch"))
        .unwrap();
    assert_eq!(next(&mut flow, &mut client).unwrap(), Outcome::Nothing);
    assert_eq!(
        next(&mut flow, &mut client).unwrap(),
        Outcome::Failed(Failure::Denied)
    );
    // Busy while the cancel is out: Enter does nothing.
    assert!(!flow.submit(&mut client, "eduard", &mut typed("x")).unwrap());
    assert_eq!(next(&mut flow, &mut client).unwrap(), Outcome::Nothing);
    assert_eq!(flow.phase(), Phase::Idle);
    assert!(flow
        .submit(&mut client, "eduard", &mut typed("richtig"))
        .unwrap());
    assert_eq!(flow.phase(), Phase::Waiting(Pending::Create));
    server.join().unwrap();
}

#[test]
fn several_questions_are_put_to_the_user() {
    let info = r#"{"type":"auth_message","auth_message_type":"info","auth_message":"Willkommen"}"#;
    let code = r#"{"type":"auth_message","auth_message_type":"visible","auth_message":"Code: "}"#;
    let (mut client, server) = fake_greetd(vec![
        ("create_session", any, Some(info)),
        (
            "post_auth_message_response",
            |r| assert!(r["response"].is_null()),
            Some(PASSWORD),
        ),
        (
            "post_auth_message_response",
            |r| assert_eq!(r["response"], "geheim"),
            Some(code),
        ),
        (
            "post_auth_message_response",
            |r| assert_eq!(r["response"], "123456"),
            Some(SUCCESS),
        ),
        ("start_session", any, Some(SUCCESS)),
    ]);
    let mut flow = flow();
    flow.submit(&mut client, "eduard", &mut typed("geheim"))
        .unwrap();
    assert_eq!(next(&mut flow, &mut client).unwrap(), Outcome::Changed);
    assert_eq!(flow.notice(), Some(("Willkommen", false)));
    assert_eq!(next(&mut flow, &mut client).unwrap(), Outcome::Nothing);
    assert_eq!(next(&mut flow, &mut client).unwrap(), Outcome::Changed);
    assert_eq!(flow.question(), Some((Echo::Visible, "Code:")));
    flow.submit(&mut client, "eduard", &mut typed("123456"))
        .unwrap();
    assert_eq!(next(&mut flow, &mut client).unwrap(), Outcome::Nothing);
    assert_eq!(next(&mut flow, &mut client).unwrap(), Outcome::Started);
    server.join().unwrap();
}

#[test]
fn a_second_hidden_question_is_not_answered_with_the_password() {
    let again =
        r#"{"type":"auth_message","auth_message_type":"secret","auth_message":"Neues Passwort: "}"#;
    let (mut client, server) = fake_greetd(vec![
        ("create_session", any, Some(PASSWORD)),
        ("post_auth_message_response", any, Some(again)),
        ("cancel_session", any, Some(SUCCESS)),
    ]);
    let mut flow = flow();
    flow.submit(&mut client, "eduard", &mut typed("geheim"))
        .unwrap();
    next(&mut flow, &mut client).unwrap();
    assert_eq!(next(&mut flow, &mut client).unwrap(), Outcome::Changed);
    assert_eq!(flow.question(), Some((Echo::Hidden, "Neues Passwort:")));
    // Esc: the half-done session is cancelled.
    flow.cancel(&mut client).unwrap();
    assert_eq!(next(&mut flow, &mut client).unwrap(), Outcome::Nothing);
    assert_eq!(flow.phase(), Phase::Idle);
    server.join().unwrap();
}

#[test]
fn a_refused_start_is_a_failure() {
    let broken = r#"{"type":"error","error_type":"error","description":"exec failed"}"#;
    let (mut client, server) = fake_greetd(vec![
        ("create_session", any, Some(SUCCESS)),
        ("start_session", any, Some(broken)),
        ("cancel_session", any, Some(SUCCESS)),
    ]);
    let mut flow = flow();
    flow.submit(&mut client, "gast", &mut typed("x")).unwrap();
    next(&mut flow, &mut client).unwrap();
    assert_eq!(
        next(&mut flow, &mut client).unwrap(),
        Outcome::Failed(Failure::Refused)
    );
    next(&mut flow, &mut client).unwrap();
    server.join().unwrap();
}

#[test]
fn an_oversized_reply_breaks_the_connection() {
    let (ours, mut theirs) = UnixStream::pair().unwrap();
    let mut client = Client::from_stream(ours).unwrap();
    let mut flow = flow();
    flow.submit(&mut client, "eduard", &mut typed("geheim"))
        .unwrap();
    read_request(&mut theirs).unwrap();
    theirs
        .write_all(&(10 * crate::greetd::MAX_RESPONSE as u32).to_ne_bytes())
        .unwrap();
    assert!(matches!(
        next(&mut flow, &mut client),
        Err(IpcError::TooLarge(_))
    ));
    flow.reset();
    assert_eq!(flow.phase(), Phase::Idle);
}

#[test]
fn a_hung_up_greetd_is_noticed() {
    let (mut client, server) = fake_greetd(vec![("create_session", any, None)]);
    let mut flow = flow();
    flow.submit(&mut client, "eduard", &mut typed("geheim"))
        .unwrap();
    server.join().unwrap();
    assert!(matches!(
        next(&mut flow, &mut client),
        Err(IpcError::Closed)
    ));
}

#[test]
fn nothing_is_sent_without_a_password_or_a_user() {
    let (client, _theirs) = UnixStream::pair().unwrap();
    let mut client = Client::from_stream(client).unwrap();
    let mut flow = flow();
    assert!(!flow
        .submit(&mut client, "eduard", &mut password::new())
        .unwrap());
    assert!(!flow.submit(&mut client, "", &mut typed("x")).unwrap());
    assert_eq!(flow.phase(), Phase::Idle);
}
