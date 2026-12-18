impl NiwoeShell {
    pub(crate) fn update_focused_title(&mut self) {
        self.focused_title = self
            .focused_window_id
            .as_deref()
            .and_then(|id| self.windows.iter().find(|w| w.id == id))
            .map(|w| w.title.clone());
    }
}
