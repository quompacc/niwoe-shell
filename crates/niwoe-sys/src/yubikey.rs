//! The YubiKeys whose touch is enough for sudo and for the dialog that asks
//! for rights (docs/yubikey.md): which files say so, read by the settings and
//! the dialog, and how they change, done by root alone (`niwoe-yubikey`).

use std::fs::read_to_string;

use crate::account::storable_full_name;

/// The helper of root.
pub const HELPER: &str = "/usr/bin/niwoe-yubikey";
/// The keys, as `pam_u2f` reads them. Of root: a program of the user must not
/// be able to add one of its own.
pub const KEYS: &str = "/etc/niwoe/yubikeys";
/// What their owners call them: login name, key handle, name.
pub const NAMES: &str = "/etc/niwoe/yubikey-names";
/// The line before ours in a file of PAM.
const MARK: &str = "# niwoe-yubikey";
/// What the keys were enrolled for.
pub const ORIGIN: &str = "pam://niwoe";
/// Keys of one person at most.
pub const MAX: usize = 8;
const MAX_NAME: usize = 32;

/// The line the helper says when the key waits for a touch.
pub const TOUCH: &str = "touch";

/// Why the helper changed nothing, told by how it ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    Failed,
    /// Or refused for a while, after too many wrong ones.
    WrongPassword,
    NotPluggedIn,
    /// Which one is meant?
    Several,
    NotTouched,
    WantsPin,
    /// It is in the list already.
    Known,
    /// `pam-u2f` is not installed.
    NoPrograms,
    TooMany,
}

impl Refusal {
    const ALL: [Refusal; 9] = [
        Refusal::Failed,
        Refusal::WrongPassword,
        Refusal::NotPluggedIn,
        Refusal::Several,
        Refusal::NotTouched,
        Refusal::WantsPin,
        Refusal::Known,
        Refusal::NoPrograms,
        Refusal::TooMany,
    ];

    pub fn code(self) -> u8 {
        let at = Self::ALL.iter().position(|one| *one == self);
        // 2 is that of bad arguments, 126 and 127 are those of pkexec.
        at.map_or(1, |at| at as u8 + 10)
    }

    pub fn of(code: i32) -> Refusal {
        let found = Self::ALL
            .into_iter()
            .find(|one| i32::from(one.code()) == code);
        found.unwrap_or(Refusal::Failed)
    }
}

/// What a touch is enough for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Sudo,
    Rights,
}

impl Place {
    pub const ALL: [Place; 2] = [Place::Sudo, Place::Rights];

