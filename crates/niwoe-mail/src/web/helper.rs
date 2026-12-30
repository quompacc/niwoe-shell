//! The program in the sandbox: one mail in, one picture out.

use std::ffi::{c_uint, c_void, CStr, CString};
use std::io::{Read, Write};
use std::ptr::null_mut;

use super::webkit::WebKit;
use super::{screen, MOST_HEIGHT, MOST_INPUT};

/// The part of `WebKitLoadEvent` that says the page is there.
const FINISHED: c_uint = 3;
const NEVER: c_uint = 2;
const WHOLE_DOCUMENT: c_uint = 1;
const TRANSPARENT: c_uint = 2;
/// The world our own lines run in, apart from what the page can touch.
const WORLD: &CStr = c"niwoe";
/// A mail that is wider than the window becomes smaller, down to this.
const SMALLEST: f64 = 0.5;

/// How large the page is and where its links are, in lines.
const MEASURE: &str = "(most => {
    const e = document.documentElement, b = document.body;
    let high = Math.ceil(e.getBoundingClientRect().height), cut = 0;
    high = Math.max(high, b.scrollHeight);
    if (high > most) {
        cut = 1;
        // What the root hides counts for the window; so the body as well.
        e.style.setProperty('overflow', 'hidden', 'important');
        b.style.setProperty('overflow', 'hidden', 'important');
        b.style.setProperty('max-height', (most - 40) + 'px', 'important');
    }
    let wide = e.scrollWidth;
    // What sticks out swallows the edge at the right.
    if (wide > e.clientWidth)
        wide += parseFloat(getComputedStyle(e).paddingRight) || 0;
    const out = [[wide, e.clientWidth, cut].join(' ')];
    for (const a of document.querySelectorAll('a[href]'))
        for (const r of a.getClientRects())
            if (out.length < 20000)
                out.push([a.getAttribute('href').slice(2), r.x, r.y, r.width, r.height].join(' '));
    return out.join('\\n');
})";

struct Work {
    webkit: WebKit,
    zoom: f64,
    width: i32,
    smaller: bool,
    measured: Vec<String>,
}

/// Ends the program. Without a picture the answer is empty.
pub fn run(args: &[String]) -> ! {
    let drawn = start(args);
    std::process::exit(i32::from(drawn.is_none()));
}

/// So many pages of 4 KiB the sandbox may fill: 800 MiB. A small file can
/// be a picture that needs more than the computer has.
const MOST_PAGES: u64 = 200 << 10;

