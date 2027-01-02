use crate::settings_view::SliderOf;

impl NiwoeShell {
    /// Dragging a slider of the settings. `over` is the widget under the
    /// pointer and where it is. True when nothing else is to act on the
    /// event.
    pub(crate) fn drag_slider(
        &mut self,
        qh: &QueueHandle<NiwoeShell>,
        event: &niwoe_ui::Event,
        over: Option<(&str, niwoe_ui::Rect)>,
    ) -> bool {
        use niwoe_ui::{Event, PointerButton};
        let left = PointerButton::Left;
        let (of, area, x) = match event {
            Event::PointerPress { position, button } if *button == left => match over
                .and_then(|(id, area)| Some((crate::settings_view::slider_of(id)?, area)))
            {
                Some((of, area)) => (of, area, position.x),
                None => return false,
            },
            Event::PointerMove { position } => match self.settings.slider_drag {
                Some((of, area, _)) => (of, area, position.x),
                None => return false,
            },
            Event::PointerRelease { button, .. } if *button == left => {
                return self.settings.slider_drag.take().is_some();
            }
            _ => return false,
        };
        let percent = niwoe_ui::widget::form_slider::Slider::percent_at(area, x);
        let before = self.settings.slider_drag.replace((of, area, percent));
        if before.map(|(_, _, percent)| percent) != Some(percent) {
            self.set_slider(qh, of, percent);
        }
        true
    }

    /// An arrow key on the focused slider.
    pub(crate) fn step_slider(&mut self, qh: &QueueHandle<NiwoeShell>, of: SliderOf, more: bool) {
        const STEP: u8 = 5;
        let now = match of {
            SliderOf::Volume(flow) => {
                let known = self.audio.snapshot.default_of(flow);
                self.deck_mutation
                    .requested_volume(flow)
                    .or(known.and_then(|device| device.volume_percent))
            }
            SliderOf::Brightness => self.power.brightness,
        };
        let Some(now) = now else {
            return;
        };
        let percent = if more {
            now.saturating_add(STEP).min(100)
        } else {
            now.saturating_sub(STEP)
        };
        self.set_slider(qh, of, percent);
    }

    fn set_slider(&mut self, qh: &QueueHandle<NiwoeShell>, of: SliderOf, percent: u8) {
        match of {
            SliderOf::Volume(flow) => self.turn_volume(flow, percent),
            SliderOf::Brightness => self.turn_brightness(percent),
        }
        self.draw_settings(qh, RepaintReason::Pointer);
    }
}
