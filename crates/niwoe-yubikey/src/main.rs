//! `niwoe-yubikey`: a touch of a YubiKey instead of the password, for sudo
//! and for the dialog that asks for rights (docs/yubikey.md). The login and
//! the lock screen are left alone.
//!
//!   niwoe-yubikey status
//!   sudo niwoe-yubikey add [NAME]          the plugged in key, for the caller
//!   sudo niwoe-yubikey remove ID           one of the caller's keys
//!   sudo niwoe-yubikey switch sudo|rights on|off
//!   sudo niwoe-yubikey off                 as before; forgets all keys
//!
//! The settings start it through pkexec. Whose key it is is never an
//! argument. `add` always wants the password of that person, on its input:
//! if a touch were enough, a program could have a key of its own enrolled at
//! the moment somebody touches theirs for something else. Nothing is stored
//! on the key, and none of its slots is used.

mod change;

use std::io::{IsTerminal, Read, Write};
use std::os::fd::AsRawFd;
use std::process::ExitCode;

use niwoe_sys::account::Account;
use niwoe_sys::fido::{self, Stop, Trouble};
use niwoe_sys::password::{self, Password};
use niwoe_sys::yubikey::{self, Place, Refusal, Stick, MAX, ORIGIN, TOUCH};

/// `assets/pam.d/niwoe-yubikey`: the password, never a touch.
const SERVICE: &str = "niwoe-yubikey";
const DEFAULT_NAME: &str = "YubiKey";

#[derive(Debug, PartialEq, Eq)]
enum Request {
    Status,
    /// A checked name.
    Add(String),
    Remove(String),
    Switch(Place, bool),
    Off,
}

fn parse(args: &[&str]) -> Option<Request> {
    Some(match args {
        [] | ["status"] => Request::Status,
        ["add"] => Request::Add(DEFAULT_NAME.into()),
        ["add", name] => Request::Add(yubikey::name(name)?.into()),
        ["remove", id] => Request::Remove((*id).into()),
        ["switch", place, on] => {
            let place = Place::ALL.into_iter().find(|p| p.word() == *place)?;
            match *on {
                "on" => Request::Switch(place, true),
                "off" => Request::Switch(place, false),
                _ => return None,
            }
        }
        ["off"] => Request::Off,
        _ => return None,
    })
}

/// The person who asks: pkexec and sudo say who started them. Root itself and
/// accounts of the system have no keys here.
fn caller() -> Option<Account> {
    let uid = ["PKEXEC_UID", "SUDO_UID"]
        .into_iter()
        .find_map(|name| std::env::var(name).ok())?;
    let uid: u32 = uid.parse().ok()?;
    let account = Account::of(uid).filter(|_| (1000..60_001).contains(&uid))?;
    // It is the first field of our files, and what PAM is asked for.
    let plain = |c: char| c.is_ascii_alphanumeric() || "._-@".contains(c);
    (account.name.chars().all(plain) && !account.name.starts_with('-')).then_some(account)
}

/// One line of the input; at a terminal nobody sees it.
fn read_password() -> Password {
    let stdin = std::io::stdin();
    let fd = stdin.as_raw_fd();
    // SAFETY: termios is plain data, and the calls get a live local.
    let mut before: libc::termios = unsafe { std::mem::zeroed() };
    let hidden = stdin.is_terminal() && unsafe { libc::tcgetattr(fd, &mut before) } == 0;
    if hidden {
        eprint!("Your password: ");
        let mut quiet = before;
        quiet.c_lflag &= !libc::ECHO;
        // SAFETY: as above.
        unsafe { libc::tcsetattr(fd, libc::TCSAFLUSH, &quiet) };
    }
    let mut bytes = password::new();
    let mut line = Vec::with_capacity(password::CAPACITY);
    let mut one = [0u8];
    let mut input = stdin.lock();
    // Without a buffer that would keep a copy; more than fits is no password.
    while line.len() < password::CAPACITY && matches!(input.read(&mut one), Ok(1)) {
        if one[0] == b'\n' {
            break;
        }
        line.push(one[0]);
    }
    if let Ok(text) = std::str::from_utf8(&line) {
        for c in text.chars() {
            password::push(&mut bytes, c);
        }
    }
    for byte in &mut line {
        // SAFETY: a valid reference; written so that it is not left out.
        unsafe { std::ptr::write_volatile(byte, 0) };
    }
    if hidden {
        eprintln!();
        // SAFETY: as above.
        unsafe { libc::tcsetattr(fd, libc::TCSAFLUSH, &before) };
    }
    bytes
}

fn refusal(trouble: Trouble) -> Refusal {
    match trouble {
        Trouble::NoPrograms => Refusal::NoPrograms,
        Trouble::NotPluggedIn => Refusal::NotPluggedIn,
        Trouble::NotTouched => Refusal::NotTouched,
        Trouble::WantsPin => Refusal::WantsPin,
        _ => Refusal::Failed,
    }
}

/// Whether the plugged in key is one of `sticks`. Needs no touch. Enrolled
/// twice, it would still open everything after one of the two was removed.
fn is_known(device: &str, sticks: &[Stick]) -> bool {
    sticks.iter().any(|stick| {
        // What it signs is not looked at, only whether it can.
        let question = format!("{}=\n{ORIGIN}\n{}\n", "A".repeat(43), stick.id());
        let args = ["-G", "-t", "up=false", device];
        fido::ask("fido2-assert", &args, &question, &Stop::default()).is_ok()
    })
}

