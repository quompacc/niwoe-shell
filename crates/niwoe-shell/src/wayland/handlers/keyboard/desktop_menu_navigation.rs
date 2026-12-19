use super::*;

/// The next row when stepping through a menu of `n` rows, wrapping around.
/// Without a hovered row, Down starts at the top and Up at the bottom.
fn menu_step(hovered: Option<usize>, n: usize, down: bool) -> usize {
    let cur = hovered.unwrap_or(if down { n } else { 0 });
    if down {
        if cur + 1 < n {
            cur + 1
        } else {
            0
        }
    } else if cur > 0 {
        cur - 1
    } else {
        n - 1
    }
}

impl NiwoeShell {
    /// Keys while the desktop menu is open: arrows move, Right and Left open
    /// and close the settings submenu, Enter runs the item, Escape closes.
    /// Other keys do nothing.
    pub(super) fn desktop_menu_key(&mut self, qh: &QueueHandle<Self>, keysym: Keysym) {
        let is_down = keysym == Keysym::Down;
        let is_up = keysym == Keysym::Up;
        let is_right = keysym == Keysym::Right;
        let is_left = keysym == Keysym::Left;
        let is_enter = keysym == Keysym::Return || keysym == Keysym::KP_Enter;

        if keysym == Keysym::Escape {
            if self.desktop_submenu_open() {
                // First Esc: close submenu only
                self.close_desktop_submenu(qh);
            } else {
                // Second Esc (or no submenu): close whole menu
                self.close_desktop_menu();
            }
            return;
        }

        let submenu_open = self.desktop_submenu_open();
        if is_down || is_up {
            self.step_desktop_menu(qh, is_down, submenu_open);
        } else if is_right && !submenu_open {
            if self
                .desktop_menu
                .context
                .as_ref()
                .is_some_and(|m| m.hover_idx == Some(crate::context_menu::SETTINGS_ITEM_IDX))
            {
                if let Some(ref mut menu) = self.desktop_menu.context {
                    menu.submenu_open = true;
                    menu.submenu_hover_idx = Some(0);
                }
                self.resize_desktop_menu_surface(true);
                self.draw_desktop_menu(qh, RepaintReason::Keyboard);
            }
        } else if is_left && submenu_open {
            self.close_desktop_submenu(qh);
        } else if is_enter {
            self.activate_desktop_menu_row(qh, submenu_open);
        }
    }

    fn desktop_submenu_open(&self) -> bool {
        self.desktop_menu
            .context
            .as_ref()
            .is_some_and(|m| m.submenu_open)
    }

    fn close_desktop_submenu(&mut self, qh: &QueueHandle<Self>) {
        if let Some(ref mut menu) = self.desktop_menu.context {
            menu.submenu_open = false;
            menu.submenu_hover_idx = None;
        }
        self.resize_desktop_menu_surface(false);
        self.draw_desktop_menu(qh, RepaintReason::Keyboard);
    }

    /// Up or Down: moves in the open submenu, else in the main menu, where
    /// reaching the settings row opens its submenu.
    fn step_desktop_menu(&mut self, qh: &QueueHandle<Self>, is_down: bool, submenu_open: bool) {
        let n_main = crate::context_menu::desktop_item_list().len();
        let n_sub = crate::context_menu::submenu_items().len();
        if submenu_open {
            if let Some(ref mut menu) = self.desktop_menu.context {
                menu.submenu_hover_idx = Some(menu_step(menu.submenu_hover_idx, n_sub, is_down));
            }
        } else {
            if let Some(ref mut menu) = self.desktop_menu.context {
                let next = menu_step(menu.hover_idx, n_main, is_down);
                menu.hover_idx = Some(next);
                // Auto-open submenu when Settings item is reached
                if next == crate::context_menu::SETTINGS_ITEM_IDX {
                    menu.submenu_open = true;
                    menu.submenu_hover_idx = Some(0);
                } else {
                    menu.submenu_open = false;
                    menu.submenu_hover_idx = None;
                }
            }
            let new_submenu = self.desktop_submenu_open();
            if new_submenu != submenu_open {
                self.resize_desktop_menu_surface(new_submenu);
            }
        }
        self.draw_desktop_menu(qh, RepaintReason::Keyboard);
    }

    /// Enter: closes the menu, then runs the hovered row's action.
    fn activate_desktop_menu_row(&mut self, qh: &QueueHandle<Self>, submenu_open: bool) {
        if submenu_open {
            let sub_action = self
                .desktop_menu
                .context
                .as_ref()
                .and_then(|m| m.submenu_hover_idx)
                .and_then(|idx| crate::context_menu::submenu_items().get(idx).map(|i| i.1));
            self.close_desktop_menu();
            if let Some(sub) = sub_action {
                self.handle_settings_sub_action(qh, sub);
            }
        } else {
            let action = self
                .desktop_menu
                .context
                .as_ref()
                .and_then(|m| m.hover_idx)
                .and_then(|idx| {
                    crate::context_menu::desktop_item_list()
                        .get(idx)
                        .map(|i| i.1)
                });
            self.close_desktop_menu();
            if let Some(action) = action {
                self.handle_desktop_context_menu_action(qh, action);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::menu_step;

    #[test]
    fn without_a_hovered_row_down_starts_at_the_top_and_up_at_the_bottom() {
        assert_eq!(menu_step(None, 4, true), 0);
        assert_eq!(menu_step(None, 4, false), 3);
    }

    #[test]
    fn steps_wrap_around() {
        assert_eq!(menu_step(Some(3), 4, true), 0);
        assert_eq!(menu_step(Some(0), 4, false), 3);
        assert_eq!(menu_step(Some(1), 4, true), 2);
        assert_eq!(menu_step(Some(2), 4, false), 1);
    }
}
