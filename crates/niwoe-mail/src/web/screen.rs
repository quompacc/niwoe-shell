//! A Wayland screen that shows nothing, for one program in a sandbox.
//!
//! GTK does not start without a screen, and the real one is not for a
//! process that reads the mail of strangers: it could see the clipboard and
//! more. This one names what GTK asks for, answers when asked whether all
//! has arrived, and ignores the rest. The page is drawn into memory.

use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};

/// Its name in the sandbox's `/tmp`.
pub const NAME: &str = "screen";

const OFFERS: [(&str, u32); 5] = [
    ("wl_compositor", 4),
    ("wl_subcompositor", 1),
    ("wl_shm", 1),
    ("xdg_wm_base", 1),
    ("wl_data_device_manager", 3),
];
const SHM: u32 = 3;

pub fn open() -> std::io::Result<()> {
    let listener = UnixListener::bind(format!("/tmp/{NAME}"))?;
    std::thread::Builder::new().spawn(move || {
        for program in listener.incoming().flatten() {
            let _ = std::thread::Builder::new().spawn(move || serve(program));
        }
    })?;
    Ok(())
}

fn event(out: &mut Vec<u8>, object: u32, code: u16, body: &[u8]) {
    let size = (8 + body.len()) as u32;
    out.extend(object.to_ne_bytes());
    out.extend((size << 16 | u32::from(code)).to_ne_bytes());
    out.extend(body);
}

fn offer(number: u32, name: &str, version: u32) -> Vec<u8> {
    let mut body = number.to_ne_bytes().to_vec();
    body.extend((name.len() as u32 + 1).to_ne_bytes());
    body.extend(name.as_bytes());
    body.push(0);
    body.resize(body.len().next_multiple_of(4), 0);
    body.extend(version.to_ne_bytes());
    body
}

/// Requests in `asked` are answered into `out`; how many bytes were whole
/// requests, `None` for nonsense.
fn answer(asked: &[u8], registries: &mut Vec<u32>, out: &mut Vec<u8>) -> Option<usize> {
    let mut done = 0;
    while let Some(head) = asked.get(done..done + 8) {
        let word = |at: usize| {
            let bytes = asked.get(done + at..done + at + 4)?;
            Some(u32::from_ne_bytes(bytes.try_into().ok()?))
        };
        let object = u32::from_ne_bytes(head[..4].try_into().ok()?);
        let (size, code) = ((word(4)? >> 16) as usize, word(4)? & 0xffff);
        if size < 8 {
            return None;
        }
        if asked.len() < done + size {
            break;
        }
        match (object, code) {
            // Has everything arrived? Yes, and the question is over.
            (1, 0) => {
                let question = word(8)?;
                event(out, question, 0, &1u32.to_ne_bytes());
                event(out, 1, 1, &question.to_ne_bytes());
            }
            // What is there?
            (1, 1) => {
                registries.push(word(8)?);
                for (i, (name, version)) in OFFERS.iter().enumerate() {
                    event(out, word(8)?, 0, &offer(i as u32 + 1, name, *version));
                }
            }
            // Memory for pictures comes in two formats.
            _ if registries.contains(&object) && word(8)? == SHM => {
                let new = word(size - 4)?;
                for format in 0..2u32 {
                    event(out, new, 0, &format.to_ne_bytes());
                }
            }
            _ => {}
        }
        done += size;
    }
    Some(done)
}

fn serve(mut program: UnixStream) {
    let mut asked = Vec::new();
    let mut registries = Vec::new();
    let mut chunk = [0u8; 4096];
    // Files that are sent along are closed by the kernel: nobody takes them.
    while let Ok(n @ 1..) = program.read(&mut chunk) {
        asked.extend_from_slice(&chunk[..n]);
        let mut out = Vec::new();
        let Some(done) = answer(&asked, &mut registries, &mut out) else {
            return;
        };
        asked.drain(..done);
        if program.write_all(&out).is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(object: u32, code: u32, body: &[u32]) -> Vec<u8> {
        let size = 8 + body.len() as u32 * 4;
        let words = [object, size << 16 | code].into_iter();
        words
            .chain(body.iter().copied())
            .flat_map(u32::to_ne_bytes)
            .collect()
    }

    #[test]
    fn it_names_what_it_has_and_answers() {
        let (mut registries, mut out) = (Vec::new(), Vec::new());
        let mut asked = ask(1, 1, &[2]);
        asked.extend(ask(1, 0, &[3]));
        let whole = asked.len();
        // Half of the next one waits for the rest.
        asked.extend(&ask(2, 0, &[3, 7])[..6]);
        assert_eq!(answer(&asked, &mut registries, &mut out), Some(whole));
        assert_eq!(registries, [2]);
        let text = String::from_utf8_lossy(&out);
        assert!(OFFERS.iter().all(|(name, _)| text.contains(name)));
        assert_eq!(out.len() % 4, 0);
        assert!(out.ends_with(&3u32.to_ne_bytes()));
        out.clear();
        let bind = ask(2, 0, &[SHM, 7, 0, 0, 1, 9]);
        assert_eq!(answer(&bind, &mut registries, &mut out), Some(bind.len()));
        assert_eq!(out.len(), 2 * 12);
        assert_eq!(answer(&[0; 8], &mut registries, &mut out), None);
    }
}
