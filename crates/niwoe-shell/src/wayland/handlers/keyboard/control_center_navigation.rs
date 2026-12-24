use crate::{
    control_center::{pages, Page},
    wayland::{NiwoeShell, RepaintReason},
};
use smithay_client_toolkit::seat::keyboard::Keysym;
use wayland_client::QueueHandle;

fn next_page(current: usize, backwards: bool, count: usize) -> usize {
    let count = count.max(1);
    (current + if backwards { count - 1 } else { 1 }) % count
}

#[derive(Debug, PartialEq, Eq)]
enum Dismiss {
    AppPicker,
    OpenList,
    /// The details of a workspace: back to the list of workspaces.
    WorkspaceDetails,
    Page,
}

fn escape_target(app_picker: bool, display_modes: bool, workspace_details: bool) -> Dismiss {
    if app_picker {
        Dismiss::AppPicker
    } else if display_modes {
        Dismiss::OpenList
    } else if workspace_details {
        Dismiss::WorkspaceDetails
    } else {
        Dismiss::Page
    }
}

/// The focus target after `current` among `count` targets, wrapping; with
/// nothing focused, the first (or the last, going backwards).
fn next_focus(current: Option<usize>, count: usize, backwards: bool) -> usize {
    let count = count.max(1);
    match current {
        Some(index) => (index + if backwards { count - 1 } else { 1 }) % count,
        None if backwards => count - 1,
        None => 0,
    }
}

impl NiwoeShell {
    pub(super) fn control_center_key(&mut self, qh: &QueueHandle<Self>, key: Keysym) -> bool {
        if !self.control_center_visible() {
            return false;
        }
        if key == Keysym::F7 {
            let desktop = crate::settings_view::SettingsCategory::Layout;
            self.navigate_control_center_page(qh, Page::Settings(desktop));
            return true;
        }
        if key == Keysym::F8 {
            self.settings.control_center_nav.widget_focus = None;
            self.settings.control_center_nav.sidebar_focus =
                pages(self.control_center_page().area())
                    .position(|page| page == self.control_center_page());
            self.draw_launcher(qh, RepaintReason::Keyboard);
            return true;
        }
        if let Some(index) = self.settings.control_center_nav.sidebar_focus {
            if let Some(handled) = self.sidebar_key(qh, index, key) {
                return handled;
            }
        }
        if !self.launcher.settings_open && !self.store.open {
            return false;
        }
        if key == Keysym::space && self.settings.control_center_nav.widget_focus.is_none() {
            return false;
        }
        if key == Keysym::Escape {
            return !self.store.open && self.dismiss_settings_selection(qh);
        }
        if matches!(key, Keysym::Page_Up | Keysym::Page_Down) {
            self.scroll_settings_page(qh, key == Keysym::Page_Down);
            return true;
        }
        let gripped = self
            .settings
            .control_center_nav
            .widget_focus
            .and_then(crate::control_center::panel_modules::gripped_by);
        if let Some(module) = gripped.filter(|_| matches!(key, Keysym::Left | Keysym::Right)) {
            self.step_panel_part(qh, module, key == Keysym::Right);
            return true;
        }
        let focus = self.settings.control_center_nav.widget_focus;
        let row = focus.and_then(crate::workspace_settings::gripped_by);
        if let Some(from) = row.filter(|_| matches!(key, Keysym::Left | Keysym::Right)) {
            let to = if key == Keysym::Right {
                from + 1
            } else {
                from.saturating_sub(1)
            };
            if self.move_workspace_row(qh, from, to, true) {
                // The focus stays on the row that moved.
                self.settings.control_center_nav.widget_focus =
                    crate::workspace_settings::GRIP_IDS.get(to).copied();
                self.draw_launcher(qh, RepaintReason::Keyboard);
            }
            return true;
        }
        let slider = focus.and_then(crate::settings_view::flow_of_slider);
        if let Some(flow) = slider.filter(|_| matches!(key, Keysym::Left | Keysym::Right)) {
            self.step_volume(qh, flow, key == Keysym::Right);
            return true;
        }
        if !matches!(
            key,
            Keysym::Tab
                | Keysym::ISO_Left_Tab
                | Keysym::Down
                | Keysym::Up
                | Keysym::Return
                | Keysym::KP_Enter
                | Keysym::space
        ) {
            return false;
        }
        self.settings_widget_key(qh, key);
        true
    }

