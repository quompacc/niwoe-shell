//! One question to a CalDAV server. `curl` asks, as for the pictures of
//! mails: only HTTPS, certificates checked against the system's store.
//! The password goes through a pipe, never onto a command line.

use std::fmt::Write as _;
use std::io::Write as _;
use std::process::{Command, Stdio};

use url::Url;
use zeroize::Zeroizing;

use super::place::may_lead;
use crate::net::Trouble;

/// The most an answer may have.
const MOST_BYTES: usize = 32 * 1024 * 1024;
const SECONDS: &str = "90";
/// So often a server may send us on.
const TURNS: usize = 5;

pub struct Login {
    pub user: String,
    pub password: Zeroizing<String>,
}

#[derive(Clone, Copy)]
pub enum Ask<'a> {
    /// About one thing, or also about what is in it.
    Find {
        inside: bool,
    },
    Report,
    /// The picture of a contact.
    Picture,
    /// Lay something down where nothing is yet.
    New,
    /// Only when it is still this version.
    Over(&'a str),
    Delete(&'a str),
}

/// What became of a change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wrote {
    Done,
    /// It is another version there, or none.
    Elsewhere,
    /// The server does not take it from this user.
    Refused,
}

/// Change something there. Nobody else's change is written over.
pub fn write(login: &Login, url: &Url, ask: Ask, body: &str) -> Result<Wrote, Trouble> {
    let mut at = url.clone();
    for _ in 0..TURNS {
        let (code, to, _) = said(login, &at, ask, body)?;
        match (code, to) {
            (_, Some(to)) if may_lead(&at, &to) => at = to,
            (code, _) => return wrote(code, ask),
        }
    }
    Err(Trouble::Answer)
}

fn wrote(code: u16, ask: Ask) -> Result<Wrote, Trouble> {
    match code {
        200 | 201 | 204 => Ok(Wrote::Done),
        404 | 410 if matches!(ask, Ask::Delete(_)) => Ok(Wrote::Done),
        404 | 410 | 412 => Ok(Wrote::Elsewhere),
        401 => Err(Trouble::Rejected),
        // Too often, or too slow: that is for later.
        408 | 425 | 429 => Err(Trouble::Answer),
        400..=499 | 507 => Ok(Wrote::Refused),
        _ => Err(Trouble::Answer),
    }
}

/// The answer, and where it came from in the end.
pub fn ask(login: &Login, url: &Url, ask: Ask, body: &str) -> Result<(Url, String), Trouble> {
    let mut at = url.clone();
    for _ in 0..TURNS {
        match once(login, &at, ask, body)? {
            Answer::Here(said) => {
                let text = String::from_utf8(said).map_err(|_| Trouble::Answer)?;
                return Ok((at, text));
            }
            Answer::Elsewhere(to) if may_lead(&at, &to) => at = to,
            Answer::Elsewhere(_) | Answer::Nothing => break,
        }
    }
    Err(Trouble::Answer)
}

/// `None` when there is none to be had.
pub fn picture(login: &Login, url: &Url) -> Result<Option<Vec<u8>>, Trouble> {
    let mut at = url.clone();
    for _ in 0..TURNS {
        match once(login, &at, Ask::Picture, "")? {
            Answer::Here(data) => return Ok(Some(data)),
            Answer::Elsewhere(to) if may_lead(&at, &to) => at = to,
            Answer::Elsewhere(_) | Answer::Nothing => break,
        }
    }
    Ok(None)
}

#[derive(Debug, PartialEq, Eq)]
enum Answer {
    Here(Vec<u8>),
    Nothing,
    Elsewhere(Url),
}

fn once(login: &Login, url: &Url, ask: Ask, body: &str) -> Result<Answer, Trouble> {
    let (code, to, body) = said(login, url, ask, body)?;
    answer(code, to, body)
}

/// The number of the answer, where it sends us, and what it says.
type Said = (u16, Option<Url>, Vec<u8>);

