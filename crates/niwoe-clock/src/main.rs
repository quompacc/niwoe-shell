//! `niwoe-set-clock zone NAME | time SECONDS | network on|off`
//!
//! Started by pkexec (`org.niwoe.clock.set`, an administrator's password).
//! Each request is one of these three with a checked value: a zone that
//! exists in `/usr/share/zoneinfo`, a time from 2025 to 2099, on or off.
//! All paths are fixed, and nothing goes through a shell.

use std::io;
use std::path::Path;
use std::process::{Command, ExitCode};

use niwoe_sys::local_time::{
    is_zone, network_time, on_systemd, LOCALTIME, NETWORK_LINK, NETWORK_SERVICE, SETTABLE, ZONES,
};

#[derive(Debug, PartialEq, Eq)]
enum Request {
    Zone(String),
    /// Seconds since the epoch.
    Time(i64),
    Network(bool),
}

fn parse(args: &[&str]) -> Option<Request> {
    match args {
        ["zone", name] => is_zone(Path::new(ZONES), name).then(|| Request::Zone((*name).into())),
        ["time", secs] => {
            let secs = secs.parse().ok()?;
            SETTABLE.contains(&secs).then_some(Request::Time(secs))
        }
        ["network", "on"] => Some(Request::Network(true)),
        ["network", "off"] => Some(Request::Network(false)),
        _ => None,
    }
}

/// Runs a fixed program and tells whether it went well.
fn run(program: &str, args: &[&str]) -> bool {
    let mut command = Command::new(program);
    command.args(args).env_clear().current_dir("/");
    command.status().is_ok_and(|status| status.success())
}

/// Points `link` at `zone` in one step: there is a zone at every moment.
fn set_zone(link: &Path, zone: &str) -> io::Result<()> {
    let new = link.with_extension("niwoe-new");
    match std::fs::remove_file(&new) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    std::os::unix::fs::symlink(Path::new(ZONES).join(zone), &new)?;
    std::fs::rename(&new, link)
}

fn set_time(secs: i64) -> io::Result<()> {
    if network_time() == Some(true) {
        return Err(io::Error::other("the network sets the time"));
    }
    let time = libc::timespec {
        tv_sec: secs,
        tv_nsec: 0,
    };
    // SAFETY: a valid pointer to a local value.
    if unsafe { libc::clock_settime(libc::CLOCK_REALTIME, &time) } < 0 {
        return Err(io::Error::last_os_error());
    }
    // The clock that runs while the computer is off; some have none.
    if !run("/usr/bin/hwclock", &["--systohc"]) {
        eprintln!("niwoe-set-clock: the hardware clock was not set");
    }
    Ok(())
}

/// Turns the service on or off, now and for every start.
fn set_network(link: &Path, on: bool) -> io::Result<()> {
    let at = link.to_str().unwrap_or(NETWORK_LINK);
    if on {
        if !Path::new(NETWORK_SERVICE).join("run").exists() {
            return Err(io::Error::other("chrony is not installed"));
        }
        if std::fs::symlink_metadata(link).is_err() {
            std::os::unix::fs::symlink(NETWORK_SERVICE, link)?;
        }
        // Only for a supervisor still there from before; a new one starts
        // the service by itself.
        run("/usr/bin/sv", &["up", at]);
        return Ok(());
    }
    match std::fs::read_link(link) {
        Ok(target) if target == Path::new(NETWORK_SERVICE) => {
            // Now, not when the system next looks: a time set by hand must stay.
            run("/usr/bin/sv", &["down", at]);
            std::fs::remove_file(link)
        }
        Ok(_) => Err(io::Error::other("the service is not the system's own")),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

fn main() -> ExitCode {
    let args: Option<Vec<String>> = std::env::args_os()
        .skip(1)
        .map(|arg| arg.into_string().ok())
        .collect();
    let args = args.unwrap_or_default();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let Some(request) = parse(&args) else {
        eprintln!("niwoe-set-clock: zone NAME | time SECONDS | network on|off");
        return ExitCode::from(2);
    };
    // SAFETY: geteuid has no preconditions and cannot fail.
    if unsafe { libc::geteuid() } != 0 {
        eprintln!("niwoe-set-clock: runs through pkexec only");
        return ExitCode::FAILURE;
    }
    let done = match request {
        Request::Zone(zone) => set_zone(Path::new(LOCALTIME), &zone),
        Request::Time(secs) => set_time(secs),
        Request::Network(on) if on_systemd() => {
            let to = if on { "true" } else { "false" };
            if run("/usr/bin/timedatectl", &["set-ntp", to]) {
                Ok(())
            } else {
                Err(io::Error::other("timedatectl did not switch it"))
            }
        }
        Request::Network(on) => set_network(Path::new(NETWORK_LINK), on),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("niwoe-set-clock: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_three_requests_are_taken() {
        assert_eq!(parse(&["network", "on"]), Some(Request::Network(true)));
        assert_eq!(parse(&["network", "off"]), Some(Request::Network(false)));
        let secs = "1798108800";
        assert_eq!(parse(&["time", secs]), Some(Request::Time(1_798_108_800)));
        for bad in [
            &[][..],
            &["network"],
            &["network", "on", "x"],
            &["time", "0"],
            &["time", "99999999999"],
            &["time", "x"],
            &["zone", "../../etc/passwd"],
            &["zone", "/etc/passwd"],
            &["zone", "Europe"],
            &["zone", ""],
        ] {
            assert_eq!(parse(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn a_zone_replaces_the_one_before() {
        let dir = std::env::temp_dir().join(format!("niwoe-clock-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let link = dir.join("localtime");
        for zone in ["Europe/Berlin", "Asia/Tokyo"] {
            set_zone(&link, zone).unwrap();
            assert_eq!(
                std::fs::read_link(&link).unwrap(),
                Path::new(ZONES).join(zone)
            );
        }
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        // Turning off what is not on changes nothing; a service somebody
        // else put there stays.
        let service = dir.join("chronyd");
        assert!(set_network(&service, false).is_ok());
        std::os::unix::fs::symlink("/etc/sv/other", &service).unwrap();
        assert!(set_network(&service, false).is_err());
        assert!(std::fs::symlink_metadata(&service).is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_policy_fits() {
        let policy = include_str!("../../../system/clock/org.niwoe.clock.policy");
        for part in [
            "<action id=\"org.niwoe.clock.set\">",
            "exec.path\">/usr/libexec/niwoe-set-clock</annotate>",
            "<allow_any>no</allow_any>",
            "<allow_inactive>no</allow_inactive>",
            "<allow_active>auth_admin_keep</allow_active>",
        ] {
            assert!(policy.contains(part), "{part}");
        }
    }
}
