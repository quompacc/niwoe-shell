//! Drawing a screen into its shm buffer: first the boot picture, then the
//! frames of the move on the compositor's frame callbacks, then the still
//! login picture, drawn again only when something on it changes.

use niwoe_i18n::t;
use std::time::Instant;

use tiny_skia::Pixmap;
use wayland_client::{Connection, QueueHandle};

use super::{AppState, Exit, Screen};
use crate::look::{Ready, Size};
use crate::picture::{self, Content, Marks};
use crate::transition::Moment;
use niwoe_scene::Card;

/// Draw every screen that waits for it.
pub fn render_dirty(state: &mut AppState, conn: &Connection, qh: &QueueHandle<AppState>) {
    // During the move a screen waits for its frame callback. After it, a
    // callback that never comes (an output switched off) must not hold
    // the picture back.
    let moving = state.transition.wants_frame(Instant::now());
    for i in 0..state.screens.len() {
        let screen = &state.screens[i];
        if screen.needs_render && screen.configured && !(moving && screen.frame_pending) {
            render(state, i, conn, qh);
        }
    }
    request_look(state);
}

/// Start the worker when a screen lacks its background or another user's
/// look is wanted, unless it already works on exactly that.
fn request_look(state: &mut AppState) {
    let sizes: Vec<Size> = state
        .screens
        .iter()
        .enumerate()
        .filter(|(_, s)| s.configured && s.width > 0)
        .map(|(i, s)| {
            let (width, height) = s.pixels();
            Size {
                name: s.name,
                width,
                height,
                scale: s.scale(),
                primary: i == 0,
            }
        })
        .collect();
    if sizes.is_empty() {
        return;
    }
    let current = state.shown_generation == state.worker.generation
        && state
            .screens
            .iter()
            .all(|s| !s.configured || s.has_background());
    if current || state.worker.running_for(&sizes) {
        return;
    }
    let uid = state.selected_uid();
    state.worker.start(&state.system_look, uid, sizes);
}

/// Show what the worker made: the mode's style and wordmarks and every
/// screen's background, all at once.
pub fn apply_look(state: &mut AppState, ready: Ready) {
    tracing::info!(theme = ready.theme, "login look shown");
    niwoe_tokens::corners::set_square(ready.square);
    state.style = ready.style;
    state.shown_generation = ready.generation;
    let moving = state.transition.enabled() && state.transition.wants_frame(Instant::now());
    for background in ready.backgrounds {
        let size = background.size;
        let Some(screen) = state
            .screens
            .iter_mut()
            .find(|s| s.name == size.name && s.pixels() == (size.width, size.height))
        else {
            continue;
        };
        if size.primary && moving {
            screen.layer_picture = Pixmap::new(size.width, size.height);
        }
        screen.background = Some(background.picture);
        screen.cover = background.cover;
        screen.marks = Some(background.marks);
    }
    state.mark_all_dirty();
}

