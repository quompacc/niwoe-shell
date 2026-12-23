impl NiwoeShell {
    /// Standard-Apps: the next or previous page of the open programs
    /// (`choices`) or of the sub page's list of types.
    fn page_default_apps(&mut self, qh: &QueueHandle<Self>, choices: bool, forward: bool) {
        let (_, height) = self.launcher_content_size();
        let body = crate::settings_view::page_body_height(height);
        let page = &mut self.default_apps;
        let (count, slots, ids) = if choices {
            let Some(count) = page
                .open
                .and_then(|subject| page.assignment(subject))
                .map(|assignment| assignment.programs.len())
            else {
                return;
            };
            let slots = crate::settings_view::default_apps_choice_slots(body, page.types);
            (count, slots, ("default-apps-choices-previous", "default-apps-choices-next"))
        } else {
            let Some(count) = page.snapshot.as_ref().map(|s| s.types.len()) else {
                return;
            };
            let slots = crate::settings_view::default_apps_type_slots(body);
            (count, slots, ("default-apps-previous", "default-apps-next"))
        };
        let pages = count.div_ceil(slots.max(1)).max(1);
        let current = if choices {
            &mut page.choice_page
        } else {
            &mut page.page
        };
        *current = if forward {
            current.saturating_add(1).min(pages - 1)
        } else {
            current.saturating_sub(1).min(pages - 1)
        };
        let shown = *current;
        self.settings.control_center_nav.widget_focus =
            Some(focus_after_paging(forward, shown, pages - 1, ids));
        self.draw_launcher(qh, RepaintReason::Pointer);
    }
}

/// The button that keeps the keyboard focus after paging: the one pressed,
/// unless it just became disabled at the first or last page (Enter on
/// "Weiter" goes on paging forward). `ids` are (previous, next).
fn focus_after_paging(
    forward: bool,
    page: usize,
    last: usize,
    (previous, next): (&'static str, &'static str),
) -> &'static str {
    match (forward, page == last, page == 0) {
        (true, false, _) | (false, _, true) => next,
        (true, true, _) | (false, _, false) => previous,
    }
}

#[cfg(test)]
mod paging_focus_tests {
    use super::focus_after_paging;

    #[test]
    fn the_pressed_button_keeps_the_focus_until_it_is_disabled() {
        let ids = ("previous", "next");
        assert_eq!(focus_after_paging(true, 1, 3, ids), "next");
        assert_eq!(focus_after_paging(true, 2, 3, ids), "next");
        assert_eq!(focus_after_paging(true, 3, 3, ids), "previous");
        assert_eq!(focus_after_paging(false, 2, 3, ids), "previous");
        assert_eq!(focus_after_paging(false, 0, 3, ids), "next");
    }
}