    /// A key while the sidebar has the focus: `Some(handled)` when it was
    /// the sidebar's, `None` when Tab hands the focus on to the page.
    fn sidebar_key(&mut self, qh: &QueueHandle<Self>, index: usize, key: Keysym) -> Option<bool> {
        match key {
            Keysym::Tab | Keysym::ISO_Left_Tab => {
                self.settings.control_center_nav.sidebar_focus = None;
                self.settings.control_center_nav.widget_focus = None;
                return None;
            }
            Keysym::Up | Keysym::Down | Keysym::Left | Keysym::Right => {
                self.settings.control_center_nav.sidebar_focus = Some(next_page(
                    index,
                    matches!(key, Keysym::Up | Keysym::Left),
                    pages(self.control_center_page().area()).count(),
                ));
                self.draw_launcher(qh, RepaintReason::Keyboard);
            }
            Keysym::Return | Keysym::KP_Enter | Keysym::space => {
                if let Some(page) = pages(self.control_center_page().area()).nth(index) {
                    self.navigate_control_center_page(qh, page);
                }
            }
            Keysym::Escape => {
                self.settings.control_center_nav.sidebar_focus = None;
                self.draw_launcher(qh, RepaintReason::Keyboard);
            }
            _ => {}
        }
        Some(true)
    }

    /// Esc on a settings page closes what is open on it first; false when
    /// nothing is, so Esc leaves the page.
    fn dismiss_settings_selection(&mut self, qh: &QueueHandle<Self>) -> bool {
        match escape_target(
            self.default_apps.has_open(),
            self.settings.form.open.is_some(),
            self.settings.category == crate::settings_view::SettingsCategory::Workspaces
                && self.workspace_settings.open.is_some(),
        ) {
            Dismiss::AppPicker => self.dispatch_widget_action(
                qh,
                crate::widget_action::WidgetAction::DefaultAppsClosePicker,
            ),
            Dismiss::OpenList => {
                self.settings.form.open = None;
                self.draw_launcher(qh, RepaintReason::Keyboard);
            }
            Dismiss::WorkspaceDetails => {
                self.close_workspace_details();
                self.settings.control_center_nav.widget_focus = None;
                self.draw_launcher(qh, RepaintReason::Keyboard);
            }
            Dismiss::Page => return false,
        }
        true
    }

    /// Tab, the arrows, Enter and Space on the controls of a settings page:
    /// move the focus, or run the focused control.
    fn settings_widget_key(&mut self, qh: &QueueHandle<Self>, key: Keysym) {
        let (width, height) = self.launcher_content_size();
        let tree = self.settings_widget_tree(width, height);
        let viewport = niwoe_ui::PixelSize { width, height };
        let Ok(layout) = niwoe_ui::compute_layout(tree.as_ref(), viewport) else {
            return;
        };
        let targets = crate::widget_traversal::reachable_targets(tree.as_ref(), &layout, viewport);
        if targets.is_empty() {
            self.settings.control_center_nav.widget_focus = None;
            return;
        }
        let focus = self.settings.control_center_nav.widget_focus;
        let current =
            focus.and_then(|id| targets.iter().position(|(candidate, _)| *candidate == id));
        if matches!(key, Keysym::Return | Keysym::KP_Enter | Keysym::space) {
            if let Some(action) =
                current.and_then(|index| crate::widget_action::action_for_id(targets[index].0))
            {
                self.dispatch_widget_action(qh, action);
            }
        } else {
            let backwards = matches!(key, Keysym::ISO_Left_Tab | Keysym::Up);
            let next = next_focus(current, targets.len(), backwards);
            self.settings.control_center_nav.widget_focus = Some(targets[next].0);
            if let Some(view) = crate::widget_traversal::scroll_view(tree.as_ref(), &layout) {
                let scroll = &mut self.settings.form.scroll;
                *scroll = view.showing(*scroll, targets[next].1);
            }
        }
        self.draw_launcher(qh, RepaintReason::Keyboard);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn escape_dismisses_transient_selection_before_the_settings_page() {
        assert_eq!(escape_target(true, false, false), Dismiss::AppPicker);
        assert_eq!(escape_target(false, true, false), Dismiss::OpenList);
        assert_eq!(escape_target(true, true, true), Dismiss::AppPicker);
        assert_eq!(escape_target(false, false, true), Dismiss::WorkspaceDetails);
        assert_eq!(escape_target(false, false, false), Dismiss::Page);
    }
    #[test]
    fn widget_focus_starts_at_either_end_and_wraps() {
        assert_eq!(next_focus(None, 4, false), 0);
        assert_eq!(next_focus(None, 4, true), 3);
        assert_eq!(next_focus(Some(3), 4, false), 0);
        assert_eq!(next_focus(Some(0), 4, true), 3);
        assert_eq!(next_focus(Some(1), 4, false), 2);
        assert_eq!(next_focus(Some(2), 4, true), 1);
    }
    #[test]
    fn keyboard_traverses_every_visible_page_and_wraps_in_both_directions() {
        let shown: Vec<Page> = pages(crate::control_center::Area::Settings).collect();
        let n = shown.len();
        for index in 0..n {
            assert_eq!(next_page(next_page(index, false, n), true, n), index);
        }
        assert_eq!(
            shown[next_page(0, true, n)],
            Page::Settings(crate::settings_view::SettingsCategory::SystemOverview)
        );
        assert_eq!(
            shown[next_page(n - 1, false, n)],
            Page::Settings(crate::settings_view::SettingsCategory::Theme)
        );
    }
}
