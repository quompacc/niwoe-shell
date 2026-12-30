//! One place for every colour, ground and shadow: what is changed there
//! changes in every program. (That no program writes down colours of its
//! own is watched by `design_guard`; that nobody makes a shadow of its
//! own, by `niwoe_ui::cast_shadow` being the only way to one.)

use std::fs;
use std::path::{Path, PathBuf};

use niwoe_tokens::Palette;

fn root() -> PathBuf {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    crates.parent().unwrap().to_path_buf()
}

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        match path.is_dir() {
            true => files(&path, out),
            false => out.push(path),
        }
    }
}

/// A window's ground comes from `WindowBar`, so that no program is
/// lighter or darker than the others.
#[test]
fn every_window_has_the_same_ground() {
    // Not windows: cards over the whole screen, and the veil under a sheet.
    const CARDS: [&str; 3] = [
        "niwoe-polkit/src/ui.rs",
        "niwoe-scene/src/card.rs",
        "niwoe-passwords/src/ui/render_form.rs",
    ];
    let mut all = Vec::new();
    files(&root().join("crates"), &mut all);
    let mut wrong = Vec::new();
    for path in all {
        let name = path.to_string_lossy().replace('\\', "/");
        let own = name.contains("niwoe-tokens/") || CARDS.iter().any(|card| name.ends_with(card));
        if own || !name.ends_with(".rs") {
            continue;
        }
        let text = fs::read_to_string(&path).unwrap();
        for (i, line) in text.lines().enumerate() {
            let made =
                line.contains("FileDialog::cover(") || line.contains("with_alpha(p.surface,");
            if made {
                wrong.push(format!("{name}:{}: {}", i + 1, line.trim()));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "use WindowBar::ground:\n{}",
        wrong.join("\n")
    );
}

/// What runs before there is a program of ours (the boot picture, the
/// fallback session) cannot ask for the colours; its files must say the
/// same ones.
#[test]
fn the_files_of_the_system_have_the_colours_of_the_modes() {
    let known: Vec<String> = [Palette::DARK, Palette::LIGHT]
        .iter()
        .flat_map(|p| {
            [
                p.background,
                p.surface,
                p.surface_alt,
                p.accent,
                p.accent_alt,
                p.text,
                p.text_dim,
                p.border,
                p.error,
                p.warning,
                p.success,
            ]
        })
        .map(|color| color.to_hex().to_lowercase())
        .chain(["#000000".into(), "#ffffff".into()])
        .collect();
    let mut all = Vec::new();
    files(&root().join("system"), &mut all);
    let mut seen = 0;
    for path in all {
        // Pictures and programs' own data are no text.
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        if path.extension().is_some_and(|kind| kind == "svg") {
            continue;
        }
        for (at, _) in text.match_indices('#') {
            let digits: String = text[at + 1..]
                .chars()
                .take_while(char::is_ascii_hexdigit)
                .collect();
            if digits.len() != 6 && digits.len() != 8 {
                continue;
            }
            let color = format!("#{}", digits[..6].to_lowercase());
            seen += 1;
            assert!(known.contains(&color), "{}: {color}", path.display());
        }
    }
    assert!(seen > 5, "the files are still there");
}

/// No program writes a colour down as text either; tests may.
#[test]
fn no_program_has_a_colour_of_its_own() {
    // The colours of Breeze's symbols, looked for to be replaced, and the
    // black of a shadow (its strength comes from `Elevation`).
    const FOREIGN: [&str; 4] = ["#232629", "#2a2e32", "#fcfcfc", "#000000"];
    let mut all = Vec::new();
    files(&root().join("crates"), &mut all);
    let mut wrong = Vec::new();
    for path in all {
        let name = path.to_string_lossy().into_owned();
        let of_tests = name.contains("/tests") || name.contains("tests.rs");
        let left_out = of_tests || name.contains("niwoe-tokens/") || name.contains("preview.rs");
        if left_out || !name.ends_with(".rs") {
            continue;
        }
        let text = fs::read_to_string(&path).unwrap();
        let text = text.split("#[cfg(test)]\nmod ").next().unwrap();
        for (i, line) in text.lines().enumerate() {
            if line.trim_start().starts_with("//") {
                continue;
            }
            for (at, _) in line.match_indices('#') {
                let rest = &line[at + 1..];
                let digits = rest.chars().take_while(char::is_ascii_hexdigit).count();
                let color = matches!(digits, 6 | 8);
                if color && !FOREIGN.contains(&&line[at..at + 7]) {
                    wrong.push(format!("{name}:{}: {}", i + 1, line.trim()));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "use Palette:\n{}", wrong.join("\n"));
}

/// What every program needs to draw is drawn in one place. A second card,
/// line or set of colours looks right on the day it is written and is
/// forgotten the next time the look changes.
#[test]
fn no_program_builds_the_shared_pieces_itself() {
    // Where a piece is made: the programs' kit, the shell's glass, and the
    // tools they stand on.
    const HOMES: [&str; 7] = [
        "niwoe-tokens/",
        "niwoe-scene/",
        "niwoe-ui/",
        "niwoe-shell/src/glass_card.rs",
        "niwoe-shell/src/glass_kit.rs",
        "niwoe-shell/src/ui/tokens.rs",
        "niwoe-config/src/theme/types/",
    ];
    // (what gives it away, what to use, further places that may)
    const PIECES: [(&str, &str, &[&str]); 11] = [
        ("fn raised(", "niwoe_scene::kit::raised", &[]),
        ("fn hairline(", "niwoe_scene::kit::hairline", &[]),
        ("fn state_fill(", "Palette::state_fill", &[]),
        ("fn rim(", "niwoe_scene::kit::rim", &[]),
        ("fn with_alpha(", "Color::with_alpha", &[]),
        ("fn focus_ring(", "niwoe_scene::kit::focus_ring", &[]),
        ("fn scroll_handle(", "niwoe_scene::kit::scroll_handle", &[]),
        // The dialog's corners are its own to round; the settings are laid
        // out in whole pixels.
        (
            "FileDialog::sidebar(",
            "niwoe_scene::kit::side_ground",
            &["portal/src/ui/sidebar.rs", "control_center/frame.rs"],
        ),
        // Pictures on a stage of their own, not over a window.
        (
            "Elevation::ISLAND",
            "niwoe_scene::kit::raised",
            &[
                "screenshot/src/picture.rs",
                "panel_view/render.rs",
                "shell/src/glass_card.rs",
            ],
        ),
        (
            "glass_tint_color()",
            "crate::glass_card",
            &["side_panel.rs", "panel_view/taskbar.rs"],
        ),
        (
            "struct Ink",
            "niwoe_tokens::Ink",
            &["screenshot/src/paint.rs"],
        ),
    ];
    let mut all = Vec::new();
    files(&root().join("crates"), &mut all);
    let mut wrong = Vec::new();
    for path in all {
        let name = path.to_string_lossy().into_owned();
        let of_tests = name.contains("/tests") || name.contains("tests.rs");
        let home = HOMES.iter().any(|home| name.contains(home));
        if of_tests || home || !name.ends_with(".rs") {
            continue;
        }
        let text = fs::read_to_string(&path).unwrap();
        let text = text.split("#[cfg(test)]\nmod ").next().unwrap();
        for (sign, instead, may) in PIECES {
            if text.contains(sign) && !may.iter().any(|place| name.contains(place)) {
                wrong.push(format!("{name}: `{sign}`, use {instead}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Text whose height was counted by hand sits askew as soon as the row or
/// the font changes. It stands in the middle by `centered_baseline`, or by
/// what is built on it.
#[test]
fn no_text_has_a_height_counted_by_hand() {
    let mut all = Vec::new();
    files(&root().join("crates"), &mut all);
    let mut wrong = Vec::new();
    for path in all {
        let name = path.to_string_lossy().into_owned();
        if name.contains("test") || !name.ends_with(".rs") {
            continue;
        }
        let text = fs::read_to_string(&path).unwrap();
        let text = text.split("#[cfg(test)]\nmod ").next().unwrap();
        let lines: Vec<&str> = text.lines().collect();
        for (at, line) in lines.iter().enumerate() {
            let call = ["paint_text(", "text_clipped(", "paint_strong("]
                .iter()
                .any(|call| line.contains(call) && !line.contains("fn "));
            let end = (at + 7).min(lines.len());
            let args = &lines[at..end];
            if call && args.iter().any(|arg| by_hand(arg)) {
                wrong.push(format!("{name}:{}", at + 1));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Whether `line` adds a bare number to some `y`.
fn by_hand(line: &str) -> bool {
    line.split(',').any(|part| {
        let Some((left, right)) = part.trim().split_once(" + ") else {
            return false;
        };
        let of_y = left == "y" || left.ends_with(".y") || left.ends_with("_y");
        of_y && right.chars().all(|c| c.is_ascii_digit())
    })
}

#[test]
fn a_counted_height_is_seen() {
    assert!(by_hand("            area.y + 16,") && by_hand("y + 18,"));
    assert!(!by_hand("area.x + 16,") && !by_hand("area.y + PAD,"));
}
