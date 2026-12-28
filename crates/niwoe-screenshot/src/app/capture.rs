//! The copies of the screens (wlr-screencopy), taken before anything of
//! the tool is shown: one without and one with the pointer per screen.

use std::os::fd::AsFd;

use wayland_client::protocol::wl_shm;
use wayland_client::{Connection, Dispatch, QueueHandle, WEnum};
use wayland_protocols_wlr::screencopy::v1::client::zwlr_screencopy_frame_v1::{
    self, ZwlrScreencopyFrameV1,
};

use super::{App, Shot};
use niwoe_screenshot::frozen::Frozen;
use niwoe_screenshot::geometry::Rect;
use niwoe_screenshot::upright::Turn;

/// Frame user data: the screen's registry name and whether the pointer
/// is drawn in.
pub type FrameData = (u32, bool);

impl App {
    /// Ask for both copies of every screen.
    pub fn start_captures(&mut self, qh: &QueueHandle<App>) {
        let Some(manager) = self.screencopy.clone() else {
            return;
        };
        let copies = [(0, false), (1, true)];
        let copies = &copies[..if self.magnifier.is_some() { 1 } else { 2 }];
        for screen in &mut self.screens {
            for &(slot, pointer) in copies {
                let frame = manager.capture_output(
                    i32::from(pointer),
                    &screen.output,
                    qh,
                    (screen.name, pointer),
                );
                screen.shots[slot] = Some(Shot {
                    frame,
                    format: None,
                    mapping: None,
                    buffer: None,
                    y_invert: false,
                    done: None,
                });
            }
        }
    }

    /// Every copy came back (or failed).
    pub fn captures_done(&self) -> bool {
        self.screens
            .iter()
            .all(|s| s.shots.iter().flatten().all(|shot| shot.done.is_some()))
    }

    /// Make the frozen pictures from the copies; a screen whose plain copy
    /// failed gets none (and no surface).
    pub fn freeze(&mut self) {
        let light = self.light;
        for screen in &mut self.screens {
            let [plain, pointer] = std::mem::take(&mut screen.shots);
            let Some((w, h, plain)) = plain.and_then(|shot| take_pixels(shot, screen.turn)) else {
                tracing::warn!(output = %screen.connector, "no copy of the screen");
                continue;
            };
            let pointer = pointer
                .and_then(|shot| take_pixels(shot, screen.turn))
                .filter(|(pw, ph, _)| (*pw, *ph) == (w, h))
                .map(|(_, _, px)| px);
            screen.frozen = if self.magnifier.is_some() {
                Frozen::plain(&plain, w, h)
            } else {
                Frozen::from_bgra(&plain, pointer.as_deref(), w, h, light)
            };
            if screen.logical.w <= 0 {
                // niri did not tell: one logical pixel per physical one.
                screen.logical = Rect::new(screen.logical.x, screen.logical.y, w as i32, h as i32);
            }
            screen.scale = f64::from(w) / f64::from(screen.logical.w.max(1));
            if let Some(frozen) = &screen.frozen {
                let backdrop =
                    niwoe_scene::backdrop::backdrop_in(&frozen.blurred, 0, 0, w as i32, h as i32);
                screen.cover = niwoe_tokens::glass_alpha(self.style.palette, backdrop);
            }
        }
    }
}

/// The copy's pixels as BGRA rows, as the user sees them, with the stride
/// removed.
fn take_pixels(mut shot: Shot, turn: Turn) -> Option<(u32, u32, Vec<u8>)> {
    if shot.done != Some(true) {
        return None;
    }
    let (_, w, h, stride) = shot.format?;
    let mapping = shot.mapping.as_mut()?;
    let src = mapping.as_mut_slice();
    let row = w as usize * 4;
    let mut out = Vec::with_capacity(row * h as usize);
    for y in 0..h as usize {
        let sy = if shot.y_invert { h as usize - 1 - y } else { y };
        let start = sy * stride as usize;
        out.extend_from_slice(src.get(start..start + row)?);
    }
    if let Some(buffer) = shot.buffer.take() {
        buffer.destroy();
    }
    shot.frame.destroy();
    Some(turn.upright((w, h), out))
}

/// Formats the copy can come in: 32 bits, blue first in memory.
fn usable(format: wl_shm::Format) -> bool {
    matches!(format, wl_shm::Format::Xrgb8888 | wl_shm::Format::Argb8888)
}

impl App {
    fn shot_mut(&mut self, data: &FrameData) -> Option<&mut Shot> {
        let screen = self.screens.iter_mut().find(|s| s.name == data.0)?;
        screen.shots[usize::from(data.1)].as_mut()
    }

    /// Make the buffer for a copy and ask niri to fill it.
    fn copy_into_buffer(&mut self, data: &FrameData, qh: &QueueHandle<App>) {
        let Some(shm) = self.shm.clone() else { return };
        let Some(shot) = self.shot_mut(data) else {
            return;
        };
        if shot.buffer.is_some() {
            return;
        }
        let Some((format, w, h, stride)) = shot.format else {
            shot.done = Some(false);
            return;
        };
        let size = stride as usize * h as usize;
        let Ok((fd, mapping)) = niwoe_sys::shm::create(c"niwoe-screenshot-copy", size) else {
            shot.done = Some(false);
            return;
        };
        let pool = shm.create_pool(fd.as_fd(), size as i32, qh, ());
        let buffer = pool.create_buffer(0, w as i32, h as i32, stride as i32, format, qh, ());
        pool.destroy();
        shot.frame.copy(&buffer);
        shot.mapping = Some(mapping);
        shot.buffer = Some(buffer);
    }
}

impl Dispatch<ZwlrScreencopyFrameV1, FrameData> for App {
    fn event(
        state: &mut Self,
        frame: &ZwlrScreencopyFrameV1,
        event: zwlr_screencopy_frame_v1::Event,
        data: &FrameData,
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        use zwlr_screencopy_frame_v1::Event;
        match event {
            Event::Buffer {
                format: WEnum::Value(format),
                width,
                height,
                stride,
            } => {
                if let Some(shot) = state.shot_mut(data) {
                    if usable(format) && shot.format.is_none() {
                        shot.format = Some((format, width, height, stride));
                    }
                }
                // Version 1 and 2 send no buffer_done: copy right away.
                if frame.version() < 3 {
                    state.copy_into_buffer(data, qh);
                }
            }
            Event::BufferDone => state.copy_into_buffer(data, qh),
            Event::Flags {
                flags: WEnum::Value(flags),
            } => {
                if let Some(shot) = state.shot_mut(data) {
                    shot.y_invert = flags.contains(zwlr_screencopy_frame_v1::Flags::YInvert);
                }
            }
            Event::Ready { .. } => {
                if let Some(shot) = state.shot_mut(data) {
                    shot.done = Some(true);
                }
            }
            Event::Failed => {
                tracing::warn!(output = data.0, pointer = data.1, "screen copy failed");
                if let Some(shot) = state.shot_mut(data) {
                    shot.done = Some(false);
                }
            }
            _ => {}
        }
    }
}

use wayland_client::Proxy as _;
