//! How the desktop is laid out: the floating bar at the top with room
//! between the windows, or the compact taskbar at the bottom with the
//! windows edge to edge.

/// The user's choice on the page "Layout".
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum DesktopLayout {
    #[default]
    Floating,
    Compact,
}

impl DesktopLayout {
    pub const ALL: [Self; 2] = [Self::Floating, Self::Compact];

    /// The word in `config.toml`.
    pub fn key(self) -> &'static str {
        match self {
            Self::Floating => "floating",
            Self::Compact => "compact",
        }
    }

    /// The layout of a word in `config.toml`; an unknown one is the default.
    pub fn from_key(key: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|layout| layout.key() == key)
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_layout_is_read_back_from_its_word() {
        for layout in DesktopLayout::ALL {
            assert_eq!(DesktopLayout::from_key(layout.key()), layout);
        }
        assert_eq!(DesktopLayout::from_key("sideways"), DesktopLayout::Floating);
    }
}
