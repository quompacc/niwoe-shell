//! GNOME's text editor: NIWOE's colours as schemes of GtkSourceView,
//! `~/.local/share/gtksourceview-5/styles/niwoe*.xml`. The words of a
//! program text keep the colours of the stock scheme; the ground, the text
//! and the selection are those of every program window. All colour worlds are
//! written at once, as a running editor reads the folder only at its start;
//! a change then is one of the setting. The editor takes the dark or light
//! side by itself.

use std::path::Path;

use niwoe_config::ThemeConfig;
use niwoe_tokens::{Look, Toolkit, WindowBar};

use super::{gsettings, palette::Shades};

const SETTINGS: &str = "org/gnome/TextEditor";
/// The editor's own choice before the user makes one.
const STOCK: &str = "Adwaita";

fn name(look: Look) -> String {
    format!("niwoe-{}", look.name())
}

/// Write the schemes and have the editor use the one of `look`, unless the
/// user chose another. `theme` gives the colours of a look.
pub(super) fn write(
    config_home: &Path,
    data_home: &Path,
    look: Look,
    mut theme: impl FnMut(Look) -> Option<ThemeConfig>,
) {
    let dir = data_home.join("gtksourceview-5").join("styles");
    for look in Look::all() {
        if let Some(theme) = theme(look) {
            super::write_file(
                &dir.join(format!("{}.xml", name(look))),
                &scheme(look, &theme),
            );
        }
    }
    let settings = gsettings::keyfile_path(config_home);
    let before = std::fs::read_to_string(&settings).unwrap_or_default();
    let used = gsettings::value(&before, SETTINGS, "style-scheme").unwrap_or(STOCK);
    if used == STOCK || used.starts_with("niwoe-") {
        let entry = [("style-scheme", format!("'{}'", name(look)))];
        let text = gsettings::merge(&before, SETTINGS, &entry);
        if text != before {
            super::write_file(&settings, &text);
        }
    }
}

fn scheme(look: Look, theme: &ThemeConfig) -> String {
    let c = &theme.colors;
    let ground = WindowBar::ground(c.into());
    let line = ground.lerp(c.text, Toolkit::DEFAULT.control_hover);
    let (side, other, parent) = match look.light {
        true => ("light", "dark", "Adwaita"),
        false => ("dark", "light", "Adwaita-dark"),
    };
    let (id, other_id) = (name(look), name(look.other_side()));
    let [ground, line, text, dim, accent, on_accent] = [
        ground,
        line,
        c.text,
        c.text_dim,
        c.accent,
        Shades::of(theme).on_accent,
    ]
    .map(|color| color.to_hex());
    format!(
        r##"<?xml version="1.0" encoding="UTF-8"?>
<style-scheme id="{id}" name="NIWOE" version="1.0" parent-scheme="{parent}">
  <metadata>
    <property name="variant">{side}</property>
    <property name="{other}-variant">{other_id}</property>
  </metadata>
  <style name="text" foreground="{text}" background="{ground}"/>
  <style name="cursor" foreground="{accent}"/>
  <style name="selection" foreground="{on_accent}" background="{accent}"/>
  <style name="current-line" background="{line}"/>
  <style name="current-line-number" foreground="{text}" background="{line}"/>
  <style name="line-numbers" foreground="{dim}" background="{ground}"/>
</style-scheme>
"##
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn theme(look: Look) -> Option<ThemeConfig> {
        let mut manager = niwoe_config::ThemeManager::new();
        manager.set_theme(&look.name()).ok()?;
        Some(manager.current().config.clone())
    }

    #[test]
    fn every_look_has_a_scheme_and_the_users_choice_stays() {
        let dir = std::env::temp_dir().join(format!("niwoe-editor-{}", std::process::id()));
        let settings = gsettings::keyfile_path(&dir);
        let read = || std::fs::read_to_string(&settings).unwrap();
        for look in Look::all() {
            write(&dir, &dir, look, theme);
            let id = name(look);
            assert!(read().contains(&format!("style-scheme='{id}'")));
            let file = dir.join(format!("gtksourceview-5/styles/{id}.xml"));
            let text = std::fs::read_to_string(file).unwrap();
            let ground = WindowBar::ground(look.palette()).to_hex();
            assert!(text.contains(&format!("background=\"{ground}\"/>")));
            assert!(text.contains(&format!("-variant\">{}<", name(look.other_side()))));
        }
        let own = "[org/gnome/TextEditor]\nstyle-scheme='cobalt'\n";
        std::fs::write(&settings, own).unwrap();
        write(&dir, &dir, Look::DARK, theme);
        assert_eq!(read(), own);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
