//! What a second monitor is for.

/// The user's choice on the page "Displays".
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum DisplayUse {
    /// The windows go on to the next monitor.
    #[default]
    Extend,
    /// All monitors show the picture of the main one.
    Mirror,
}

impl DisplayUse {
    /// The word in `config.toml`.
    pub fn key(self) -> &'static str {
        match self {
            Self::Extend => "extend",
            Self::Mirror => "mirror",
        }
    }

    /// The use of a word in `config.toml`; an unknown one is the default.
    pub fn from_key(key: &str) -> Self {
        if key == Self::Mirror.key() {
            Self::Mirror
        } else {
            Self::Extend
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_use_is_read_back_from_its_word() {
        for display_use in [DisplayUse::Extend, DisplayUse::Mirror] {
            assert_eq!(DisplayUse::from_key(display_use.key()), display_use);
        }
        assert_eq!(DisplayUse::from_key("both"), DisplayUse::Extend);
    }
}
