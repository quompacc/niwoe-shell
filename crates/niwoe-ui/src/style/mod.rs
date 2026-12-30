//! Style tokens - colors, spacing, radius - plus the `Theme` aggregate
//! that bundles them. All token structs are `Copy`; `Theme` is `Copy` too,
//! so it passes through the render loop by value without heap traffic
//! or `Clone` calls.

pub mod color;
pub mod radius;
pub mod spacing;

pub use color::{Color, Palette};
pub use radius::Radius;
pub use spacing::Spacing;

/// Bundle of all token kinds. `Copy` - pass it by value, do not clone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    pub palette: Palette,
    pub spacing: Spacing,
    pub radius: Radius,
}

impl Theme {
    pub const DARK: Theme = Theme {
        palette: Palette::DARK,
        spacing: Spacing::DEFAULT,
        radius: Radius::DEFAULT,
    };
    pub const LIGHT: Theme = Theme {
        palette: Palette::LIGHT,
        ..Self::DARK
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_types_are_copy() {
        fn assert_copy<T: Copy>() {}
        assert_copy::<Color>();
        assert_copy::<Palette>();
        assert_copy::<Spacing>();
        assert_copy::<Radius>();
        assert_copy::<Theme>();
    }
}
