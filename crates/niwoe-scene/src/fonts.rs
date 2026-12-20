//! The faces of the lock screen and the login: Inter like the shell
//! (`theme.fonts.ui`, found through fontconfig) and Inter Light for the
//! large clock. Both are found and read once at the start, on a thread of
//! their own and within a time limit. Whatever goes wrong there (Inter
//! missing, a broken or huge file, fontconfig not answering), the programs
//! draw on with the built-in Adwaita Sans: a font never stops the lock.

use std::sync::{mpsc, Mutex, OnceLock};
use std::time::Duration;

use niwoe_freetype::Font;
use niwoe_tokens::LockScreen;

/// How long the start waits for the faces at most.
pub const BUDGET: Duration = Duration::from_millis(500);

/// The faces found, not yet in use.
struct Found {
    ui: Option<Vec<u8>>,
    clock: Option<Font>,
}

/// Faces being looked up on their own thread.
pub struct Pending(mpsc::Receiver<Found>);

/// Start looking up the UI face for `ui_pattern` (`"Inter 11"`; the size
/// is ignored) and the clock's face.
pub fn start(ui_pattern: &str) -> Pending {
    let family = family_from_pattern(ui_pattern).to_owned();
    let (tx, rx) = mpsc::channel();
    let spawned = std::thread::Builder::new()
        .name("fonts".into())
        .spawn(move || {
            let found = Found {
                ui: accept_ui(&family),
                clock: accept_clock(LockScreen::DEFAULT.clock_family),
            };
            // The receiver is gone when the start stopped waiting.
            let _ = tx.send(found);
        });
    if let Err(error) = spawned {
        tracing::warn!("no font thread: {error}; built-in face");
    }
    Pending(rx)
}

impl Pending {
    /// Wait up to `budget` for the faces and put them in use; after that
    /// the built-in face stays. A late answer is dropped with the thread.
    pub fn install(self, budget: Duration) -> bool {
        let Ok(found) = self.0.recv_timeout(budget) else {
            tracing::warn!("fonts not found in time; built-in face");
            return false;
        };
        let ui = found.ui.is_some_and(|bytes| niwoe_ui::set_ui_font(&bytes));
        if !ui {
            tracing::info!("UI face: built-in Adwaita Sans");
        }
        if found.clock.is_none() {
            tracing::info!("clock face: the UI face");
        }
        if let Ok(mut clock) = clock_face().lock() {
            *clock = found.clock;
        }
        ui
    }
}

/// Look up and install the faces, waiting at most [`BUDGET`].
pub fn load(ui_pattern: &str) -> bool {
    start(ui_pattern).install(BUDGET)
}

/// "Inter 11" -> "Inter": the trailing size goes.
fn family_from_pattern(pattern: &str) -> &str {
    let trimmed = pattern.trim();
    match trimmed.rsplit_once(' ') {
        Some((family, size)) if size.parse::<f32>().is_ok() => family.trim_end(),
        _ => trimmed,
    }
}

/// The UI face's bytes when the family is installed, opens and has every
/// character the screens write.
fn accept_ui(family: &str) -> Option<Vec<u8>> {
    let bytes = niwoe_freetype::fontconfig::load(family)?;
    niwoe_ui::font_supports_text(&bytes, niwoe_tokens::font::REQUIRED_UI_GLYPHS).then_some(bytes)
}

/// The clock's face when it opens and has the digits and the colon.
fn accept_clock(pattern: &str) -> Option<Font> {
    let font = niwoe_freetype::fontconfig::load(pattern).and_then(Font::from_bytes)?;
    font.has_glyphs("0123456789:").then_some(font)
}

fn clock_face() -> &'static Mutex<Option<Font>> {
    static CLOCK: OnceLock<Mutex<Option<Font>>> = OnceLock::new();
    CLOCK.get_or_init(|| Mutex::new(None))
}

/// Run `f` with the clock's face; `None` when there is none (then the UI
/// face draws the clock).
pub fn with_clock_face<R>(f: impl FnOnce(&mut Font) -> R) -> Option<R> {
    let mut guard = clock_face().lock().ok()?;
    guard.as_mut().map(f)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_size_is_not_part_of_the_family() {
        assert_eq!(family_from_pattern("Inter 11"), "Inter");
        assert_eq!(family_from_pattern("Adwaita Sans 10.5"), "Adwaita Sans");
        assert_eq!(family_from_pattern("Inter Display"), "Inter Display");
        assert_eq!(family_from_pattern(""), "");
    }

    #[test]
    fn a_missing_family_gives_no_face() {
        assert!(accept_ui("NoSuchFamilyNiwoe").is_none());
        assert!(accept_ui("").is_none());
        assert!(accept_clock("NoSuchFamilyNiwoe:weight=light").is_none());
    }

    #[test]
    fn broken_bytes_are_no_face() {
        assert!(!niwoe_ui::font_supports_text(&[0u8; 64], "a"));
        assert!(Font::from_bytes(vec![0u8; 64]).is_none());
    }

    #[test]
    fn no_answer_in_time_keeps_the_built_in_face() {
        let (_tx, rx) = mpsc::channel();
        let started = std::time::Instant::now();
        assert!(!Pending(rx).install(Duration::from_millis(30)));
        assert!(started.elapsed() < Duration::from_secs(2));
    }
}
