//! The colour worlds: the one thing about NIWOE's look that can be chosen.
//! Each has a dark and a light side that belong together. The first is
//! NIWOE's own blue ([`Palette::DARK`], [`Palette::LIGHT`]). The others have
//! its steps of lightness in another hue, so text reads the same in all of
//! them; what succeeds, warns or fails keeps its colour everywhere.
//!
//! A side has a name, the `theme` of the configuration and the folder of its
//! wallpaper: `dark`, `light`, `mocha-dark` …
//!
//! guard:allow-file: the canonical colours of the worlds in niwoe-tokens.

use crate::{Color, Palette};

#[derive(Debug, PartialEq, Eq)]
pub struct World {
    id: &'static str,
    pub dark: Palette,
    pub light: Palette,
}

static WORLDS: [World; 5] = World::ALL;

impl World {
    pub const ALL: [World; 5] = [
        World {
            id: "",
            dark: Palette::DARK,
            light: Palette::LIGHT,
        },
        // Brown and cream with caramel.
        World {
            id: "mocha",
            dark: Palette {
                background: Color::rgb(0x1d, 0x14, 0x0c),
                surface: Color::rgb(0x26, 0x17, 0x09),
                surface_alt: Color::rgb(0x30, 0x1d, 0x0b),
                accent: Color::rgb(0xd8, 0x98, 0x54),
                accent_alt: Color::rgb(0xc4, 0x85, 0x40),
                text: Color::rgb(0xf2, 0xea, 0xe4),
                text_dim: Color::rgb(0xc8, 0xb3, 0xa1),
                border: Color::rgb(0x49, 0x34, 0x22),
                ..Palette::DARK
            },
            light: Palette {
                background: Color::rgb(0xf2, 0xe8, 0xdf),
                surface: Color::rgb(0xf6, 0xef, 0xea),
                surface_alt: Color::rgb(0xeb, 0xdb, 0xcf),
                accent: Color::rgb(0x87, 0x51, 0x08),
                accent_alt: Color::rgb(0x74, 0x44, 0x00),
                text: Color::rgb(0x24, 0x0f, 0x00),
                text_dim: Color::rgb(0x5b, 0x37, 0x13),
                border: Color::rgb(0xd1, 0xb8, 0xa3),
                ..Palette::LIGHT
            },
        },
        // Indigo with violet.
        World {
            id: "tokyo",
            dark: Palette {
                background: Color::rgb(0x14, 0x14, 0x22),
                surface: Color::rgb(0x18, 0x18, 0x2f),
                surface_alt: Color::rgb(0x1e, 0x1e, 0x3b),
                accent: Color::rgb(0xb5, 0x93, 0xef),
                accent_alt: Color::rgb(0xa1, 0x7f, 0xda),
                text: Color::rgb(0xea, 0xeb, 0xf6),
                text_dim: Color::rgb(0xb2, 0xb4, 0xd4),
                border: Color::rgb(0x35, 0x35, 0x55),
                ..Palette::DARK
            },
            light: Palette {
                background: Color::rgb(0xe8, 0xe9, 0xf4),
                surface: Color::rgb(0xef, 0xf0, 0xf8),
                surface_alt: Color::rgb(0xdc, 0xdd, 0xed),
                accent: Color::rgb(0x72, 0x39, 0xb8),
                accent_alt: Color::rgb(0x64, 0x27, 0xa7),
                text: Color::rgb(0x12, 0x12, 0x2c),
                text_dim: Color::rgb(0x3b, 0x3b, 0x63),
                border: Color::rgb(0xb9, 0xbb, 0xd6),
                ..Palette::LIGHT
            },
        },
        // Moss with green.
        World {
            id: "forest",
            dark: Palette {
                background: Color::rgb(0x0f, 0x18, 0x12),
                surface: Color::rgb(0x10, 0x1f, 0x15),
                surface_alt: Color::rgb(0x14, 0x27, 0x1a),
                accent: Color::rgb(0x61, 0xbf, 0x7e),
                accent_alt: Color::rgb(0x4d, 0xab, 0x6b),
                text: Color::rgb(0xe7, 0xee, 0xe9),
                text_dim: Color::rgb(0xaa, 0xbd, 0xaf),
                border: Color::rgb(0x2a, 0x3f, 0x31),
                ..Palette::DARK
            },
            light: Palette {
                background: Color::rgb(0xe3, 0xed, 0xe6),
                surface: Color::rgb(0xec, 0xf3, 0xee),
                surface_alt: Color::rgb(0xd4, 0xe3, 0xd9),
                accent: Color::rgb(0x2b, 0x6f, 0x42),
                accent_alt: Color::rgb(0x19, 0x60, 0x34),
                text: Color::rgb(0x01, 0x1c, 0x0c),
                text_dim: Color::rgb(0x22, 0x4a, 0x31),
                border: Color::rgb(0xac, 0xc4, 0xb3),
                ..Palette::LIGHT
            },
        },
        // Plum with rose.
        World {
            id: "dusk",
            dark: Palette {
                background: Color::rgb(0x1d, 0x12, 0x18),
                surface: Color::rgb(0x26, 0x14, 0x1f),
                surface_alt: Color::rgb(0x30, 0x19, 0x26),
                accent: Color::rgb(0xe5, 0x83, 0xb0),
                accent_alt: Color::rgb(0xd0, 0x70, 0x9d),
                text: Color::rgb(0xf2, 0xe9, 0xee),
                text_dim: Color::rgb(0xc8, 0xaf, 0xbc),
                border: Color::rgb(0x49, 0x30, 0x3e),
                ..Palette::DARK
            },
            light: Palette {
                background: Color::rgb(0xf1, 0xe6, 0xec),
                surface: Color::rgb(0xf6, 0xee, 0xf2),
                surface_alt: Color::rgb(0xe9, 0xd9, 0xe2),
                accent: Color::rgb(0x9e, 0x2c, 0x69),
                accent_alt: Color::rgb(0x8d, 0x19, 0x5a),
                text: Color::rgb(0x24, 0x0c, 0x1a),
                text_dim: Color::rgb(0x58, 0x32, 0x48),
                border: Color::rgb(0xcf, 0xb4, 0xc2),
                ..Palette::LIGHT
            },
        },
    ];
}

