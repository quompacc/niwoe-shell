//! `niwoe-set-full-name NAME`: the full name of the calling account.
//!
//! Started by pkexec (`org.niwoe.account.set-full-name`, the caller's own
//! password). Whose name changes is not an argument: it is always the
//! account pkexec names in `PKEXEC_UID`, so nobody can rename another
//! person. The name is checked here again, whatever the caller did, and
//! `usermod` writes it with its own locks. Nothing goes through a shell.

use std::os::unix::process::CommandExt;
use std::process::ExitCode;

use niwoe_sys::account::{storable_full_name, with_full_name, Account};

const USERMOD: &str = "/usr/bin/usermod";
/// Accounts below belong to the system, not to people.
const FIRST_PERSON: u32 = 1000;
/// `nobody` and above.
const FIRST_SPECIAL: u32 = 60_001;

/// The user id pkexec gives, when it is a person's.
fn person(pkexec_uid: &str) -> Option<u32> {
    let uid = pkexec_uid.parse().ok()?;
    (FIRST_PERSON..FIRST_SPECIAL).contains(&uid).then_some(uid)
}

/// The arguments of usermod for `account` and the typed `name`. A login
/// name that usermod would read as an option is refused.
fn arguments(account: &Account, name: &str) -> Option<[String; 3]> {
    if account.name.is_empty() || account.name.starts_with('-') {
        return None;
    }
    let gecos = with_full_name(&account.gecos, storable_full_name(name)?);
    Some(["-c".into(), gecos, account.name.clone()])
}

fn main() -> ExitCode {
    let fail = |text: &str| {
        eprintln!("niwoe-set-full-name: {text}");
        ExitCode::FAILURE
    };
    let mut args = std::env::args_os().skip(1);
    let (Some(name), None) = (args.next(), args.next()) else {
        return fail("one argument: the full name");
    };
    // SAFETY: geteuid has no preconditions and cannot fail.
    if unsafe { libc::geteuid() } != 0 {
        return fail("runs through pkexec only");
    }
    let uid = std::env::var("PKEXEC_UID").ok();
    let Some(account) = uid.as_deref().and_then(person).and_then(Account::of) else {
        return fail("not called by a person's account");
    };
    let Some(arguments) = name.to_str().and_then(|name| arguments(&account, name)) else {
        return fail("this name cannot be stored");
    };
    let error = std::process::Command::new(USERMOD)
        .args(arguments)
        .env_clear()
        .current_dir("/")
        .exec();
    fail(&format!("{USERMOD}: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account(name: &str) -> Account {
        Account {
            name: name.into(),
            uid: 1000,
            gecos: "Alt,Raum 3".into(),
            home: String::new(),
            shell: String::new(),
        }
    }

    #[test]
    fn only_people_are_renamed() {
        assert_eq!(person("1000"), Some(1000));
        for other in ["0", "999", "65534", "60001", "-1", "", "1000 ", "x"] {
            assert_eq!(person(other), None, "{other:?}");
        }
    }

    #[test]
    fn only_the_comment_of_the_caller_changes() {
        let ida = account("ida");
        let want = ["-c", "Ida Falk,Raum 3", "ida"].map(String::from);
        assert_eq!(arguments(&ida, " Ida Falk "), Some(want));
        // An option's look is still only the value of -c.
        assert_eq!(arguments(&ida, "-u0").unwrap()[1], "-u0,Raum 3");
        for bad in ["x:0:0", "a,b", "a\nb"] {
            assert_eq!(arguments(&ida, bad), None, "{bad:?}");
        }
        assert_eq!(arguments(&account("-r"), "Ida"), None);
    }

    /// The policy starts this program and asks for the caller's password.
    #[test]
    fn the_policy_fits() {
        let policy = include_str!("../../../system/account/org.niwoe.account.policy");
        for part in [
            "<action id=\"org.niwoe.account.set-full-name\">",
            "exec.path\">/usr/libexec/niwoe-set-full-name</annotate>",
            "<allow_any>no</allow_any>",
            "<allow_inactive>no</allow_inactive>",
            "<allow_active>auth_self</allow_active>",
        ] {
            assert!(policy.contains(part), "{part}");
        }
    }
}
