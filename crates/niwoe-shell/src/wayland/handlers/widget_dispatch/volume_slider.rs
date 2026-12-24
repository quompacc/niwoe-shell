impl NiwoeShell {
    /// Dragging the volume on the page "Sound". `over` is the widget under
    /// the pointer and where it is. True when nothing else is to act on the
    /// event.
    pub(crate) fn drag_volume(
        &mut self,
        qh: &QueueHandle<NiwoeShell>,
        event: &niwoe_ui::Event,
        over: Option<(&str, niwoe_ui::Rect)>,
    ) -> bool {
        use niwoe_ui::{Event, PointerButton};
        let left = PointerButton::Left;
        let (flow, area, x) = match event {
            Event::PointerPress { position, button } if *button == left => match over
                .and_then(|(id, area)| Some((crate::settings_view::flow_of_slider(id)?, area)))
            {
                Some((flow, area)) => (flow, area, position.x),
                None => return false,
            },
            Event::PointerMove { position } => match self.settings.volume_drag {
                Some((flow, area, _)) => (flow, area, position.x),
                None => return false,
            },
            Event::PointerRelease { button, .. } if *button == left => {
                return self.settings.volume_drag.take().is_some();
            }
            _ => return false,
        };
        let percent = niwoe_ui::widget::form_slider::Slider::percent_at(area, x);
        let before = self.settings.volume_drag.replace((flow, area, percent));
        if before.map(|(_, _, percent)| percent) != Some(percent) {
            self.set_page_volume(qh, flow, percent);
        }
        true
    }

    /// An arrow key on the focused slider.
    pub(crate) fn step_volume(
        &mut self,
        qh: &QueueHandle<NiwoeShell>,
        flow: crate::audio::Flow,
        louder: bool) {
        const STEP: u8 = 5;
        let known = self.audio.snapshot.default_of(flow);
        let now = self
            .deck_mutation
            .requested_volume(flow)
            .or(known.and_then(|device| device.volume_percent));
        let Some(now) = now else {
            return;
        };
        let percent = if louder {
            now.saturating_add(STEP).min(100)
        } else {
            now.saturating_sub(STEP)
        };
        self.set_page_volume(qh, flow, percent);
    }

    fn set_page_volume(
        &mut self,
        qh: &QueueHandle<NiwoeShell>,
        flow: crate::audio::Flow,
        percent: u8) {
        self.start_deck_audio(flow, crate::deck_mutation::AudioChange::Volume(percent));
        self.draw_launcher(qh, RepaintReason::Pointer);
    }
}
