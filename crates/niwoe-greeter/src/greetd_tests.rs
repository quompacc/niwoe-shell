use super::*;
use std::io::Cursor;

fn wire(json: &str) -> Vec<u8> {
    let mut out = (json.len() as u32).to_ne_bytes().to_vec();
    out.extend_from_slice(json.as_bytes());
    out
}

fn json_of(bytes: &[u8]) -> serde_json::Value {
    let len = u32::from_ne_bytes(bytes[..4].try_into().unwrap()) as usize;
    assert_eq!(len, bytes.len() - 4);
    serde_json::from_slice(&bytes[4..]).unwrap()
}

#[test]
fn requests_are_tagged_like_greetd_expects() {
    let create = encode(&Request::CreateSession { username: "eduard" });
    assert_eq!(
        json_of(&create),
        serde_json::json!({"type": "create_session", "username": "eduard"})
    );
    let answer = encode(&Request::PostAuthMessageResponse {
        response: Some("geheim \"1\"\n"),
    });
    assert_eq!(
        json_of(&answer),
        serde_json::json!({"type": "post_auth_message_response", "response": "geheim \"1\"\n"})
    );
    let none = encode(&Request::PostAuthMessageResponse { response: None });
    assert_eq!(
        json_of(&none),
        serde_json::json!({"type": "post_auth_message_response", "response": null})
    );
    let cmd = ["niwoe-session".to_string()];
    let env = ["XDG_SESSION_DESKTOP=niwoe".to_string()];
    let start = encode(&Request::StartSession {
        cmd: &cmd,
        env: &env,
    });
    assert_eq!(
        json_of(&start),
        serde_json::json!({"type": "start_session", "cmd": ["niwoe-session"],
            "env": ["XDG_SESSION_DESKTOP=niwoe"]})
    );
    let cancel = encode(&Request::CancelSession);
    assert_eq!(
        json_of(&cancel),
        serde_json::json!({"type": "cancel_session"})
    );
}

#[test]
fn the_worst_password_fits_the_buffer_without_growing() {
    // Control characters are the longest escapes (\u0001).
    let worst: String = std::iter::repeat_n('\u{1}', niwoe_sys::password::CAPACITY).collect();
    let bytes = encode(&Request::PostAuthMessageResponse {
        response: Some(&worst),
    });
    assert!(bytes.len() <= bytes.capacity());
    assert_eq!(json_of(&bytes)["response"], serde_json::json!(worst));
}

#[test]
fn every_reply_kind_is_understood() {
    let mut reader = Reader::default();
    let mut input = Cursor::new(
        [
            wire(r#"{"type":"success"}"#),
            wire(r#"{"type":"auth_message","auth_message_type":"secret","auth_message":"Password: "}"#),
            wire(r#"{"type":"error","error_type":"auth_error","description":"pam_authenticate"}"#),
            wire(r#"{"type":"auth_message","auth_message_type":"info","auth_message":"Hallo"}"#),
        ]
        .concat(),
    );
    assert_eq!(
        reader.read_from(&mut input).unwrap(),
        Some(Response::Success)
    );
    assert_eq!(
        reader.read_from(&mut input).unwrap(),
        Some(Response::AuthMessage {
            auth_message_type: AuthKind::Secret,
            auth_message: "Password: ".into()
        })
    );
    assert_eq!(
        reader.read_from(&mut input).unwrap(),
        Some(Response::Error {
            error_type: ErrorKind::AuthError,
            description: "pam_authenticate".into()
        })
    );
    assert!(matches!(
        reader.read_from(&mut input).unwrap(),
        Some(Response::AuthMessage {
            auth_message_type: AuthKind::Info,
            ..
        })
    ));
    assert!(matches!(
        reader.read_from(&mut input),
        Err(IpcError::Closed)
    ));
}

/// Hands out one byte per read, then "would block".
struct Trickle {
    data: Vec<u8>,
    at: usize,
    ready: bool,
}

impl Read for Trickle {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if !self.ready || self.at == self.data.len() {
            self.ready = true;
            return Err(io::ErrorKind::WouldBlock.into());
        }
        self.ready = false;
        buf[0] = self.data[self.at];
        self.at += 1;
        Ok(1)
    }
}

#[test]
fn a_reply_in_pieces_is_put_together() {
    let mut reader = Reader::default();
    let mut stream = Trickle {
        data: wire(r#"{"type":"success"}"#),
        at: 0,
        ready: true,
    };
    let mut reads = 0;
    let response = loop {
        reads += 1;
        if let Some(response) = reader.read_from(&mut stream).unwrap() {
            break response;
        }
        assert!(reads < 100);
    };
    assert_eq!(response, Response::Success);
}

#[test]
fn an_oversized_reply_is_refused_before_it_is_read() {
    let mut reader = Reader::default();
    let mut head = ((MAX_RESPONSE + 1) as u32).to_ne_bytes().to_vec();
    head.extend_from_slice(b"{");
    let mut input = Cursor::new(head);
    assert!(matches!(
        reader.read_from(&mut input),
        Err(IpcError::TooLarge(len)) if len == MAX_RESPONSE + 1
    ));
}

#[test]
fn a_foreign_reply_is_malformed() {
    let mut reader = Reader::default();
    let mut input = Cursor::new(wire(r#"{"type":"hello"}"#));
    assert!(matches!(
        reader.read_from(&mut input),
        Err(IpcError::Malformed(_))
    ));
}

#[test]
fn a_client_talks_over_a_socket() {
    let (a, mut b) = UnixStream::pair().unwrap();
    let mut client = Client::from_stream(a).unwrap();
    client
        .send(&Request::CreateSession { username: "eduard" })
        .unwrap();
    let mut head = [0u8; 4];
    b.read_exact(&mut head).unwrap();
    let mut body = vec![0u8; u32::from_ne_bytes(head) as usize];
    b.read_exact(&mut body).unwrap();
    assert!(String::from_utf8(body).unwrap().contains("create_session"));
    assert!(client.receive().unwrap().is_none());
    b.write_all(&wire(r#"{"type":"success"}"#)).unwrap();
    assert_eq!(client.receive().unwrap(), Some(Response::Success));
    drop(b);
    assert!(matches!(client.receive(), Err(IpcError::Closed)));
}