fn said(login: &Login, url: &Url, ask: Ask, body: &str) -> Result<Said, Trouble> {
    let settings = settings(login, url, ask, body).ok_or(Trouble::Rejected)?;
    let mut child = Command::new("curl")
        .args([
            "-q",
            "-s",
            "-g",
            "--proto",
            "=https",
            "--tlsv1.2",
            "--noproxy",
            "*",
        ])
        .args(["--connect-timeout", "15", "--max-time", SECONDS])
        .args(["--max-filesize", &MOST_BYTES.to_string()])
        .args(["-w", "%{stderr}%{http_code} %{redirect_url}", "-K", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| Trouble::Network)?;
    let said = child
        .stdin
        .take()
        .map(|mut to| to.write_all(settings.as_bytes()));
    let out = child.wait_with_output().map_err(|_| Trouble::Network)?;
    if !out.status.success() || !matches!(said, Some(Ok(()))) {
        return Err(trouble(out.status.code()));
    }
    if out.stdout.len() > MOST_BYTES {
        return Err(Trouble::Answer);
    }
    let (code, to) = head(&String::from_utf8_lossy(&out.stderr))?;
    Ok((code, to, out.stdout))
}

/// What curl's own number means.
fn trouble(code: Option<i32>) -> Trouble {
    match code {
        Some(28) => Trouble::Timeout,
        Some(35 | 51 | 53..=54 | 58..=60 | 77 | 80 | 82 | 83 | 90 | 91) => Trouble::Unsafe,
        Some(63) => Trouble::Answer,
        _ => Trouble::Network,
    }
}

fn head(said: &str) -> Result<(u16, Option<Url>), Trouble> {
    let (code, to) = said.trim_start().split_once(' ').ok_or(Trouble::Answer)?;
    let code = code.parse().map_err(|_| Trouble::Answer)?;
    let to = match code {
        301 | 302 | 307 | 308 => Some(Url::parse(to.trim()).map_err(|_| Trouble::Answer)?),
        _ => None,
    };
    Ok((code, to))
}

fn answer(code: u16, to: Option<Url>, body: Vec<u8>) -> Result<Answer, Trouble> {
    match (code, to) {
        (_, Some(to)) => Ok(Answer::Elsewhere(to)),
        (200 | 207, _) => Ok(Answer::Here(body)),
        (403 | 404 | 410, _) => Ok(Answer::Nothing),
        (401, _) => Err(Trouble::Rejected),
        _ => Err(Trouble::Answer),
    }
}

/// `None` when a name, a password or a version could end its line.
fn settings(login: &Login, url: &Url, ask: Ask, body: &str) -> Option<Zeroizing<String>> {
    let control = |s: &str| s.chars().any(char::is_control);
    // curl takes what comes before the first colon as the name.
    if control(&login.user) || control(&login.password) || login.user.contains(':') {
        return None;
    }
    let xml = "Content-Type: application/xml; charset=utf-8";
    let text = "Content-Type: text/calendar; charset=utf-8";
    let (method, about, kind) = match ask {
        Ask::Find { inside: false } => ("PROPFIND", ["Depth: ", "0"], Some(xml)),
        Ask::Find { inside: true } => ("PROPFIND", ["Depth: ", "1"], Some(xml)),
        Ask::Report => ("REPORT", ["Depth: ", "1"], Some(xml)),
        Ask::Picture => ("GET", [""; 2], None),
        Ask::New => ("PUT", ["If-None-Match: ", "*"], Some(text)),
        Ask::Over(tag) => ("PUT", ["If-Match: ", tag], Some(text)),
        Ask::Delete(tag) => ("DELETE", ["If-Match: ", tag], None),
    };
    if control(about[1]) {
        return None;
    }
    let room =
        2 * (login.user.len() + login.password.len() + body.len()) + url.as_str().len() + 300;
    let mut out = Zeroizing::new(String::with_capacity(room));
    let mut line = |name: &str, parts: &[&str]| {
        let _ = write!(out, "{name} = \"");
        for c in parts.iter().flat_map(|p| p.chars()) {
            match c {
                '\\' | '"' => out.extend(['\\', c]),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\t' => out.push_str("\\t"),
                c => out.push(c),
            }
        }
        out.push_str("\"\n");
    };
    line("url", &[url.as_str()]);
    line("user", &[&login.user, ":", &login.password]);
    line("request", &[method]);
    line("header", &["User-Agent: NIWOE"]);
    if !about[0].is_empty() {
        line("header", &about);
    }
    if let Some(kind) = kind {
        line("header", &[kind]);
        line("data-raw", &[body]);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(user: &str, password: &str) -> Option<String> {
        let login = Login {
            user: user.into(),
            password: Zeroizing::new(password.into()),
        };
        let url = Url::parse("https://dav.example.org/").unwrap();
        let all = settings(&login, &url, Ask::Report, "<a>\n@b</a>");
        all.map(|s| s.to_string())
    }

    #[test]
    fn no_password_can_be_a_setting_of_its_own() {
        let all = told("erika", "a\"b\\c d#").unwrap();
        assert!(all.contains("user = \"erika:a\\\"b\\\\c d#\"\n"));
        assert!(all.contains("data-raw = \"<a>\\n@b</a>\"\n"));
        assert_eq!(all.lines().count(), 7);
        assert_eq!(told("erika", "a\noutput = \"x\""), None);
        assert_eq!(told("er:ika", "a"), None);
    }

    #[test]
    fn what_is_written_names_the_version_it_is_for() {
        let login = Login {
            user: "erika".into(),
            password: Zeroizing::new("a".into()),
        };
        let url = Url::parse("https://dav.example.org/a.ics").unwrap();
        let told = |ask| settings(&login, &url, ask, "X").map(|s| s.to_string());
        let over = told(Ask::Over("\"v1\"")).unwrap();
        assert!(over.contains("request = \"PUT\"\n"));
        assert!(over.contains("header = \"If-Match: \\\"v1\\\"\"\n"));
        assert!(told(Ask::New).unwrap().contains("If-None-Match: *"));
        let away = told(Ask::Delete("v1")).unwrap();
        assert!(away.contains("DELETE") && !away.contains("data-raw"));
        // A server could have more said with our password.
        assert_eq!(told(Ask::Over("v1\r\nX-Evil: 1")), None);
    }

    #[test]
    fn answers_are_told_apart() {
        let of = |said: &str| {
            let (code, to) = head(said)?;
            answer(code, to, b"x".to_vec())
        };
        assert_eq!(of("207 "), Ok(Answer::Here(b"x".to_vec())));
        assert_eq!(of("401 "), Err(Trouble::Rejected));
        assert_eq!(of("404 "), Ok(Answer::Nothing));
        assert_eq!(of("500 "), Err(Trouble::Answer));
        assert!(matches!(
            of("302 https://a.example/b"),
            Ok(Answer::Elsewhere(_))
        ));
        assert_eq!(wrote(201, Ask::New), Ok(Wrote::Done));
        assert_eq!(wrote(412, Ask::Over("a")), Ok(Wrote::Elsewhere));
        assert_eq!(wrote(404, Ask::Delete("a")), Ok(Wrote::Done));
        assert_eq!(wrote(403, Ask::Delete("a")), Ok(Wrote::Refused));
        assert_eq!(wrote(503, Ask::New), Err(Trouble::Answer));
        assert_eq!(trouble(Some(60)), Trouble::Unsafe);
        assert_eq!(trouble(Some(6)), Trouble::Network);
    }
}
