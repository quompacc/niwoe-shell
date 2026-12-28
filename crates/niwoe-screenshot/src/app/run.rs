//! The tool's run: copy the screens, show the surfaces, wait for the
//! choice, report it, then keep the picture in the clipboard until
//! something else takes its place. Only Wayland events wake it.

use niwoe_i18n::t;
use wayland_client::{Connection, EventQueue};
use xkbcommon::xkb;

use super::{App, Niri, Pointer};
use niwoe_ctl::screenshot::Outcome;
use niwoe_screenshot::geometry::Rect;
use niwoe_screenshot::paint::Ink;
use niwoe_screenshot::session::Target;

pub struct Options {
    pub start: Target,
    pub video_available: bool,
    /// Magnify instead of taking a picture.
    pub magnify: bool,
    /// Choose something to share instead.
    pub share: bool,
}

/// Run the tool; `report` gets the outcome as soon as it is known (before
/// the clipboard wait).
pub fn run(options: Options, report: &mut dyn FnMut(&Outcome)) -> Result<(), String> {
    let config = niwoe_config::NiwoeConfig::load();
    config.apply();
    let conn = Connection::connect_to_env().map_err(|e| t!("No Wayland: {error}", error = e))?;
    let mut queue: EventQueue<App> = conn.new_event_queue();
    let qh = queue.handle();
    let (style, ui_font) =
        niwoe_scene::Style::load_with_font(&config.general.theme, config.general.access);
    let pending_fonts = niwoe_scene::fonts::start(&ui_font);
    let mut app = App {
        compositor: None,
        shm: None,
        seat: None,
        layer_shell: None,
        screencopy: None,
        data_control: None,
        viewporter: None,
        cursor_shapes: None,
        cursor_device: None,
        wl_pointer: None,
        wl_keyboard: None,
        screens: Vec::new(),
        active: 0,
        session: None,
        magnifier: options.magnify.then(Default::default),
        bar: None,
        hover: None,
        pointer: Pointer::default(),
        xkb_ctx: xkb::Context::new(xkb::CONTEXT_NO_FLAGS),
        xkb_state: None,
        had_keyboard: false,
        keyboard_lost: false,
        ink: Ink::new(&style),
        light: style.light,
        style,
        screen_label: String::new(),
        scratch: Default::default(),
        wanted: options.start,
        video_available: options.video_available,
        share: options.share,
        shared_names: Vec::new(),
        niri: Niri::default(),
        outcome: None,
        clip: None,
        finished: false,
        fatal: None,
    };
    conn.display().get_registry(&qh, ());
    queue.roundtrip(&mut app).map_err(|e| e.to_string())?;
    queue.roundtrip(&mut app).map_err(|e| e.to_string())?;
    if app.compositor.is_none() || app.shm.is_none() || app.layer_shell.is_none() {
        return Err(t!("The compositor lacks wl_compositor, wl_shm or the layer shell").into());
    }
    if app.screencopy.is_none() {
        return Err(t!("The compositor cannot copy the screen (wlr-screencopy)").into());
    }
    if options.magnify && app.viewporter.is_none() {
        return Err(t!("The compositor cannot enlarge pictures (wp_viewporter)").into());
    }
    app.niri = Niri::load();
    place_screens(&mut app);

    app.start_captures(&qh);
    // A screen that goes away meanwhile may never answer.
    while !app.captures_done() && !app.finished {
        queue
            .blocking_dispatch(&mut app)
            .map_err(|e| e.to_string())?;
    }
    if app.finished {
        report(app.outcome.as_ref().unwrap_or(&Outcome::Cancelled));
        return Ok(());
    }
    app.freeze();
    pending_fonts.install(niwoe_scene::fonts::BUDGET);
    let first = focused_screen(&app);
    let Some(first) = first else {
        return Err(t!("No picture of any screen").into());
    };
    if options.magnify {
        app.active = first;
        for screen in &mut app.screens {
            screen.needs_render = true;
        }
    } else {
        app.activate(first);
    }
    app.show_surfaces(&qh);
    niwoe_sys::heap::trim();

    let mut reported = false;
    loop {
        app.render_dirty(&qh);
        if app.finished && !reported {
            reported = true;
            if let Some(error) = app.fatal.take() {
                app.outcome = Some(Outcome::Failed(error));
            }
            report(app.outcome.as_ref().unwrap_or(&Outcome::Cancelled));
            // The pictures are not needed any more.
            for screen in &mut app.screens {
                screen.frozen = None;
            }
            app.session = None;
            niwoe_sys::heap::trim();
        }
        if app.finished && app.clip.is_none() {
            let _ = conn.flush();
            return Ok(());
        }
        queue
            .blocking_dispatch(&mut app)
            .map_err(|e| e.to_string())?;
        if app.keyboard_lost {
            // Between two screens the tool gets it back at once. If not, a
            // lock (or another exclusive overlay) took it: the frozen
            // picture must not wait behind a lock.
            queue.roundtrip(&mut app).map_err(|e| e.to_string())?;
            if std::mem::take(&mut app.keyboard_lost) && !app.finished {
                tracing::info!("keyboard taken away; the tool closes");
                app.cancel();
            }
        }
    }
}

/// Logical place and size of each screen from niri, by connector name.
fn place_screens(app: &mut App) {
    for screen in &mut app.screens {
        let logical = app
            .niri
            .outputs
            .iter()
            .find(|o| o.name == screen.connector)
            .and_then(|o| o.logical);
        if let Some(l) = logical {
            screen.logical = Rect::new(l.x, l.y, l.width as i32, l.height as i32);
        }
    }
}

/// The screen with the keyboard focus, else the first one with a picture.
fn focused_screen(app: &App) -> Option<usize> {
    let has = |i: &usize| app.screens[*i].frozen.is_some();
    app.niri
        .focused
        .as_ref()
        .and_then(|name| app.screens.iter().position(|s| &s.connector == name))
        .filter(has)
        .or_else(|| (0..app.screens.len()).find(has))
}
