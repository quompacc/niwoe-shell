/// Transient page positions, never written to the user's configuration.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct DisplayPages {
    pub output: usize,
    pub modes: usize,
    pub drag: Option<DisplayDrag>,
    /// Lets a test show the countdown.
    #[cfg(test)]
    pub trial_in_tests: Option<u64>,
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

pub(crate) fn display_mode_page_size(content_height: u32) -> usize {
    let c = SETTINGS_CHROME;
    // Identity, mode chooser, settings row, two navigation rows and their gaps.
    let reserved = niwoe_tokens::Controls::TEXT_PAIR_HEIGHT * 3
        + niwoe_tokens::Controls::MIN_HEIGHT * 2
        + c.option_gap * 5;
    settings_group_rows(
        content_height,
        reserved,
        niwoe_tokens::Controls::TEXT_PAIR_HEIGHT,
    )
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

fn display_navigation(
    width: i32,
    page: usize,
    pages: usize,
    modes: bool,
    count: usize,
    total: usize,
) -> Box<dyn Widget> {
    let c = SETTINGS_CHROME;

    let mut children: Vec<Box<dyn Widget>> = Vec::new();
    for (id, label, disabled) in [
        (
            if modes {
                "display-modes-previous"
            } else {
                "display-outputs-previous"
            },
            t!("Previous"),
            page == 0,
        ),
        (
            if modes {
                "display-modes-next"
            } else {
                "display-outputs-next"
            },
            t!("Next"),
            page + 1 >= pages,
        ),
    ] {
        children.push(Box::new(SettingsControl {
            id: Some(id),
            kind: niwoe_ui::widget::ComponentKind::Button,
            disabled,
            label: label.into(),
            selected: false,
            width: c.wallpaper_control_width,
        }));
    }

    children.push(Box::new(SettingsPageLabel {
        label: if modes {
            t!(
                "Page {page} of {pages} · {count} {label}",
                page = page + 1,
                pages = pages,
                count = count,
                label = display_mode_count_label(count, total)
            )
        } else {
            t!("Display {page} of {pages}", page = page + 1, pages = pages)
        },
        width: (width - c.wallpaper_control_width * 2 - c.option_gap * 2).max(0),
    }));
    Box::new(Container::row(c.option_gap, children))
}

fn display_mode_count_label(count: usize, total: usize) -> String {
    if count < total {
        t!("of {total} mode entries", total = total)
    } else {
        if count == 1 { t!("mode") } else { t!("modes") }.into()
    }
}

#[cfg(test)]
mod display_limit_tests {
    use super::*;

    #[test]
    fn mode_limit_preserves_indices_and_exposes_omitted_entries() {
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
        assert_eq!(
            display_mode_count_label(indices.len(), 299),
            "von 299 Moduseinträgen"
        );
        assert_eq!(display_mode_count_label(1, 1), t!("mode"));
        assert_eq!(display_mode_count_label(36, 36), t!("modes"));
    }
}
