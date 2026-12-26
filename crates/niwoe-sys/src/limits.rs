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
