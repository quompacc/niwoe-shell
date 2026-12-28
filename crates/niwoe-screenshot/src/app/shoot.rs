//! Taking the photo (file and clipboard) or handing the video to the
//! shell.

use niwoe_i18n::t;
use std::path::PathBuf;
use std::sync::Arc;

use wayland_client::QueueHandle;

use super::dispatch::PNG;
use super::{App, Clip};
use niwoe_ctl::screenshot::{Outcome, Region, Start};
use niwoe_screenshot::save;
use niwoe_screenshot::session::{Kind, Target};

fn start_of(target: Target) -> Start {
    match target {
        Target::Area => Start::Area,
        Target::Screen => Start::Screen,
        Target::Window => Start::Window,
    }
}

/// The name under which the window `id` can be shared. The compositor of
/// NIWOE ends it with the number it has in the window list.
fn shared_name(names: &[String], id: u64) -> Option<&String> {
    let ends = |name: &&String| {
        let number = name.rsplit_once('-').map(|(_, number)| number);
        number.and_then(|n| n.parse().ok()) == Some(id)
    };
    names.iter().find(ends)
}

impl App {
    /// Take what is chosen. A photo goes to the clipboard, and with `keep`
    /// into a file too.
    pub fn shoot(&mut self, keep: bool, qh: &QueueHandle<App>) {
        let Some(session) = self.session.as_ref() else {
            return;
        };
        let Some(rect) = session.chosen_rect() else {
            return;
        };
        let Some(screen) = self.screens.get(self.active) else {
            return;
        };
        let what = start_of(session.target);
        if session.kind == Kind::Share {
            let window = session.windows.chosen();
            let name = match session.target {
                Target::Window => window
                    .and_then(|w| shared_name(&self.shared_names, w.id))
                    .map(|name| format!("Window: {name}")),
                _ => Some(format!("Monitor: {}", screen.connector)),
            };
            if name.is_none() {
                tracing::error!("the compositor offers no such window to share");
            }
            self.outcome = Some(name.map_or(Outcome::Cancelled, Outcome::Shared));
            self.close_surfaces();
            return;
        }
        if session.kind == Kind::Video {
            self.outcome = Some(Outcome::Video {
                what,
                output: screen.connector.clone(),
                region: Region {
                    x: screen.logical.x + rect.x,
                    y: screen.logical.y + rect.y,
                    w: rect.w,
                    h: rect.h,
                },
                audio: session.audio,
            });
            self.close_surfaces();
            return;
        }
        let pointer = session.pointer;
        let crop = screen
            .frozen
            .as_ref()
            .and_then(|f| f.crop(rect.scaled(screen.scale), pointer));
        // The picture is in hand: the tool goes before the slow part.
        self.close_surfaces();
        let Some((w, h, rgba)) = crop else {
            self.outcome = Some(Outcome::Failed(t!("No picture of the screen").into()));
            return;
        };
        let png = match save::encode_png(w, h, &rgba) {
            Ok(png) => png,
            Err(error) => {
                self.outcome = Some(Outcome::Failed(t!(
                    "PNG not created: {error}",
                    error = error
                )));
                return;
            }
        };
        if !keep {
            self.outcome = Some(if self.offer(png, qh) {
                Outcome::Copied {
                    what,
                    width: rect.w,
                    height: rect.h,
                }
            } else {
                Outcome::Failed(t!("The clipboard is not available").into())
            });
            return;
        }
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default();
        let saved = save::photo_path(&save::photo_pattern(), &home)
            .ok_or_else(|| t!("No place to save").to_string())
            .and_then(|path| {
                save::write_new(&path, &png).map_err(|e| format!("{}: {e}", path.display()))
            });
        let path = match saved {
            Ok(path) => path,
            Err(error) => {
                tracing::error!("photo not saved: {error}");
                self.outcome = Some(Outcome::Failed(t!("Not saved: {error}", error = error)));
                return;
            }
        };
        tracing::info!(path = %path.display(), "photo saved");
        let clipboard = self.offer(png, qh);
        self.outcome = Some(Outcome::Photo {
            what,
            width: rect.w,
            height: rect.h,
            clipboard,
            path,
        });
    }

    /// Put the PNG in the clipboard; false without data-control.
    fn offer(&mut self, png: Vec<u8>, qh: &QueueHandle<App>) -> bool {
        let (Some(manager), Some(seat)) = (&self.data_control, &self.seat) else {
            tracing::warn!("no wlr-data-control: the photo is not in the clipboard");
            return false;
        };
        let source = manager.create_data_source(qh, ());
        source.offer(PNG.to_string());
        let device = manager.get_data_device(seat, qh, ());
        device.set_selection(Some(&source));
        self.clip = Some(Clip { png: Arc::new(png) });
        true
    }
}