fn add(who: &Account, name: &str) -> Result<(), Refusal> {
    // First of all: nobody else learns anything or makes the key blink.
    let password = read_password();
    niwoe_sys::pam::authenticate(SERVICE, &who.name, &password)
        .map_err(|_| Refusal::WrongPassword)?;
    drop(password);
    if !change::module_is_there() {
        return Err(Refusal::NoPrograms);
    }
    let sticks = yubikey::of(&who.name);
    if sticks.len() >= MAX {
        return Err(Refusal::TooMany);
    }
    let stop = Stop::default();
    let devices = fido::plugged_in(&stop).map_err(refusal)?;
    let device = match &devices[..] {
        [] => return Err(Refusal::NotPluggedIn),
        [device] => device,
        _ => return Err(Refusal::Several),
    };
    if is_known(device, &sticks) {
        return Err(Refusal::Known);
    }
    println!("{TOUCH}");
    let _ = std::io::stdout().flush();
    let args = ["-n", "-u", &who.name, "-o", ORIGIN, "-i", ORIGIN];
    let said = fido::ask("pamu2fcfg", &args, "", &stop).map_err(refusal)?;
    let stick = Stick::new(&said, name).ok_or(Refusal::Failed)?;
    change::add(&who.name, stick)
}

fn status() {
    let on = |place: Place| if place.is_on() { "on" } else { "off" };
    println!("sudo: {}", on(Place::Sudo));
    println!("rights: {}", on(Place::Rights));
    for stick in Account::own().iter().flat_map(|who| yubikey::of(&who.name)) {
        println!("{}\t{}", stick.name, stick.id());
    }
}

fn words(refusal: Refusal) -> &'static str {
    match refusal {
        Refusal::Failed => "that did not work",
        Refusal::WrongPassword => "the password was not taken",
        Refusal::NotPluggedIn => "no key is plugged in",
        Refusal::Several => "more than one key is plugged in",
        Refusal::NotTouched => "the key was not touched",
        Refusal::WantsPin => "this key asks for its PIN, that does not work here",
        Refusal::Known => "this key is enrolled already",
        Refusal::NoPrograms => "the package pam-u2f is missing",
        Refusal::TooMany => "there are too many keys",
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let Some(request) = parse(&args) else {
        eprintln!("niwoe-yubikey: status, add [NAME], remove ID, switch sudo|rights on|off, off");
        return ExitCode::from(2);
    };
    if request == Request::Status {
        status();
        return ExitCode::SUCCESS;
    }
    // SAFETY: geteuid has no preconditions and cannot fail.
    if unsafe { libc::geteuid() } != 0 {
        eprintln!("niwoe-yubikey: needs root, start it with sudo");
        return ExitCode::from(2);
    }
    let whose = || {
        let none = "start it with sudo as the person it is for";
        caller().ok_or_else(|| eprintln!("niwoe-yubikey: {none}"))
    };
    let done = match &request {
        Request::Status => Ok(()),
        Request::Switch(place, on) => change::switch(*place, *on),
        Request::Off => change::off(),
        Request::Add(name) => match whose() {
            Ok(who) => add(&who, name),
            Err(()) => return ExitCode::from(2),
        },
        Request::Remove(id) => match whose() {
            Ok(who) => change::remove(&who.name, id),
            Err(()) => return ExitCode::from(2),
        },
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(refusal) => {
            eprintln!("niwoe-yubikey: {}, nothing changed", words(refusal));
            ExitCode::from(refusal.code())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_these_requests_are_taken() {
        let add = |name: &str| Some(Request::Add(name.into()));
        assert_eq!(parse(&["add"]), add("YubiKey"));
        assert_eq!(parse(&["add", " Büro "]), add("Büro"));
        let switched = Request::Switch(Place::Rights, false);
        assert_eq!(parse(&["switch", "rights", "off"]), Some(switched));
        for bad in [
            &["add", "a\nb"][..],
            &["add", ""],
            &["add", "a", "b"],
            &["switch", "/etc/pam.d/su", "on"],
            &["switch", "sudo", "yes"],
            &["remove"],
            &["--help"],
        ] {
            assert_eq!(parse(bad), None, "{bad:?}");
        }
    }

    /// What each request asks for, and that no other gets root without an
    /// administrator (pkexec's own rule).
    #[test]
    fn the_policy_fits() {
        let policy = include_str!("../../../system/yubikey/org.niwoe.yubikey.policy");
        let actions: Vec<&str> = policy.split("<action id=").skip(1).collect();
        assert_eq!(actions.len(), 3);
        for (action, (word, asks)) in actions.iter().zip([
            // It asks for the password itself, so that a touch is not enough.
            ("add", "yes"),
            ("remove", "auth_self"),
            ("switch", "auth_admin"),
        ]) {
            for part in [
                format!("\"org.niwoe.yubikey.{word}\">"),
                format!("exec.path\">{}</annotate>", yubikey::HELPER),
                format!("exec.argv1\">{word}</annotate>"),
                format!("<allow_active>{asks}</allow_active>"),
                "<allow_any>no</allow_any>".into(),
                "<allow_inactive>no</allow_inactive>".into(),
            ] {
                assert!(action.contains(&part), "{word}: {part}");
            }
        }
    }

    /// The password is asked for by rules that know no key.
    #[test]
    fn a_touch_never_enrols() {
        let pam = include_str!("../../../assets/pam.d/niwoe-yubikey");
        let rules: Vec<&str> = pam
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .collect();
        assert_eq!(rules, ["auth include system-auth"]);
    }
}
