//! niwoe-player – NIWOE's player for films and music: mpv with our
//! controls. `niwoe-player [FILE|ADDRESS]...` becomes mpv; what the user set
//! in `~/.config/mpv` holds as far as it is not the window or the controls.
//! mpv started by itself stays as it is. Docs: `docs/medienspieler.md`.

use std::ffi::OsString;
use std::os::fd::AsFd;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::Command;

use niwoe_i18n::t;
use niwoe_scene::window::Buttons;
use niwoe_scene::Style;
use niwoe_sys::inotify::{self, Followed};
use niwoe_tokens::{FileDialog, Viewer, WindowBar};

const APP_ID: &str = "org.niwoe.Player";
const CONTROLS: &str = "/usr/share/niwoe/player/niwoe.lua";
/// Media keys and the shell see the player through this one.
const MPRIS: &str = "/usr/lib/mpv-mpris/mpris.so";

fn main() {
    let mut asked = std::env::args().skip(1);
    if asked.next().as_deref() == Some("--other-colors") {
        match other_colors(&asked.next().unwrap_or_default()) {
            Some(colors) => print!("{colors}"),
            None => std::process::exit(1),
        }
        return;
    }
    let config = niwoe_config::NiwoeConfig::load();
    config.apply();
    let general = &config.general;
    let (style, font) = Style::load_with_font(&general.theme, general.access);
    let controls = std::env::var("NIWOE_PLAYER_LUA").unwrap_or_else(|_| CONTROLS.into());
    // mpv loads what lies in its own folders by itself; twice would be two
    // players on the bus.
    let mpris = Path::new(MPRIS).exists() && !loads_mpris();
    let files: Vec<OsString> = std::env::args_os().skip(1).filter(|a| a != "--").collect();
    let alone = needs_no_net(&files) && can_be_alone();
    let mut command = Command::new(if alone { "bwrap" } else { "mpv" });
    if alone {
        command.args(ALONE).arg("mpv");
    }
    let error = command
        .args(arguments(
            &style,
            family(&font),
            &controls,
            niwoe_client::probe::buttons(),
        ))
        .args(virtual_graphics(Path::new("/sys/class/drm")).then_some("--vo=gpu"))
        .args(mpris.then(|| format!("--script={MPRIS}")))
        .arg("--")
        .args(files)
        .exec();
    eprintln!("niwoe-player: mpv: {error}");
    std::process::exit(1);
}

/// Everything as it is, but without the net. The film outlives the program
/// that started it, such as the mail it came with.
const ALONE: [&str; 5] = ["--dev-bind", "/", "/", "--unshare-net", "--"];

/// Whether only files are played. What is called "song.mp3" may be a list
/// of addresses; mpv would call them, and the sender of a mail would know
/// who listens when. A list that says it is one may: radio works like that.
fn needs_no_net(files: &[OsString]) -> bool {
    let is_file = |file: &OsString| {
        // Programs hand files over as addresses too
        let named = file.to_str().and_then(niwoe_mime::uri::to_path);
        let path = named.as_deref().unwrap_or(Path::new(file));
        let kind = path.extension().and_then(|e| e.to_str());
        let list =
            kind.is_some_and(|kind| LISTS.iter().any(|list| kind.eq_ignore_ascii_case(list)));
        !list && path.exists()
    };
    !files.is_empty() && files.iter().all(is_file)
}

const LISTS: [&str; 14] = [
    "m3u", "m3u8", "pls", "xspf", "cue", "sdp", "smil", "smi", "asx", "wax", "wvx", "ram", "strm",
    "mpd",
];

/// Whether this system lets it be shut off.
fn can_be_alone() -> bool {
    let tried = Command::new("bwrap").args(ALONE).arg("true").status();
    tried.is_ok_and(|status| status.success())
}

fn loads_mpris() -> bool {
    let own = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| Path::new(&home).join(".config")))
        .map(|dir| dir.join("mpv/scripts/mpris.so"));
    Path::new("/etc/mpv/scripts/mpris.so").exists() || own.is_some_and(|file| file.exists())
}

/// Whether a virtual machine's graphics (virtio) draw. With them mpv's newer
/// output leaves one file open per picture and hangs at the limit of 1024,
/// after less than a minute (mpv 0.42, Mesa 26.2). Real graphics keep it.
fn virtual_graphics(drm: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(drm) else {
        return false;
    };
    let mut drivers = entries
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("renderD"))
        .filter_map(|e| std::fs::read_link(e.path().join("device/driver")).ok())
        .peekable();
    drivers.peek().is_some()
        && drivers.all(|d| {
            d.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with("virtio"))
        })
}