/// Watch what all programs in the sandbox take together. A limit of the
/// system cannot: the engine reserves far more than it uses.
fn watch_memory() -> std::io::Result<()> {
    // Should it come to that, the system ends these first.
    let _ = std::fs::write("/proc/self/oom_score_adj", "1000");
    let own = |entry: std::fs::DirEntry| {
        let statm = std::fs::read_to_string(entry.path().join("statm")).ok()?;
        let mut pages = statm.split(' ').skip(1).map(str::parse::<u64>);
        // What lies in memory, without what is shared.
        Some(pages.next()?.ok()?.saturating_sub(pages.next()?.ok()?))
    };
    let watch = move || loop {
        let all = std::fs::read_dir("/proc").into_iter().flatten().flatten();
        if all.filter_map(own).sum::<u64>() > MOST_PAGES {
            std::process::exit(1);
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    };
    std::thread::Builder::new().spawn(watch).map(drop)
}

fn start(args: &[String]) -> Option<()> {
    watch_memory().ok()?;
    let width: i32 = args.first()?.parse().ok()?;
    let zoom: f64 = args.get(1)?.parse().ok()?;
    let mut html = Vec::new();
    let input = std::io::stdin().lock().take(MOST_INPUT as u64);
    { input }.read_to_end(&mut html).ok()?;
    let html = CString::new(html).ok()?;
    screen::open().ok()?;
    let work = Box::leak(Box::new(Work {
        webkit: WebKit::load()?,
        zoom,
        width,
        smaller: false,
        measured: Vec::new(),
    }));
    let me: *mut Work = work;
    // SAFETY: the calls follow the libraries' documentation, all on this
    // thread. `me` lives as long as the program; only the callbacks below
    // use it, one after the other, from inside `gtk_main`.
    unsafe {
        let w = &(*me).webkit;
        if (w.gtk_init_check)(null_mut(), null_mut()) == 0 {
            return None;
        }
        let view = (w.webkit_web_view_new_with_context)((w.webkit_web_context_new_ephemeral)());
        let settings = (w.webkit_web_view_get_settings)(view);
        // Scripts of the page are thrown away when it is read; ours run.
        (w.webkit_settings_set_enable_javascript_markup)(settings, 0);
        (w.webkit_settings_set_hardware_acceleration_policy)(settings, NEVER);
        (w.webkit_web_view_set_background_color)(view, &[0.0; 4]);
        (w.webkit_web_view_set_zoom_level)(view, zoom);
        let window = (w.gtk_offscreen_window_new)();
        // As low as can be: the page is never higher than it has to be.
        (w.gtk_window_set_default_size)(window, width, 1);
        (w.gtk_container_add)(window, view);
        (w.gtk_widget_show_all)(window);
        let loaded = loaded as unsafe extern "C" fn(*mut c_void, c_uint, *mut c_void);
        let signal = c"load-changed".as_ptr();
        let me = me.cast();
        (w.g_signal_connect_data)(view, signal, loaded as *mut c_void, me, null_mut(), 0);
        let ended = ended as unsafe extern "C" fn(*mut c_void, c_uint, *mut c_void);
        let signal = c"web-process-terminated".as_ptr();
        (w.g_signal_connect_data)(view, signal, ended as *mut c_void, me, null_mut(), 0);
        (w.webkit_web_view_load_html)(view, html.as_ptr(), std::ptr::null());
        (w.gtk_main)();
    }
    None
}

/// The engine broke down over this mail: no use in waiting for it.
unsafe extern "C" fn ended(_: *mut c_void, _: c_uint, _: *mut c_void) {
    std::process::exit(1);
}

unsafe extern "C" fn loaded(view: *mut c_void, event: c_uint, me: *mut c_void) {
    if event == FINISHED {
        measure(view, me);
    }
}

unsafe fn measure(view: *mut c_void, me: *mut c_void) {
    let work = &*me.cast::<Work>();
    let most = (f64::from(MOST_HEIGHT) / work.zoom).floor();
    let Ok(script) = CString::new(format!("{MEASURE}({most})")) else {
        std::process::exit(1);
    };
    (work.webkit.webkit_web_view_evaluate_javascript)(
        view,
        script.as_ptr(),
        -1,
        WORLD.as_ptr(),
        std::ptr::null(),
        null_mut(),
        measured,
        me,
    );
}

unsafe extern "C" fn measured(view: *mut c_void, result: *mut c_void, me: *mut c_void) {
    let work = &mut *me.cast::<Work>();
    let w = &work.webkit;
    let value = (w.webkit_web_view_evaluate_javascript_finish)(view, result, null_mut());
    if value.is_null() {
        std::process::exit(1);
    }
    let text = CStr::from_ptr((w.jsc_value_to_string)(value)).to_string_lossy();
    let mut lines = text.lines().map(str::to_owned);
    let first = lines.next().unwrap_or_default();
    let mut sizes = first.split(' ').map(|v| v.parse::<f64>().unwrap_or(0.0));
    let (needs, has) = (sizes.next().unwrap_or(0.0), sizes.next().unwrap_or(0.0));
    if needs > has + 1.0 && has > 0.0 && !work.smaller {
        work.smaller = true;
        work.zoom *= (has / needs).max(SMALLEST);
        (w.webkit_web_view_set_zoom_level)(view, work.zoom);
        return measure(view, me);
    }
    work.measured = std::iter::once(first).chain(lines).collect();
    (w.webkit_web_view_get_snapshot)(view, WHOLE_DOCUMENT, TRANSPARENT, null_mut(), pictured, me);
}

unsafe extern "C" fn pictured(view: *mut c_void, result: *mut c_void, me: *mut c_void) {
    let work = &*me.cast::<Work>();
    let w = &work.webkit;
    let surface = (w.webkit_web_view_get_snapshot_finish)(view, result, null_mut());
    if surface.is_null() {
        std::process::exit(1);
    }
    (w.cairo_surface_flush)(surface);
    let data = (w.cairo_image_surface_get_data)(surface);
    let has = (w.cairo_image_surface_get_width)(surface).max(0) as usize;
    let high = (w.cairo_image_surface_get_height)(surface).max(0) as usize;
    let stride = (w.cairo_image_surface_get_stride)(surface).max(0) as usize;
    if data.is_null() || has == 0 || high == 0 || stride < has * 4 {
        std::process::exit(1);
    }
    // SAFETY: the surface has `high` rows of `stride` bytes until the end.
    let pixels = std::slice::from_raw_parts(data, stride * high);
    let sent = send(work, pixels, (has, high, stride));
    std::process::exit(i32::from(sent.is_err()));
}

fn send(
    work: &Work,
    pixels: &[u8],
    (has, high, stride): (usize, usize, usize),
) -> std::io::Result<()> {
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    let high = high.min(MOST_HEIGHT as usize);
    let mut lines = work.measured.iter();
    let cut = lines.next().is_some_and(|l| l.ends_with(" 1"));
    writeln!(out, "{} {high} {}", work.width, u8::from(cut))?;
    for line in lines {
        let mut parts = line.split(' ');
        let number = parts.next().unwrap_or_default();
        let place = parts.map(|v| v.parse::<f64>().unwrap_or(0.0) * work.zoom);
        let place: Vec<String> = place.map(|v| format!("{v:.1}")).collect();
        writeln!(out, "{number} {}", place.join(" "))?;
    }
    writeln!(out)?;
    // A picture that is wider than asked for is cut, a narrower one filled.
    let width = work.width.max(0) as usize;
    let gap = vec![0u8; width.saturating_sub(has) * 4];
    for row in pixels.chunks_exact(stride).take(high) {
        out.write_all(&row[..has.min(width) * 4])?;
        out.write_all(&gap)?;
    }
    out.flush()
}