/// One side of a colour world.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look {
    /// Its place in [`World::ALL`].
    pub world: usize,
    pub light: bool,
}

impl Look {
    pub const DARK: Look = Look {
        world: 0,
        light: false,
    };
    pub const LIGHT: Look = Look {
        world: 0,
        light: true,
    };

    /// All of them, dark before light.
    pub fn all() -> impl Iterator<Item = Look> {
        (0..World::ALL.len()).flat_map(|world| [false, true].map(|light| Look { world, light }))
    }

    /// The look called `name`, if there is one.
    pub fn named(name: &str) -> Option<Look> {
        Self::all().find(|look| look.name() == name)
    }

    pub fn name(self) -> String {
        let side = if self.light { "light" } else { "dark" };
        match self.world().id {
            "" => side.to_string(),
            id => format!("{id}-{side}"),
        }
    }

    pub fn world(self) -> &'static World {
        &WORLDS[self.world]
    }

    pub fn palette(self) -> Palette {
        let world = self.world();
        if self.light {
            world.light
        } else {
            world.dark
        }
    }

    /// The counterpart of the same world.
    pub fn other_side(self) -> Look {
        Look {
            light: !self.light,
            ..self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_look_has_its_own_name_and_is_what_it_says() {
        let names: Vec<String> = Look::all().map(Look::name).collect();
        assert_eq!(names[..4], ["dark", "light", "mocha-dark", "mocha-light"]);
        for look in Look::all() {
            assert_eq!(Look::named(&look.name()), Some(look));
            assert_eq!(look.palette().is_light(), look.light, "{}", look.name());
            assert!(!look.palette().is_high_contrast(), "{}", look.name());
            assert_eq!(look.other_side().other_side(), look);
        }
        assert_eq!(Look::named("dark"), Some(Look::DARK));
        assert_eq!(Look::named("light"), Some(Look::LIGHT));
        for wrong in ["", "mocha", "-dark", "dark-dark", "default"] {
            assert_eq!(Look::named(wrong), None);
        }
    }
}