/// `Inter 11` without the size.
fn family(font: &str) -> &str {
    let font = font.trim();
    match font.rsplit_once(' ') {
        Some((name, size)) if size.parse::<f32>().is_ok() => name.trim(),
        _ => font,
    }
}

fn colors(style: &Style) -> [(&'static str, String); 11] {
    let p = style.palette;
    [
        ("surface", WindowBar::ground(p)),
        ("frame", style.frame),
        ("text", p.text),
        ("dim", p.text_dim),
        ("accent", p.accent),
        ("hover", FileDialog::fill(p)),
        ("pressed", FileDialog::selected(p)),
        // As in every window of ours.
        ("disc", WindowBar::disc_fill(p, false, false)),
        ("disc_hover", WindowBar::disc_fill(p, true, false)),
        ("disc_pressed", WindowBar::disc_fill(p, true, true)),
        ("ground", WindowBar::ground(p)),
    ]
    .map(|(name, c)| {
        let c = format!("{:02x}{:02x}{:02x}{:02x}", c.r, c.g, c.b, c.a);
        (name, c)
    })
}

/// The colours, as soon as they are not `known` any more: the script waits
/// for them and mpv takes them on while it plays.
fn other_colors(known: &str) -> Option<String> {
    let followed = Followed::new(Some(&niwoe_config::config_directory())).ok()?;
    let events = followed.events().ok()?;
    loop {
        let general = niwoe_config::NiwoeConfig::load().general;
        let (style, _) = Style::load_with_font(&general.theme, general.access);
        let all = colors(&style);
        if joined(&all) != known {
            return Some(all.map(|(name, c)| format!("{name}={c}\n")).concat());
        }
        if !followed.wait() {
            return None;
        }
        inotify::each(events.as_fd(), |_| {});
    }
}

/// All in one word.
fn joined(colors: &[(&str, String)]) -> String {
    colors.iter().map(|(_, c)| c.as_str()).collect()
}

fn arguments(style: &Style, font: &str, controls: &str, window: Buttons) -> Vec<String> {
    let v = Viewer::DEFAULT;
    let share = (v.screen_share * 100.0).round();
    let mut all: Vec<String> = [
        "--player-operation-mode=pseudo-gui",
        // Our controls take the place of mpv's.
        "--osc=no",
        "--osd-bar=no",
        "--border=no",
        "--keepaspect-window=yes",
        "--title=${?media-title:${media-title}}${!media-title:NIWOE}",
        // The graphics chip decodes where it is known to do so well.
        "--hwdec=auto-safe",
        // The files beside it: the next episode, the rest of the album.
        "--autocreate-playlist=same",
        "--keep-open=always",
        // Those beside the film are there, but shown only when wanted.
        "--sub-auto=fuzzy",
        "--sid=no",
        "--save-position-on-quit=yes",
        "--watch-later-options=start,aid,sid",
    ]
    .map(String::from)
    .to_vec();
    all.push(format!("--wayland-app-id={APP_ID}"));
    all.push(format!("--autofit-larger={share}%x{share}%"));
    all.push(format!(
        "--autofit-smaller={}x{}",
        v.min_width, v.min_height
    ));
    all.push(format!("--osd-font={font}"));
    all.push(format!("--script={controls}"));
    let colors = colors(style);
    let texts = [
        ("t_audio", t!("AUDIO")),
        ("t_subtitles", t!("SUBTITLES")),
        ("t_speed", t!("SPEED")),
        ("t_off", t!("Off##subtitles")),
        ("t_track", t!("Track")),
        ("t_empty", t!("Drop a film or a song here")),
        ("t_error", t!("This file cannot be played")),
    ];
    let numbers = [
        ("margin", v.margin),
        ("bar_height", v.bar_height),
        ("bar_pad", v.bar_pad),
        ("button", v.button),
        ("icon", v.icon as i32),
        ("radius", v.radius),
        ("button_radius", v.button_radius),
        ("label_size", v.label_size as i32),
        ("note_size", v.note_size as i32),
        ("hide_after", v.hide_after as i32),
        // The window's buttons, where every window has them.
        ("window_height", WindowBar::DEFAULT.height),
        ("window_end", WindowBar::DEFAULT.end),
        ("window_button", WindowBar::DEFAULT.button),
        ("window_disc", WindowBar::DEFAULT.disc),
        ("window_icon", WindowBar::DEFAULT.icon as i32),
    ];
    let yes = |on: bool| if on { "yes" } else { "no" }.to_string();
    let can = [
        ("minimize", yes(window.minimize)),
        ("fill", yes(window.fill)),
    ];
    let program = std::env::current_exe().unwrap_or_default();
    let options = [
        ("program", program.to_string_lossy().into_owned()),
        ("colors", joined(&colors)),
    ]
    .into_iter()
    .chain(colors)
    .chain(texts.map(|(name, text)| (name, text.to_string())))
    .chain(numbers.map(|(name, n)| (name, n.to_string())))
    .chain(can)
    .chain([
        ("font", font.to_string()),
        ("language", niwoe_i18n::current().code().into()),
    ]);
    // One option each: "append" does not split at commas.
    all.extend(options.map(|(name, value)| format!("--script-opts-append=niwoe-{name}={value}")));
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_addresses_and_lists_get_the_net() {
        let dir = std::env::temp_dir().join(format!("niwoe-player-net-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = |name: &str| {
            std::fs::write(dir.join(name), "#EXTM3U\nhttp://127.0.0.1/").unwrap();
            dir.join(name).into_os_string()
        };
        let (song, list) = (file("song.mp3"), file("radio.M3U"));
        assert!(needs_no_net(std::slice::from_ref(&song)));
        let address = |file: &OsString| niwoe_mime::uri::from_path(Path::new(file)).into();
        assert!(needs_no_net(&[address(&song)]), "as a mail hands it over");
        assert!(needs_no_net(&[address(&file("ein Lied ä.mp3"))]));
        assert!(!needs_no_net(&[address(&list)]));
        assert!(!needs_no_net(&[song.clone(), list]));
        assert!(!needs_no_net(&[song, "https://example.org/a.mp3".into()]));
        assert!(!needs_no_net(&[]));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Closing the mail must not end the film that came with it.
    #[test]
    fn a_film_outlives_who_started_it() {
        assert!(!ALONE.contains(&"--die-with-parent"));
    }

    #[test]
    fn the_font_goes_without_its_size() {
        assert_eq!(family("Inter 11"), "Inter");
        assert_eq!(family("Noto Sans 10.5"), "Noto Sans");
        assert_eq!(family("Inter"), "Inter");
    }

    #[test]
    fn only_a_machine_without_real_graphics_counts_as_virtual() {
        let root = std::env::temp_dir().join(format!("niwoe-player-drm-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        assert!(!virtual_graphics(&root));
        let node = |name: &str, driver: &str| {
            let device = root.join(name).join("device");
            std::fs::create_dir_all(&device).unwrap();
            std::os::unix::fs::symlink(format!("/bus/drivers/{driver}"), device.join("driver"))
                .unwrap();
        };
        node("card0", "virtio_gpu");
        assert!(!virtual_graphics(&root), "no node to draw with");
        node("renderD128", "virtio_gpu");
        assert!(virtual_graphics(&root));
        node("renderD129", "nvidia");
        assert!(!virtual_graphics(&root));
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// Every option the script reads is given, and none it does not know.
    #[test]
    fn the_script_and_the_starter_speak_of_the_same_options() {
        let lua = include_str!("../../../system/player/niwoe.lua");
        let from = lua.find("local o = {").unwrap();
        let block = &lua[from..from + lua[from..].find("\n}").unwrap()];
        let mut read: Vec<&str> = block
            .lines()
            .skip(1)
            .filter_map(|l| l.trim().split_once(" = ").map(|(name, _)| name))
            .collect();
        let all = arguments(&Style::load("dark"), "Inter", "x.lua", Buttons::default());
        let mut given: Vec<&str> = all
            .iter()
            .filter_map(|a| a.strip_prefix("--script-opts-append=niwoe-"))
            .map(|a| a.split_once('=').unwrap().0)
            .collect();
        read.sort_unstable();
        given.sort_unstable();
        assert_eq!(read, given);
        // And it has no look of its own to fall back to.
        let own = |l: &&str| l.contains(|c: char| c.is_ascii_digit() && c != '0');
        assert_eq!(block.lines().find(own), None);
    }
}
