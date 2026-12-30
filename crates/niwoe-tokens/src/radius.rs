//! Corner-radius scale, in logical pixels.
//!
//! `DEFAULT` is the one scale everything rounds with. `Copy`, so it passes
//! through the render loop by value.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Radius {
    pub none: i32,
    pub sm: i32,
    pub md: i32,
    pub lg: i32,
    pub xl: i32,
}

impl Radius {
    /// The live rounding scale. The shell's element radii derive from these
    /// steps, so changing a corner radius is a one-line edit here.
    ///
    /// Step assignments (P02, based on the NIWOE design brief;
    /// both themes use this same scale):
    /// - `sm` (4):  small tiles / generic roundish rects, workspace tiles
    /// - `md` (8):  panel chip highlight, launcher tiles
    /// - `lg` (12): panel island
    /// - `xl` (12): popup cards
    pub const DEFAULT: Radius = Radius {
        none: 0,
        sm: 4,
        md: 8,
        lg: 12,
        xl: 12,
    };
}

impl Default for Radius {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_scale_matches_phase1_values() {
        // Guards the 1:1 mapping from the former shell constants. Changing
        // these intentionally is fine — but it WILL move the rendered radii,
        // so update with eyes open.
        let r = Radius::DEFAULT;
        assert_eq!(r.sm, 4);
        assert_eq!(r.md, 8);
        assert_eq!(r.lg, 12);
        assert_eq!(r.xl, 12);
    }

    #[test]
    fn scales_are_non_decreasing() {
        let r = Radius::DEFAULT;
        assert!(r.none <= r.sm && r.sm <= r.md && r.md <= r.lg && r.lg <= r.xl);
    }
}
