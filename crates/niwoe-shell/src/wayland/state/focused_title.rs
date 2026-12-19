impl NiwoeShell {
    pub(crate) fn update_focused_title(&mut self) {
        self.compositor.focused_title = self
            .compositor
            .focused_window_id
            .as_deref()
            .and_then(|id| self.compositor.windows.iter().find(|w| w.id == id))
            .map(|w| w.title.clone());
    }
}
