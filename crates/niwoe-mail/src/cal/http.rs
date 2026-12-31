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

/// These only ask, and change nothing. There is no other here.
#[derive(Clone, Copy)]
pub enum Ask {
    /// About one thing, or also about what is in it.
    Find {
        inside: bool,
    },
    Report,
    /// The picture of a contact.
    Picture,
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
    answer(&String::from_utf8_lossy(&out.stderr), out.stdout)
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

fn answer(said: &str, body: Vec<u8>) -> Result<Answer, Trouble> {
    let (code, to) = said.trim_start().split_once(' ').ok_or(Trouble::Answer)?;
    match code {
        "200" | "207" => Ok(Answer::Here(body)),
        "403" | "404" | "410" => Ok(Answer::Nothing),
        "301" | "302" | "307" | "308" => {
            let to = Url::parse(to.trim()).map_err(|_| Trouble::Answer)?;
            Ok(Answer::Elsewhere(to))
        }
        "401" => Err(Trouble::Rejected),
        _ => Err(Trouble::Answer),
    }
}

/// `None` when a name or password could end its line.
fn settings(login: &Login, url: &Url, ask: Ask, body: &str) -> Option<Zeroizing<String>> {
    let control = |s: &str| s.chars().any(char::is_control);
    // curl takes what comes before the first colon as the name.
    if control(&login.user) || control(&login.password) || login.user.contains(':') {
        return None;
    }
    let (method, depth) = match ask {
        Ask::Find { inside: false } => ("PROPFIND", "0"),
        Ask::Find { inside: true } => ("PROPFIND", "1"),
        Ask::Report => ("REPORT", "1"),
        Ask::Picture => ("GET", ""),
    };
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
    if !matches!(ask, Ask::Picture) {
        line("header", &["Depth: ", depth]);
        line("header", &["Content-Type: application/xml; charset=utf-8"]);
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
    fn answers_are_told_apart() {
        let of = |said: &str| answer(said, b"x".to_vec());
        assert_eq!(of("207 "), Ok(Answer::Here(b"x".to_vec())));
        assert_eq!(of("401 "), Err(Trouble::Rejected));
        assert_eq!(of("404 "), Ok(Answer::Nothing));
        assert_eq!(of("500 "), Err(Trouble::Answer));
        assert!(matches!(
            of("302 https://a.example/b"),
            Ok(Answer::Elsewhere(_))
        ));
        assert_eq!(trouble(Some(60)), Trouble::Unsafe);
        assert_eq!(trouble(Some(6)), Trouble::Network);
    }
}
