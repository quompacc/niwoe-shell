//! Passwords of accounts, in the keyring the login opens. They go through
//! pipes, never onto a command line, where every program could read them.

use std::io::{Error, ErrorKind, Read, Result, Write};
use std::process::{Child, Command, Stdio};

use zeroize::Zeroizing;

/// The longest that is kept: tokens of the browser login are long too.
const LONGEST: u64 = 8 * 1024;

fn tool(what: &str, more: &[&str], account: &str) -> Result<Child> {
    Command::new("secret-tool")
        .arg(what)
        .args(more)
        .args(["application", "org.niwoe.Mail", "account", account])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
}

fn done(mut child: Child) -> Result<()> {
    match child.wait()?.success() {
        true => Ok(()),
        false => Err(Error::other("the keyring refused")),
    }
}

/// Keep `password` for `account`; one that is there is replaced. `label`
/// is what the keyring calls it.
pub fn keep(account: &str, label: &str, password: &str) -> Result<()> {
    if password.len() as u64 > LONGEST {
        return Err(ErrorKind::InvalidInput.into());
    }
    let mut child = tool("store", &[&format!("--label={label}")], account)?;
    let written = child
        .stdin
        .take()
        .map(|mut to| to.write_all(password.as_bytes()));
    done(child)?;
    written.unwrap_or(Ok(()))
}

/// The password of `account`, if there is one.
pub fn of(account: &str) -> Result<Option<Zeroizing<String>>> {
    let mut child = tool("lookup", &[], account)?;
    // As long as it can get: a buffer that grows leaves copies behind.
    let mut text = Zeroizing::new(String::with_capacity(LONGEST as usize + 1));
    if let Some(from) = child.stdout.take() {
        from.take(LONGEST).read_to_string(&mut text)?;
    }
    child.wait()?;
    Ok(Some(text).filter(|text| !text.is_empty()))
}

pub fn forget(account: &str) -> Result<()> {
    done(tool("clear", &[], account)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// In a session of its own (`tools/mail/keyring.sh`), never in the
    /// user's keyring.
    #[test]
    #[ignore = "needs a keyring of its own: tools/mail/keyring.sh"]
    fn a_password_is_kept_replaced_and_forgotten() {
        assert!(std::env::var_os("NIWOE_TEST_KEYRING").is_some());
        assert_eq!(of("a").unwrap(), None);
        for password in ["erstes", " mit Rand, Ümläut und \"Zeichen\"\n"] {
            keep("a", "Probe", password).unwrap();
            assert_eq!(of("a").unwrap().unwrap().as_str(), password);
        }
        assert_eq!(of("b").unwrap(), None);
        forget("a").unwrap();
        assert_eq!(of("a").unwrap(), None);
    }
}
