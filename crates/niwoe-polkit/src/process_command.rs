//! The command line of a pkexec request, read from `/proc`.
//!
//! polkit passes no `command_line` detail to the agent for pkexec, only
//! `polkit.caller-pid` and `polkit.subject-pid`. The caller is the process
//! that asked polkitd (pkexec itself); the subject is what is authorised,
//! and pkexec names its parent (`getppid()`, the user's shell) as subject.
//! So the line `pkexec sh -c id` is the caller's `/proc/<pid>/cmdline`. It
//! is used only when that process calls itself `pkexec`: for a D-Bus
//! mechanism (udisksd) the caller's command line would mislead.
//!
//! The text is untrusted display text: it is quoted here and made visible
//! by [`crate::details::sanitize`]. The read is small and synchronous; a
//! process that is gone, belongs to another user or was replaced during the
//! read (pid reuse) gives no line.

use std::collections::HashMap;
use std::io::Read;
use std::path::Path;

/// Bytes read at most from `/proc/<pid>/cmdline`.
const MAX_CMDLINE: u64 = 64 * 1024;

/// `details` with a `command_line` taken from the pkexec caller when polkit
/// sent none.
pub fn with_command_line(mut details: HashMap<String, String>) -> HashMap<String, String> {
    if details
        .get("command_line")
        .is_some_and(|c| !c.trim().is_empty())
    {
        return details;
    }
    let Some(pid) = details
        .get("polkit.caller-pid")
        .and_then(|pid| pid.trim().parse::<u32>().ok())
        .filter(|pid| *pid > 0)
    else {
        return details;
    };
    // Safety: getuid cannot fail.
    let uid = unsafe { libc::getuid() };
    if let Some(line) = pkexec_command(&Path::new("/proc").join(pid.to_string()), uid) {
        details.insert("command_line".to_string(), line);
    }
    details
}

/// The quoted command line of the pkexec process at `dir` (a `/proc/<pid>`
/// directory) whose real user is `uid`.
fn pkexec_command(dir: &Path, uid: u32) -> Option<String> {
    let before = start_time(&std::fs::read_to_string(dir.join("stat")).ok()?)?;
    let mut raw = Vec::new();
    std::fs::File::open(dir.join("cmdline"))
        .ok()?
        .take(MAX_CMDLINE)
        .read_to_end(&mut raw)
        .ok()?;
    if real_uid(&std::fs::read_to_string(dir.join("status")).ok()?)? != uid {
        return None;
    }
    let after = start_time(&std::fs::read_to_string(dir.join("stat")).ok()?)?;
    if before != after {
        return None;
    }
    let argv = split_cmdline(&raw);
    let program = argv.first()?;
    if program.rsplit('/').next() != Some("pkexec") {
        return None;
    }
    Some(join_quoted(&argv))
}

/// Field 22 of `/proc/<pid>/stat`, counted after the parenthesised name
/// (which may itself hold spaces and parentheses).
fn start_time(stat: &str) -> Option<u64> {
    let rest = &stat[stat.rfind(')')? + 1..];
    rest.split_whitespace().nth(19)?.parse().ok()
}

/// The real uid from `/proc/<pid>/status`.
fn real_uid(status: &str) -> Option<u32> {
    status
        .lines()
        .find_map(|line| line.strip_prefix("Uid:"))?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

/// NUL-separated arguments; a missing final NUL (a cut read) is fine.
fn split_cmdline(raw: &[u8]) -> Vec<String> {
    let raw = raw.strip_suffix(&[0]).unwrap_or(raw);
    if raw.is_empty() {
        return Vec::new();
    }
    raw.split(|b| *b == 0)
        .map(|arg| String::from_utf8_lossy(arg).into_owned())
        .collect()
}

/// Arguments joined by spaces, each quoted like a shell would need it, so
/// `a b` and `a` `b` look different.
fn join_quoted(argv: &[String]) -> String {
    let mut out = String::new();
    for (i, arg) in argv.iter().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        let plain = !arg.is_empty()
            && arg
                .chars()
                .all(|c| c.is_alphanumeric() || "_@%+=:,./-".contains(c));
        if plain {
            out.push_str(arg);
        } else {
            out.push('\'');
            out.push_str(&arg.replace('\'', "'\\''"));
            out.push('\'');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn cmdline_splits_at_nul_with_or_without_the_last_one() {
        assert_eq!(
            split_cmdline(b"pkexec\0sh\0-c\0id\0"),
            args(&["pkexec", "sh", "-c", "id"])
        );
        assert_eq!(split_cmdline(b"pkexec\0sh"), args(&["pkexec", "sh"]));
        assert_eq!(split_cmdline(b"a\0\0b\0"), args(&["a", "", "b"]));
        assert!(split_cmdline(b"").is_empty());
    }

    #[test]
    fn arguments_with_spaces_or_quotes_stay_distinguishable() {
        assert_eq!(
            join_quoted(&args(&["pkexec", "sh", "-c", "id"])),
            "pkexec sh -c id"
        );
        assert_eq!(
            join_quoted(&args(&["pkexec", "sh", "-c", "echo a; id"])),
            "pkexec sh -c 'echo a; id'"
        );
        assert_eq!(
            join_quoted(&args(&["pkexec", "it's", ""])),
            "pkexec 'it'\\''s' ''"
        );
    }

    #[test]
    fn start_time_skips_a_name_with_spaces_and_parentheses() {
        let tail = "S 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 424242 20 21";
        assert_eq!(start_time(&format!("77 (pk) x (y) {tail}")), Some(424242));
        assert_eq!(start_time("77 (pk) S 1"), None);
        assert_eq!(start_time("garbage"), None);
    }

    #[test]
    fn real_uid_is_the_first_uid_field() {
        let status = "Name:\tpkexec\nUid:\t1000\t0\t0\t0\nGid:\t1000\n";
        assert_eq!(real_uid(status), Some(1000));
        assert_eq!(real_uid("Name:\tx\n"), None);
    }

    #[test]
    fn only_a_present_pkexec_caller_of_this_user_gives_a_line() {
        let own = Path::new("/proc/self");
        let uid = unsafe { libc::getuid() };
        // The test binary is no pkexec.
        assert_eq!(pkexec_command(own, uid), None);
        assert_eq!(pkexec_command(Path::new("/proc/0"), uid), None);

        let dir = std::env::temp_dir().join(format!("niwoe-pkexec-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let tail = "S 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 99 20 21";
        std::fs::write(dir.join("stat"), format!("5 (pkexec) {tail}")).unwrap();
        std::fs::write(dir.join("status"), format!("Uid:\t{uid}\t0\t0\t0\n")).unwrap();
        std::fs::write(dir.join("cmdline"), b"/usr/bin/pkexec\0sh\0-c\0id\0").unwrap();
        assert_eq!(
            pkexec_command(&dir, uid).as_deref(),
            Some("/usr/bin/pkexec sh -c id")
        );
        assert_eq!(pkexec_command(&dir, uid.wrapping_add(1)), None);
        std::fs::write(dir.join("cmdline"), b"udisksd\0").unwrap();
        assert_eq!(pkexec_command(&dir, uid), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_given_command_line_is_kept_and_a_bad_pid_ignored() {
        let given = HashMap::from([
            ("command_line".to_string(), "ls".to_string()),
            ("polkit.caller-pid".to_string(), "1".to_string()),
        ]);
        assert_eq!(with_command_line(given.clone()), given);
        let bad = HashMap::from([("polkit.caller-pid".to_string(), "x".to_string())]);
        assert_eq!(with_command_line(bad.clone()), bad);
    }
}
