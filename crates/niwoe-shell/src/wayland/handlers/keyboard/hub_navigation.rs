use smithay_client_toolkit::seat::keyboard::Keysym;
use wayland_client::QueueHandle;

use crate::wayland::{ClickAction, NiwoeShell, RepaintReason};

fn next_focus(current: Option<usize>, count: usize, backwards: bool) -> Option<usize> {
    if count == 0 {
        return None;
    }
    Some(match current.filter(|&index| index < count) {
        Some(0) if backwards => count - 1,
        Some(index) if backwards => index - 1,
        Some(index) => (index + 1) % count,
        None if backwards => count - 1,
        None => 0,
    })
}

impl NiwoeShell {
    pub(super) fn hub_navigation_key(&mut self, qh: &QueueHandle<Self>, key: Keysym) -> bool {
        let card_count = self
            .workspace_state
            .entries
            .len()
            .min(niwoe_tokens::Hub::DEFAULT.workspace_columns as usize);
        let backwards = matches!(key, Keysym::ISO_Left_Tab | Keysym::Left | Keysym::Up);
        if matches!(
            key,
            Keysym::Tab
                | Keysym::ISO_Left_Tab
                | Keysym::Left
                | Keysym::Right
                | Keysym::Up
                | Keysym::Down
        ) {
            self.hub_keyboard_focus =
                next_focus(self.hub_keyboard_focus, card_count + 1, backwards);
            self.draw_launcher(qh, RepaintReason::Keyboard);
            return true;
        }
        if matches!(key, Keysym::Return | Keysym::KP_Enter) {
            match self.hub_keyboard_focus {
                Some(index) if index == card_count => self.open_settings_from_hub(qh),
                Some(index) => {
                    if let Some(workspace) = self
                        .workspace_state
                        .entries
                        .get(index)
                        .map(|entry| entry.workspace)
                    {
                        self.handle_panel_click(qh, ClickAction::SwitchWorkspace(workspace));
                        self.close_launcher_after_launch(qh, RepaintReason::Keyboard);
                    }
                }
                None => {}
            }
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::next_focus;

    #[test]
    fn hub_focus_cycles_and_wraps() {
        assert_eq!(next_focus(None, 4, false), Some(0));
        assert_eq!(next_focus(Some(3), 4, false), Some(0));
        assert_eq!(next_focus(None, 4, true), Some(3));
        assert_eq!(next_focus(Some(0), 4, true), Some(3));
        assert_eq!(next_focus(None, 0, false), None);
    }
}
