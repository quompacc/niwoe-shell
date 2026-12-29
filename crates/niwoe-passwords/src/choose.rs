//! Asking for a file. The portal looks at whoever asks through /proc, and
//! this program closes that to everybody. So another process of the same
//! program asks: it holds no secrets, and gives back a path alone.

use std::ffi::OsString;
use std::io::{Error, Result, Write};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const WORD: &str = "--choose-file";

/// The user chooses a file, or none. Waits for that, so on a thread.
pub fn file(title: &str, start: Option<&Path>) -> Result<Option<PathBuf>> {
    // This very program, also after an update replaced its file.
    let mut command = Command::new("/proc/self/exe");
    command.arg(WORD).arg(title).args(start);
    let done = command
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()?;
    if !done.status.success() {
        return Err(Error::other("no answer from the portal"));
    }
    Ok(answer(done.stdout))
}

fn answer(told: Vec<u8>) -> Option<PathBuf> {
    let path = PathBuf::from(OsString::from_vec(told));
    path.is_absolute().then_some(path)
}

/// In the other process: ask, write the path and end. Returns only if this
/// is not that process.
pub fn if_asked() {
    let mut args = std::env::args_os().skip(1);
    if args.next().is_none_or(|a| a != WORD) {
        return;
    }
    let title = args.next().unwrap_or_default();
    let start = args.next().map(PathBuf::from);
    let picked = niwoe_client::dialog::file(&title.to_string_lossy(), start.as_deref());
    let written = match picked {
        Ok(Some(path)) => std::io::stdout()
            .write_all(path.as_os_str().as_bytes())
            .is_ok(),
        Ok(None) => true,
        Err(_) => false,
    };
    std::process::exit(i32::from(!written));
}

#[cfg(test)]
mod tests {
    use super::answer;

    #[test]
    fn only_a_whole_path_is_an_answer() {
        assert_eq!(answer(Vec::new()), None);
        assert_eq!(answer(b"a.kdbx".to_vec()), None);
        let odd = b"/nas/a b\n\xff.kdbx".to_vec();
        assert!(answer(odd).is_some_and(|p| p.starts_with("/nas")));
    }
}