    pub fn file(self) -> &'static str {
        match self {
            Place::Sudo => "/etc/pam.d/sudo",
            Place::Rights => "/etc/pam.d/polkit-1",
        }
    }

    /// The word the helper takes.
    pub fn word(self) -> &'static str {
        match self {
            Place::Sudo => "sudo",
            Place::Rights => "rights",
        }
    }

    pub fn is_on(self) -> bool {
        read_to_string(self.file()).is_ok_and(|text| is_on(&text))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stick {
    /// As `pam_u2f` wants it: key handle, public key, kind, options.
    credential: String,
    pub name: String,
}

impl Stick {
    /// `said` is what `pamu2fcfg -n` says: a colon and the credential.
    pub fn new(said: &str, name: &str) -> Option<Stick> {
        let credential = said.trim_end_matches('\n').strip_prefix(':')?;
        sound(credential).then(|| Stick {
            credential: credential.into(),
            name: name.into(),
        })
    }

    /// The key handle, which no other key has.
    pub fn id(&self) -> &str {
        self.credential.split(',').next().unwrap_or_default()
    }
}

/// Nothing in it ends the line or starts another key.
fn sound(credential: &str) -> bool {
    let parts: Vec<&str> = credential.split(',').collect();
    let good = |c: char| c.is_ascii_alphanumeric() || "+/=*_-".contains(c);
    parts.len() == 4
        && parts[..3].iter().all(|part| !part.is_empty())
        && parts.iter().all(|part| part.chars().all(good))
}

/// A name as it is stored: one line without what reorders or hides text.
pub fn name(typed: &str) -> Option<&str> {
    storable_full_name(typed).filter(|name| (1..=MAX_NAME).contains(&name.chars().count()))
}

/// The keys of `user`.
pub fn of(user: &str) -> Vec<Stick> {
    let read = |path| read_to_string(path).unwrap_or_default();
    parse(&read(KEYS), &read(NAMES), user)
}

/// Whether a touch may be enough in the dialog that asks for rights.
pub fn opens_rights(user: &str) -> bool {
    Place::Rights.is_on() && !of(user).is_empty()
}

pub fn parse(keys: &str, names: &str, user: &str) -> Vec<Stick> {
    let own = keys.lines().filter_map(|line| line.split_once(':'));
    let own = own.filter(|(who, _)| *who == user);
    let all = own.flat_map(|(_, keys)| keys.split(':'));
    let all = all.filter(|credential| sound(credential)).enumerate();
    all.map(|(at, credential)| {
        let mut stick = Stick {
            credential: credential.into(),
            name: String::new(),
        };
        let given = names.lines().find_map(|line| {
            let mut parts = line.splitn(3, '\t');
            let fits = parts.next() == Some(user) && parts.next() == Some(stick.id());
            parts.next().filter(|_| fits).and_then(name)
        });
        // Enrolled before keys had names.
        let given = given.map_or_else(|| format!("YubiKey {}", at + 1), str::to_owned);
        stick.name = given;
        stick
    })
    .collect()
}

/// Both files, with `sticks` as the keys of `user`; others stay as they are.
pub fn with_keys(keys: &str, names: &str, user: &str, sticks: &[Stick]) -> (String, String) {
    let others = |text: &str, end: char| -> String {
        let other = |line: &&str| !line.is_empty() && line.split(end).next() != Some(user);
        text.lines()
            .filter(other)
            .flat_map(|line| [line, "\n"])
            .collect()
    };
    let (mut keys, mut names) = (others(keys, ':'), others(names, '\t'));
    if !sticks.is_empty() {
        keys += user;
        for stick in sticks {
            keys.push(':');
            keys += &stick.credential;
            names += &format!("{user}\t{}\t{}\n", stick.id(), stick.name);
        }
        keys.push('\n');
    }
    (keys, names)
}

pub fn is_on(pam: &str) -> bool {
    pam.lines().any(|line| line == MARK)
}

/// The file of PAM without our lines.
pub fn without_line(pam: &str) -> String {
    let mut out = String::with_capacity(pam.len());
    let mut lines = pam.lines().peekable();
    while let Some(line) = lines.next() {
        if line == MARK {
            lines.next_if(|next| next.contains("pam_u2f.so"));
            continue;
        }
        out += line;
        out.push('\n');
    }
    out
}

/// The file of PAM with our line before the first rule that asks for
/// anything; `None` when it has no such rule. Without the key, or when nobody
/// touches it, the rules after it ask for the password as before.
pub fn with_line(pam: &str) -> Option<String> {
    let mut out = String::with_capacity(pam.len() + 256);
    let mut done = false;
    for line in without_line(pam).lines() {
        let rule = line.strip_prefix('-').unwrap_or(line);
        let asks = rule.strip_prefix("auth");
        if !done && asks.is_some_and(|rest| rest.starts_with([' ', '\t'])) {
            out += &format!(
                "{MARK}\nauth sufficient pam_u2f.so authfile={KEYS} origin={ORIGIN} appid={ORIGIN} cue\n"
            );
            done = true;
        }
        out += line;
        out.push('\n');
    }
    done.then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: &str = "aa+/=,bb==,es256,+presence";
    const TWO: &str = "cc,dd,es256,+presence";

    #[test]
    fn keys_and_names_belong_together() {
        let keys = format!("bo:{TWO}\nida:{ONE}:{TWO}\n");
        let names = "bo\tcc\tBos\nida\tcc\tErsatz\nida\tzz\tWeg\n";
        let own = parse(&keys, names, "ida");
        let shown: Vec<_> = own.iter().map(|s| (s.id(), s.name.as_str())).collect();
        // The first has none yet, and the other person's is not taken.
        assert_eq!(shown, [("aa+/=", "YubiKey 1"), ("cc", "Ersatz")]);
        assert!(parse(&keys, names, "id").is_empty());
        assert!(parse("", "", "ida").is_empty());
    }

    #[test]
    fn a_change_leaves_the_others_alone() {
        let keys = format!("bo:{TWO}\nida:{ONE}:{TWO}\n");
        let names = "bo\tcc\tBos\nida\tcc\tErsatz\n";
        let mut own = parse(&keys, names, "ida");
        assert_eq!(
            with_keys(&keys, names, "ida", &own),
            (
                keys.clone(),
                "bo\tcc\tBos\nida\taa+/=\tYubiKey 1\nida\tcc\tErsatz\n".into()
            )
        );
        own.clear();
        let (keys, names) = with_keys(&keys, names, "ida", &own);
        assert_eq!(keys, format!("bo:{TWO}\n"));
        assert_eq!(names, "bo\tcc\tBos\n");
    }

    #[test]
    fn only_a_credential_is_taken() {
        assert_eq!(Stick::new(&format!(":{ONE}\n"), "x").unwrap().id(), "aa+/=");
        for bad in [
            ONE,
            ":",
            ":a,b,c",
            ":a,,es256,",
            ":a,b,es256,+presence\nroot:x,y,es256,",
            ":a,b,es256,+presence:x,y,es256,",
            ":a b,c,es256,",
        ] {
            assert_eq!(Stick::new(bad, "x"), None, "{bad:?}");
        }
    }

    #[test]
    fn every_refusal_has_a_code_of_its_own() {
        for one in Refusal::ALL {
            assert_eq!(Refusal::of(one.code().into()), one);
        }
        assert_eq!(Refusal::of(1), Refusal::Failed);
    }

    #[test]
    fn a_name_is_one_short_line() {
        assert_eq!(name(" Schlüsselbund "), Some("Schlüsselbund"));
        let long = "x".repeat(MAX_NAME + 1);
        for bad in ["", "  ", "a\nb", "a\tb", &long] {
            assert_eq!(name(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn our_line_comes_first_once_and_goes_again() {
        let sudo = "#%PAM-1.0\nauth\t\tinclude\t\tsystem-auth\naccount\tinclude\tsystem-auth\n";
        let on = with_line(sudo).unwrap();
        let lines: Vec<&str> = on.lines().collect();
        assert_eq!(lines[1], MARK);
        assert_eq!(
            lines[2],
            "auth sufficient pam_u2f.so authfile=/etc/niwoe/yubikeys \
             origin=pam://niwoe appid=pam://niwoe cue"
        );
        assert!(lines[3].starts_with("auth\t"));
        assert!(is_on(&on) && !is_on(sudo));
        assert_eq!(with_line(&on).as_deref(), Some(on.as_str()));
        assert_eq!(without_line(&on), sudo);
        // Somebody took only the rule away: the next one is not ours.
        assert_eq!(without_line(&format!("{MARK}\n{sudo}")), sudo);
        assert_eq!(with_line("account include x\n"), None);
        assert_eq!(with_line("authx y\n"), None);
    }
}
