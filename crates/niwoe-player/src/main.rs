//! niwoe-player – NIWOE's player for films and music: mpv with our
//! controls. `niwoe-player [FILE|ADDRESS]...` becomes mpv; what the user set
//! in `~/.config/mpv` holds as far as it is not the window or the controls.
//! mpv started by itself stays as it is. Docs: `docs/medienspieler.md`.

use std::ffi::OsString;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::Command;

use niwoe_i18n::t;
use niwoe_scene::window::Buttons;
use niwoe_scene::Style;
use niwoe_tokens::{Color, FileDialog, Viewer, WindowBar};

const APP_ID: &str = "org.niwoe.Player";
const CONTROLS: &str = "/usr/share/niwoe/player/niwoe.lua";
/// Media keys and the shell see the player through this one.
const MPRIS: &str = "/usr/lib/mpv-mpris/mpris.so";

fn main() {
    let config = niwoe_config::NiwoeConfig::load();
    config.apply();
    let general = &config.general;
    let (style, font) = Style::load_with_font(&general.theme, general.access);
    let controls = std::env::var("NIWOE_PLAYER_LUA").unwrap_or_else(|_| CONTROLS.into());
    // mpv loads what lies in its own folders by itself; twice would be two
    // players on the bus.
    let mpris = Path::new(MPRIS).exists() && !loads_mpris();
    let files: Vec<OsString> = std::env::args_os().skip(1).filter(|a| a != "--").collect();
    let error = Command::new("mpv")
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
    let p = style.palette;
    let colors = [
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
    ];
    let rgba = |c: Color| format!("{:02x}{:02x}{:02x}{:02x}", c.r, c.g, c.b, c.a);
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
    let options = colors
        .map(|(name, c)| (name, rgba(c)))
        .into_iter()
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