fn render(state: &mut AppState, index: usize, conn: &Connection, qh: &QueueHandle<AppState>) {
    let primary = index == 0;
    if !ensure_buffer(state, index, qh) {
        return;
    }
    let _scale = niwoe_ui::scale::enter(state.screens[index].scale());
    // The boot picture first, while the background is being blurred.
    if state.transition.enabled() && !state.screens[index].boot_shown {
        let screen = &mut state.screens[index];
        screen.boot_shown = true;
        let (_, height) = screen.pixels();
        if let Some(picture) = screen.picture.as_mut() {
            let marks = Marks::new(&state.style, height);
            picture::paint_boot(&mut picture.as_mut(), &marks);
            present(screen, None);
            let _ = conn.flush();
        }
    }
    if !state.screens[index].has_background() {
        return;
    }

    let now = Instant::now();
    let moment = state.transition.at(now);
    let wants_frame = state.transition.wants_frame(now);
    let (time, date) = state
        .clock
        .map(|now| (now.time(), now.date()))
        .unwrap_or_default();
    let question = state.flow.question();
    let (line, tone) = state.view.line(state.flow.phase(), state.flow.notice());
    let content = Content {
        time: &time,
        date: &date,
        card: Card {
            user: state.view.shown(),
            subline: if matches!(state.backend, super::Backend::Preview) {
                t!("Preview – no sign-in")
            } else {
                t!("Sign in")
            },
            field: state.view.field_text(question),
            failed: matches!(state.view.status, crate::view::Status::Failed(_)),
            line,
            tone,
        },
        can_switch: state.view.can_switch(),
        layout: &state.layout,
        armed: state.view.armed,
        hover: state.view.hover,
    };
    let generation = state.content_generation;
    let screen = &mut state.screens[index];
    let content = primary.then_some(&content);
    let (Some(bg), Some(marks), Some(picture)) = (
        screen.background.as_ref(),
        screen.marks.as_ref(),
        screen.picture.as_mut(),
    ) else {
        return;
    };
    if moment == Moment::END {
        picture::paint_login(
            &mut picture.as_mut(),
            bg,
            &state.style,
            marks,
            content,
            screen.cover,
        );
        // The move is over: its layer is not needed again.
        screen.layer_picture = None;
    } else {
        if let (Some(content), Some(layer)) = (content, screen.layer_picture.as_mut()) {
            if screen.layer_generation != generation {
                layer.fill(tiny_skia::Color::TRANSPARENT);
                picture::paint_content(&mut layer.as_mut(), &state.style, content, screen.cover);
                screen.layer_generation = generation;
            }
        }
        picture::paint_moment(
            &mut picture.as_mut(),
            bg,
            screen.layer_picture.as_ref(),
            marks,
            moment,
        );
    }
    present(screen, wants_frame.then_some(qh));
}

/// A shm buffer of the screen's size and a picture to draw into.
fn ensure_buffer(state: &mut AppState, index: usize, qh: &QueueHandle<AppState>) -> bool {
    let screen = &mut state.screens[index];
    let (w, h) = screen.pixels();
    let size = w as usize * h as usize * 4;
    if screen.shm.as_ref().map(niwoe_sys::shm::Mapping::len) != Some(size) {
        screen.shm = None;
        if let Some(buffer) = screen.buffer.take() {
            buffer.destroy();
        }
        let Some(shm) = state.shm.as_ref() else {
            return false;
        };
        match niwoe_sys::shm::create_buffer(shm, c"niwoe-greeter-shm", w, h, qh) {
            Ok((mapping, buffer)) => {
                screen.shm = Some(mapping);
                screen.buffer = Some(buffer);
            }
            Err(error) => {
                tracing::error!(%error, "cannot draw the login without shared memory");
                screen.needs_render = false;
                state.exit = Some(Exit::Failed);
                return false;
            }
        }
    }
    if screen.picture.as_ref().map(|p| (p.width(), p.height())) != Some((w, h)) {
        screen.picture = Pixmap::new(w, h);
    }
    screen.picture.is_some()
}

/// Copy the picture into the shm buffer and commit it; with `frame`, ask
/// for a frame callback for the next frame of the move.
fn present(screen: &mut Screen, frame: Option<&QueueHandle<AppState>>) {
    let (Some(picture), Some(dst), Some(buffer)) = (
        screen.picture.as_ref(),
        screen
            .shm
            .as_mut()
            .map(niwoe_sys::shm::Mapping::as_mut_slice),
        screen.buffer.as_ref(),
    ) else {
        return;
    };
    // RGBA → BGRA (wl_shm ARGB8888 is BGRA in memory); the picture is opaque.
    for (out, px) in dst
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(picture.data().as_chunks::<4>().0)
    {
        *out = [px[2], px[1], px[0], px[3]];
    }
    screen.scale.apply(screen.width, screen.height);
    screen.surface.attach(Some(buffer), 0, 0);
    screen
        .surface
        .damage_buffer(0, 0, picture.width() as i32, picture.height() as i32);
    if let Some(qh) = frame {
        screen.surface.frame(qh, screen.name);
        screen.frame_pending = true;
    }
    screen.surface.commit();
    screen.needs_render = false;
}
