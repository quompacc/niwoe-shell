//! The login's look follows the user on the card: the mode (dark or light)
//! and, when the user allowed it, the own wallpaper as the shell left it
//! blurred in `/var/lib/niwoe/appearance` (`niwoe_wallpaper::login_look`).
//! Without them the system's look from `/etc/niwoe/config.toml`, else the
//! dark mode with its own picture.
//!
//! The backgrounds take long to make (a large default picture is decoded
//! and blurred), so a worker thread makes them, together with the style
//! and the wordmarks of the mode. The event loop keeps running meanwhile
//! (keys, the pointer); the old picture stays until the new one is ready
//! and then changes at once. A pipe wakes the loop.

use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::path::Path;
use std::sync::mpsc::{self, Receiver, Sender};

use niwoe_scene::{backdrop, Layout, Style};
use niwoe_tokens::corners;
use niwoe_ui::{scale, Scale};
use niwoe_wallpaper::login_look;
use tiny_skia::Pixmap;

use crate::config::Look;
use crate::picture::Marks;

/// The mode for `uid`: the user's, else the system's.
pub fn theme_for(system: &Look, uid: Option<u32>, store: &Path) -> String {
    uid.and_then(|uid| login_look::read_mode(store, uid))
        .map(|look| look.name())
        .unwrap_or_else(|| system.theme.clone())
}

/// Whether `uid` has square corners: the user's layout, else the system's.
pub fn square_for(system: &Look, uid: Option<u32>, store: &Path) -> bool {
    uid.and_then(|uid| login_look::read_square(store, uid))
        .unwrap_or(system.square)
}

/// One screen to make a background for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    pub name: u32,
    /// Physical pixels.
    pub width: u32,
    pub height: u32,
    pub scale: Scale,
    /// The screen with the card (its shadow is baked in).
    pub primary: bool,
}

/// A screen's finished background.
pub struct Background {
    pub size: Size,
    pub picture: Pixmap,
    /// The glass cover of the card over it.
    pub cover: u8,
    pub marks: Marks,
}

/// What the worker made for one look.
pub struct Ready {
    pub generation: u64,
    pub theme: String,
    /// The corners of the look: square or round.
    pub square: bool,
    pub style: Style,
    pub backgrounds: Vec<Background>,
}

/// Hands jobs to worker threads; only the newest generation counts.
pub struct Worker {
    tx: Sender<Ready>,
    rx: Receiver<Ready>,
    wake_read: OwnedFd,
    wake_write: std::sync::Arc<OwnedFd>,
    /// The generation of the look wanted now.
    pub generation: u64,
    /// The generation and sizes of the job running, if any.
    running: Option<(u64, Vec<Size>)>,
}

impl Worker {
    pub fn new() -> io::Result<Worker> {
        let mut fds = [0; 2];
        // SAFETY: a valid array of two fds.
        if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC | libc::O_NONBLOCK) } != 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: both fds were just opened and are owned here.
        let (wake_read, wake_write) =
            unsafe { (OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1])) };
        let (tx, rx) = mpsc::channel();
        Ok(Worker {
            tx,
            rx,
            wake_read,
            wake_write: std::sync::Arc::new(wake_write),
            generation: 0,
            running: None,
        })
    }

    /// The fd the event loop polls.
    pub fn fd(&self) -> i32 {
        self.wake_read.as_raw_fd()
    }

    /// A new look is wanted (another user): older results are dropped.
    pub fn next_generation(&mut self) {
        self.generation += 1;
    }

    /// Whether a job for the current generation and these sizes runs.
    pub fn running_for(&self, sizes: &[Size]) -> bool {
        self.running
            .as_ref()
            .is_some_and(|(generation, running)| *generation == self.generation && running == sizes)
    }

    /// Make the backgrounds of `uid`'s look for `sizes` on a thread.
    pub fn start(&mut self, system: &Look, uid: Option<u32>, sizes: Vec<Size>) {
        let generation = self.generation;
        self.running = Some((generation, sizes.clone()));
        let system = system.clone();
        let tx = self.tx.clone();
        let wake = std::sync::Arc::clone(&self.wake_write);
        let spawned = std::thread::Builder::new()
            .name("niwoe-greeter-look".into())
            .spawn(move || {
                let square = square_for(&system, uid, Path::new(login_look::STORE));
                let ready = corners::with_square(square, || make(generation, &system, uid, &sizes));
                if tx.send(ready).is_ok() {
                    // SAFETY: an open fd (held by the Arc) and a one-byte
                    // buffer; a full pipe already wakes the loop.
                    unsafe { libc::write(wake.as_raw_fd(), [1u8].as_ptr().cast(), 1) };
                }
            });
        if let Err(error) = spawned {
            tracing::error!(%error, "look worker not started");
            self.running = None;
        }
    }

    /// The newest result of the current generation, after the pipe woke.
    pub fn take(&mut self) -> Option<Ready> {
        let mut drain = [0u8; 64];
        // SAFETY: an open non-blocking fd and a buffer of its length.
        while unsafe { libc::read(self.fd(), drain.as_mut_ptr().cast(), drain.len()) } > 0 {}
        let mut newest = None;
        while let Ok(ready) = self.rx.try_recv() {
            if ready.generation == self.generation {
                newest = Some(ready);
            }
        }
        if newest.is_some() {
            self.running = None;
        }
        newest
    }
}

