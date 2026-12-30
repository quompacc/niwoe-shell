//! Talking to the servers. Rules: TLS 1.2 or newer, certificates checked
//! against the system's store with no way around it, a password only after
//! the connection is encrypted, a limit on every wait and on what a server
//! may send. What a server says is looked at, never kept, shown or logged.

pub(crate) mod folders;
pub(crate) mod imap;
pub(crate) mod smtp;
#[cfg(test)]
pub(crate) mod test_server;
pub(crate) mod tls;

use zeroize::Zeroizing;

pub use folders::{Folder, Role};
pub use smtp::{Refusal, Went};

use crate::server::{Kind, Setup};

/// Why it did not work.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// The name or the password.
    Rejected,
    /// The provider wants a password made for programs.
    AppPassword,
    /// IMAP is switched off for the account.
    Off,
    /// No safe connection.
    Unsafe,
    Network,
    Timeout,
    /// An answer that makes no sense, or a refusal.
    Answer,
}

/// Try an account at both servers; nothing is sent or changed. Its folders,
/// or which server went wrong and why. Waits: for a thread.
pub fn try_out(
    setup: &Setup,
    password: &str,
    mut at: impl FnMut(Kind),
) -> Result<Vec<Folder>, (Kind, Trouble)> {
    let password = as_meant(setup, password);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| (Kind::Imap, Trouble::Network))?;
    runtime.block_on(async {
        at(Kind::Imap);
        let folders = imap::folders(&setup.imap, &password).await;
        let folders = folders.map_err(|e| (Kind::Imap, e))?;
        at(Kind::Smtp);
        let sends = smtp::log_in(&setup.smtp, &password).await;
        sends.map_err(|e| (Kind::Smtp, e))?;
        Ok(folders)
    })
}

/// Google shows its passwords for programs in four groups; the spaces are
/// no part of them.
pub fn as_meant(setup: &Setup, password: &str) -> Zeroizing<String> {
    let groups = || password.split_whitespace();
    let four = |g: &str| g.len() == 4 && g.bytes().all(|b| b.is_ascii_lowercase());
    let google = setup.imap.host == "imap.gmail.com";
    let mut meant = Zeroizing::new(String::with_capacity(password.len()));
    if google && groups().count() == 4 && groups().all(four) {
        groups().for_each(|g| meant.push_str(g));
    } else {
        meant.push_str(password);
    }
    meant
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::address::Address;
    use crate::providers::known;

    #[test]
    fn only_googles_groups_are_joined() {
        let at = |a| known(&Address::parse(a).unwrap()).unwrap();
        let meant = |a, password| as_meant(&at(a), password).to_string();
        assert_eq!(
            meant("a@gmail.com", "abcd efgh ijkl mnop"),
            "abcdefghijklmnop"
        );
        assert_eq!(meant("a@gmail.com", "ab cd"), "ab cd");
        assert_eq!(
            meant("a@gmx.de", "abcd efgh ijkl mnop"),
            "abcd efgh ijkl mnop"
        );
    }
}
