// The running screen recording in the right island: a soft red pill with
// a red dot, the time so far and a stop square. It sits where the camera
// was and has its id, so a click ends the recording like Print does.

const REC: niwoe_tokens::Screenshot = niwoe_tokens::Screenshot::DEFAULT;

struct RecordingMark {
    /// "0:42", "12:05", "1:02:03".
    time: Box<str>,
    width: i32,
}

impl RecordingMark {
    fn new(seconds: u32) -> Self {
        let time = recording_time(seconds).into_boxed_str();
        let width = 2 * REC.record_pad
            + REC.record_dot
            + REC.record_gap
            + measure_text(&time, FONT_SIZE).0
            + REC.record_gap
            + REC.record_stop;
        Self { time, width }
    }
}

/// Minutes and seconds, with hours once there are any.
fn recording_time(seconds: u32) -> String {
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

impl Widget for RecordingMark {
    fn id(&self) -> Option<&'static str> {
        Some("panel-screenshot")
    }

    fn style(&self) -> WidgetStyle {
        WidgetStyle {
            size: UiSize {
                width: ui_length(self.width as f32),
                height: ui_length(CHIP_H as f32),
            },
            flex_shrink: 0.0,
            ..Default::default()
        }
    }

    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, state: WidgetState) {
        let red = theme.palette.error;
        let soft = match state {
            WidgetState::Idle => REC.record_soft_alpha,
            _ => REC.record_soft_alpha.saturating_mul(2),
        };
        if let Some(path) = rounded_rect_path(area, area.height / 2) {
            paint_fill(canvas, &path, Color::rgba(red.r, red.g, red.b, soft));
        }
        let cy = area.y + area.height / 2;
        let mut x = area.x + REC.record_pad;
        let dot = Rect {
            x,
            y: cy - REC.record_dot / 2,
            width: REC.record_dot,
            height: REC.record_dot,
        };
        if let Some(path) = rounded_rect_path(dot, REC.record_dot / 2) {
            paint_fill(canvas, &path, red);
        }
        x += REC.record_dot + REC.record_gap;
        paint_text(
            canvas,
            &self.time,
            x,
            cy + theme.spacing.xs,
            FONT_SIZE,
            theme.palette.text,
        );
        let stop = Rect {
            x: area.x + area.width - REC.record_pad - REC.record_stop,
            y: cy - REC.record_stop / 2,
            width: REC.record_stop,
            height: REC.record_stop,
        };
        if let Some(path) = rounded_rect_path(stop, niwoe_tokens::Radius::DEFAULT.sm / 2) {
            paint_fill(canvas, &path, theme.palette.text);
        }
    }
}

#[cfg(test)]
mod recording_tests {
    use super::*;

    #[test]
    fn the_time_reads_like_a_clock() {
        assert_eq!(recording_time(0), "0:00");
        assert_eq!(recording_time(42), "0:42");
        assert_eq!(recording_time(725), "12:05");
        assert_eq!(recording_time(3723), "1:02:03");
    }

    #[test]
    fn the_mark_is_the_camera_while_recording() {
        let mark = RecordingMark::new(5);
        assert_eq!(mark.id(), Some("panel-screenshot"));
        assert!(mark.width > 2 * REC.record_pad + REC.record_dot + REC.record_stop);
    }
}

#[cfg(test)]
mod recording_bar_tests {
    use crate::panel_view::tests::render_buttons;
    use super::*;

    #[test]
    fn a_recording_shows_in_the_bar_without_the_camera_module() {
        let has = |open| {
            let (_, zones, _) = render_buttons(open, WidgetState::Idle);
            zones
                .iter()
                .any(|z| z.id.as_deref() == Some("panel-screenshot"))
        };
        assert!(!has(OpenButtons::default()));
        assert!(has(OpenButtons {
            recording: Some(42),
            ..OpenButtons::default()
        }));
    }
}
