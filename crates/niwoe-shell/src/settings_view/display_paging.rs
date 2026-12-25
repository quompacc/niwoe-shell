/// The chosen monitor and a drag, never written to the user's configuration.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct DisplayPages {
    pub output: usize,
    pub drag: Option<DisplayDrag>,
    /// Lets a test show the countdown.
    #[cfg(test)]
    pub trial_in_tests: Option<u64>,
    /// Lets a test mirror the displays.
    #[cfg(test)]
    pub mirrored_in_tests: Option<bool>,
}

/// A monitor being moved in the picture, by that many pixels.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DisplayDrag {
    pub output: usize,
    pub start: (i32, i32),
    pub dx: i32,
    pub dy: i32,
}

impl DisplayDrag {
    /// More than a click with an unsteady hand.
    pub(crate) fn moved(&self) -> bool {
        self.dx.abs().max(self.dy.abs()) >= niwoe_tokens::Spacing::DEFAULT.xs
    }
}

pub(crate) fn display_mode_indices(output: &OutputWorkspaceState) -> Vec<usize> {
    output
        .modes
        .iter()
        .enumerate()
        .take(DISPLAY_MODE_OPTION_MAX)
        .filter(|(_, mode)| mode.width > 0 && mode.height > 0)
        .map(|(index, _)| index)
        .collect()
}

#[cfg(test)]
mod display_limit_tests {
    use super::*;

    #[test]
    fn mode_limit_preserves_indices() {
        let output = OutputWorkspaceState {
            modes: (0..300)
                .map(|index| OutputModeState {
                    width: if index == 3 { 0 } else { 1920 },
                    height: 1080,
                    refresh_millihz: Some(60000),
                    current: index == 0,
                    preferred: index == 0,
                })
                .collect(),
            ..Default::default()
        };
        let indices = display_mode_indices(&output);
        assert_eq!(indices.len(), 255);
        assert_eq!(indices.last(), Some(&255));
        assert!(!indices.contains(&3));
    }
}
