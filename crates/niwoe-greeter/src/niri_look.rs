//! The base colour the login's niri draws before the login's first picture.
//!
//! niri shows its `background-color` from its first frame until the login
//! has drawn. After a boot that is Plymouth's dark base, which the boot
//! picture of the login continues. After a logout there is no boot picture:
//! the login comes at once in the mode of the user on the card, so niri's
//! base must already be that mode's, or a light login starts with half a
//! second of dark.
//!
//! `niwoe-greeter --niri-look` writes the colour as a small niri file
//! (`look.kdl` beside `last-user`) that `greeter.kdl` includes; the
//! greeter session runs it before niri starts.

use std::io;
use std::path::Path;

use niwoe_tokens::{Boot, Color};

use crate::config::Look;
use crate::users::Memory;

/// The file name beside `last-user`.
pub const FILE: &str = "look.kdl";

/// niri's base before the login's first picture: the boot's after a boot,
/// else the background of `mode`.
pub fn background(after_boot: bool, mode: niwoe_tokens::Look) -> Color {
    if after_boot {
        return Boot::DEFAULT.background();
    }
    mode.palette().background
}

/// The niri configuration that sets `color` as the base of the screen and
/// of the overview.
pub fn snippet(color: Color) -> String {
    let hex = color.to_hex();
    format!(
        "// Written by niwoe-greeter --niri-look before the login starts.\n\
         layout {{\n    background-color \"{hex}\"\n}}\n\
         overview {{\n    backdrop-color \"{hex}\"\n}}\n"
    )
}

/// Write `look.kdl` for the next start of the login's niri: the mode of the
/// user who will be on the card (the last one, else the first), or the
/// boot's base when this is the first login since the machine started.
pub fn write(system: &Look, memory: &Memory, store: &Path) -> io::Result<()> {
    let Some(path) = memory.path_beside(FILE) else {
        return Ok(());
    };
    let accounts = crate::users::read();
    let names: Vec<String> = accounts.iter().map(|user| user.name.clone()).collect();
    let uid = memory
        .recall(&names)
        .and_then(|last| accounts.iter().find(|user| user.name == last))
        .or(accounts.first())
        .map(|user| user.uid);
    let theme = crate::look::theme_for(system, uid, store);
    let mode = niwoe_tokens::Look::named(&theme).unwrap_or(niwoe_tokens::Look::DARK);
    let color = background(!memory.boot_known(), mode);
    niwoe_sys::atomic_file::write_atomic_in_place(
        &path,
        snippet(color).as_bytes(),
        niwoe_sys::atomic_file::MODE_PRIVATE,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use niwoe_tokens::Palette;

    #[test]
    fn after_a_boot_the_base_is_the_boots_else_the_users_mode() {
        let boot = Boot::DEFAULT.background();
        assert_eq!(background(true, niwoe_tokens::Look::LIGHT), boot);
        assert_eq!(background(true, niwoe_tokens::Look::DARK), boot);
        assert_eq!(
            background(false, niwoe_tokens::Look::LIGHT),
            Palette::LIGHT.background
        );
        assert_eq!(
            background(false, niwoe_tokens::Look::DARK),
            Palette::DARK.background
        );
        // The dark mode continues the boot: a dark login looks the same
        // after a boot and after a logout.
        assert_eq!(Palette::DARK.background, boot);
    }

    #[test]
    fn the_snippet_sets_the_screen_and_the_overview() {
        let text = snippet(Palette::LIGHT.background);
        let hex = Palette::LIGHT.background.to_hex();
        assert!(text.contains(&format!("background-color \"{hex}\"")));
        assert!(text.contains(&format!("backdrop-color \"{hex}\"")));
        assert_eq!(text.matches('{').count(), text.matches('}').count());
        // Nothing but colours: no programs, no key bindings.
        assert!(!text.contains("spawn") && !text.contains("binds"));
    }

    #[test]
    fn the_file_follows_the_boot() {
        let dir = std::env::temp_dir().join(format!("niwoe-niri-look-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let memory = Memory::at(Some(dir.join("last-user")));
        let look = Look {
            theme: "light".into(),
            wallpaper: None,
            mode: Default::default(),
            square: false,
        };
        let store = dir.join("store");
        let read = || std::fs::read_to_string(dir.join(FILE)).unwrap();
        // First start in this boot: the boot's base.
        write(&look, &memory, &store).unwrap();
        assert!(read().contains(&Boot::DEFAULT.background().to_hex()));
        // The login remembered the boot; after a logout the system's mode.
        assert!(memory.first_in_boot());
        write(&look, &memory, &store).unwrap();
        assert!(read().contains(&Palette::LIGHT.background.to_hex()));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
