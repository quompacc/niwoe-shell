use niwoe_config::{ThemeConfig, ThemeSurface};
use niwoe_tokens::Palette;

#[test]
fn the_colours_of_both_modes_are_written_down_in_the_tokens_alone() {
    let files = [
        ("dark", include_str!("../../../themes/dark/theme.toml")),
        ("light", include_str!("../../../themes/light/theme.toml")),
    ];
    let [dark, light] = files.map(|(name, text)| {
        assert!(
            !text.contains("\n[colors]"),
            "{name} has colours of its own"
        );
        ThemeConfig::parse(name, text).unwrap()
    });
    for (config, palette) in [(&dark, Palette::DARK), (&light, Palette::LIGHT)] {
        assert_eq!(Palette::from(&config.colors), palette);
    }
    // Every look has its folder with a wallpaper and its own colours.
    for look in niwoe_tokens::Look::all() {
        let name = look.name();
        let folder = format!("{}/../../themes/{name}", env!("CARGO_MANIFEST_DIR"));
        let text = std::fs::read_to_string(format!("{folder}/theme.toml")).unwrap();
        let config = ThemeConfig::parse(&name, &text).unwrap();
        assert_eq!(Palette::from(&config.colors), look.palette(), "{name}");
        let picture = ["png", "jpg"].map(|end| format!("{folder}/assets/wallpaper.{end}"));
        assert!(
            picture.iter().any(|p| std::path::Path::new(p).is_file()),
            "{name}"
        );
    }
    // One that differs in a single colour.
    let own = ThemeConfig::parse("light", "[colors]\naccent = \"#112233\"\n").unwrap();
    let accent = "#112233".parse().unwrap();
    let expected = Palette {
        accent,
        ..Palette::LIGHT
    };
    assert_eq!(Palette::from(&own.colors), expected);
    for surface in [
        ThemeSurface::Panel,
        ThemeSurface::Launcher,
        ThemeSurface::Popup,
        ThemeSurface::Modal,
        ThemeSurface::Control,
    ] {
        assert_eq!(
            dark.decorations.surface_treatment(surface),
            light.decorations.surface_treatment(surface)
        );
    }
    assert_eq!(dark.fonts.ui, light.fonts.ui);
    assert_eq!(dark.icons.theme, light.icons.theme);
}