/// The whole look of `uid` at `sizes`.
fn make(generation: u64, system: &Look, uid: Option<u32>, sizes: &[Size]) -> Ready {
    let store = Path::new(login_look::STORE);
    let theme = theme_for(system, uid, store);
    let style = Style::load(&theme);
    let own = uid.and_then(|uid| login_look::read_picture(store, uid));
    let source = backdrop::Source {
        path: system.wallpaper.clone(),
        mode: system.mode,
        theme_name: theme.clone(),
        ..backdrop::Source::default()
    };
    let backgrounds = sizes
        .iter()
        .filter_map(|&size| {
            let _scale = scale::enter(size.scale);
            let (w, h) = (size.width, size.height);
            let mut picture = match &own {
                Some(small) => backdrop::render_blurred(small, w, h, &style.palette),
                None => backdrop::render(&source, w, h, &style.palette),
            }?;
            let (width, height) = scale::logical_size(w, h);
            let layout = Layout::new(width, height);
            let (x, y, cw, ch) = layout.card;
            let cover = niwoe_tokens::glass_alpha(
                style.palette,
                backdrop::backdrop_in(&picture, x, y, cw, ch),
            );
            if size.primary {
                niwoe_scene::bake_shadow(&mut picture, &layout, &style);
            }
            Some(Background {
                size,
                picture,
                cover,
                marks: Marks::new(&style, h),
            })
        })
        .collect();
    tracing::info!(
        theme,
        own_picture = own.is_some(),
        "login look {} ready",
        sizes
            .iter()
            .map(|s| format!("{}x{}", s.width, s.height))
            .collect::<Vec<_>>()
            .join(", ")
    );
    Ready {
        generation,
        theme,
        square: corners::square(),
        style,
        backgrounds,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use niwoe_config::WallpaperMode;
    use niwoe_wallpaper::login_look::Writer;

    #[test]
    fn the_mode_follows_the_user_on_the_card() {
        let store = std::env::temp_dir().join(format!("niwoe-greeter-look-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&store);
        std::fs::create_dir_all(&store).unwrap();
        let system = Look {
            theme: "dark".into(),
            wallpaper: None,
            mode: WallpaperMode::Fill,
            square: false,
        };
        // SAFETY: getuid cannot fail.
        let me = unsafe { libc::getuid() };
        assert_eq!(theme_for(&system, Some(me), &store), "dark");
        Writer::new(&store)
            .unwrap()
            .mode(niwoe_tokens::Look::LIGHT)
            .unwrap();
        assert_eq!(theme_for(&system, Some(me), &store), "light");
        // Another user on the card: that user's file, or the system's mode.
        assert_eq!(theme_for(&system, Some(me.wrapping_add(1)), &store), "dark");
        assert_eq!(theme_for(&system, None, &store), "dark");
        // The corners go the same way.
        assert!(!square_for(&system, Some(me), &store));
        Writer::new(&store).unwrap().square(true).unwrap();
        assert!(square_for(&system, Some(me), &store));
        assert!(!square_for(&system, Some(me.wrapping_add(1)), &store));
        let _ = std::fs::remove_dir_all(&store);
    }

    #[test]
    fn the_worker_wakes_the_loop_with_the_newest_look_only() {
        let system = Look {
            theme: "dark".into(),
            wallpaper: Some("/nonexistent/picture.png".into()),
            mode: WallpaperMode::Fill,
            square: false,
        };
        let mut worker = Worker::new().unwrap();
        let sizes = vec![Size {
            name: 1,
            width: 64,
            height: 48,
            scale: Scale::ONE,
            primary: true,
        }];
        worker.start(&system, None, sizes.clone());
        assert!(worker.running_for(&sizes));
        // Another user meanwhile: the running result is stale.
        worker.next_generation();
        assert!(!worker.running_for(&sizes));
        worker.start(&system, None, sizes.clone());
        let mut fds = [libc::pollfd {
            fd: worker.fd(),
            events: libc::POLLIN,
            revents: 0,
        }];
        let mut ready = None;
        for _ in 0..50 {
            // SAFETY: a valid pollfd array.
            unsafe { libc::poll(fds.as_mut_ptr(), 1, 200) };
            if let Some(found) = worker.take() {
                ready = Some(found);
                break;
            }
        }
        let ready = ready.expect("the worker answers");
        assert_eq!(ready.generation, worker.generation);
        assert_eq!(ready.backgrounds.len(), 1);
        assert_eq!(ready.backgrounds[0].picture.width(), 64);
    }
}
