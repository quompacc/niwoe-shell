//! Limits for helper programs that read files of strangers.

use std::os::unix::process::CommandExt;
use std::process::Command;

/// `command` may use this many seconds of computing and bytes of memory;
/// it leaves no memory image behind when it dies.
pub fn within(command: &mut Command, seconds: u64, memory: u64) {
    // SAFETY: setrlimit is async-signal-safe and touches no memory of the
    // parent.
    unsafe {
        command.pre_exec(move || {
            for (what, most) in [
                (libc::RLIMIT_CPU, seconds),
                (libc::RLIMIT_AS, memory),
                (libc::RLIMIT_CORE, 0),
            ] {
                let limit = libc::rlimit {
                    rlim_cur: most,
                    rlim_max: most,
                };
                libc::setrlimit(what, &limit);
            }
            Ok(())
        });
    }
}

/// This program itself may take `memory` bytes and leaves no memory image.
/// Programs it starts can still be given more.
pub fn own(memory: u64) {
    for (what, most) in [(libc::RLIMIT_AS, memory), (libc::RLIMIT_CORE, 0)] {
        let mut limit = libc::rlimit {
            rlim_cur: 0,
            rlim_max: 0,
        };
        // SAFETY: a valid place for the answer, then a valid value.
        unsafe {
            if libc::getrlimit(what, &mut limit) == 0 {
                limit.rlim_cur = most.min(limit.rlim_max);
                libc::setrlimit(what, &limit);
            }
        }
    }
}

/// Passwords are in this program's memory: no core dump may write them to
/// the disk, and no other program of the user may read them through ptrace
/// or /proc.
pub fn keep_to_itself() -> std::io::Result<()> {
    let none = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: plain syscalls on this process with valid arguments.
    let kept = unsafe {
        libc::prctl(libc::PR_SET_DUMPABLE, 0, 0, 0, 0) == 0
            && libc::setrlimit(libc::RLIMIT_CORE, &none) == 0
    };
    match kept {
        true => Ok(()),
        false => Err(std::io::Error::last_os_error()),
    }
}

/// What this program was started with, once `no_image` changed it.
static CORE: std::sync::OnceLock<libc::rlimit> = std::sync::OnceLock::new();

/// This program leaves no memory image when it crashes: what was typed or
/// copied would lie on the disk. Programs it starts get `usual_image`.
pub fn no_image() {
    let mut limit = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: a valid place for the answer, then a valid value.
    unsafe {
        if libc::getrlimit(libc::RLIMIT_CORE, &mut limit) == 0 {
            let _ = CORE.set(limit);
            limit.rlim_cur = 0;
            libc::setrlimit(libc::RLIMIT_CORE, &limit);
        }
    }
}

/// `command` may leave one again, as if it was not started from here.
pub fn usual_image(command: &mut Command) {
    let Some(limit) = CORE.get().copied() else {
        return;
    };
    // SAFETY: setrlimit is async-signal-safe and touches no memory of the
    // parent.
    unsafe {
        command.pre_exec(move || {
            libc::setrlimit(libc::RLIMIT_CORE, &limit);
            Ok(())
        });
    }
}

/// What this program was started with, once `many_files` changed it.
static FILES: std::sync::OnceLock<libc::rlimit> = std::sync::OnceLock::new();

/// This program may keep as many files open as it is allowed to. Every
/// program that is connected takes some.
pub fn many_files() {
    let mut limit = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: a valid place for the answer, then a valid value.
    unsafe {
        if libc::getrlimit(libc::RLIMIT_NOFILE, &mut limit) == 0 {
            let _ = FILES.set(limit);
            limit.rlim_cur = limit.rlim_max;
            libc::setrlimit(libc::RLIMIT_NOFILE, &limit);
        }
    }
}

/// `command` starts with the usual number of files again: old programs do
/// not get along with more.
pub fn usual_files(command: &mut Command) {
    let Some(limit) = FILES.get().copied() else {
        return;
    };
    // SAFETY: setrlimit is async-signal-safe and touches no memory of the
    // parent.
    unsafe {
        command.pre_exec(move || {
            libc::setrlimit(libc::RLIMIT_NOFILE, &limit);
            Ok(())
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_program_sees_its_limits() {
        let mut command = Command::new("sh");
        command.args(["-c", "ulimit -t; ulimit -v; ulimit -c"]);
        within(&mut command, 7, 64 << 20);
        let out = command.output().unwrap();
        let said = String::from_utf8(out.stdout).unwrap();
        assert_eq!(said.lines().collect::<Vec<_>>(), ["7", "65536", "0"]);
    }
}
