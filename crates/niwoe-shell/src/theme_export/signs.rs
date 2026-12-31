//! The signs on the window buttons of other programs. GTK and Firefox take
//! them from the icon theme, and Breeze has arrows there. A theme may lie in
//! several places; the person's own folder comes first.

use std::path::Path;

use niwoe_ui::effect::symbol_svg;
use niwoe_ui::window::Button;

use super::palette::app_icon_theme;
use super::Modes;

/// The folders of Breeze that have these signs, those for sharp screens
/// (from 125 % on) as well.
const SIZES: [&str; 9] = [
    "16", "16@2x", "16@3x", "22", "22@2x", "22@3x", "24", "24@2x", "24@3x",
];

const SIGNS: [(&str, Button, bool); 4] = [
    ("minimize", Button::Minimize, false),
    ("maximize", Button::Fill, false),
    ("restore", Button::Fill, true),
    ("close", Button::Close, false),
];

pub(super) fn write(data_home: &Path, modes: &Modes) {
    for theme in [&modes.dark, &modes.light] {
        let actions = data_home
            .join("icons")
            .join(app_icon_theme(theme))
            .join("actions");
        for (name, button, filled) in SIGNS {
            let Some(svg) = symbol_svg(button.symbol(filled), theme.colors.text) else {
                continue;
            };
            for size in SIZES {
                let file = format!("window-{name}-symbolic.svg");
                super::write_file(&actions.join(size).join(file), &svg);
            }
        }
    }
}
