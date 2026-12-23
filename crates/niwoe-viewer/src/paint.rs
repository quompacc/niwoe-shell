//! Drawing the controls and messages into buffers of their own.

use crate::app::{App, Shows};
use crate::controls::{Layout, Pen, Rect, Said};
use crate::folder;
use crate::surface::Buffer;

const NOWHERE: Rect = Rect {
    x: 0,
    y: 0,
    w: 0,
    h: 0,
};

impl App {
    pub(crate) fn show_controls(&mut self) {
        let wanted = self.pointer.awake.then(|| self.said());
        if wanted == self.said {
            return;
        }
        let layout = wanted.as_ref().map(Layout::new);
        let parts = layout.as_ref().zip(wanted.as_ref()).map(|(l, said)| {
            let title = self.draw(l.title, |pen, out| pen.title(out, l, said));
            let bar = (l.bar.w > 0)
                .then(|| self.draw(l.bar, |pen, out| pen.bar(out, l, said)))
                .flatten();
            (title, l.title, bar, l.bar)
        });
        let (title, bar) = match parts {
            Some((title, a, bar, b)) => ((title, a), (bar, b)),
            None => ((None, NOWHERE), (None, NOWHERE)),
        };
        for (layer, (buffer, r)) in [(&mut self.title, title), (&mut self.bar, bar)] {
            match &buffer {
                Some(b) => layer.place(Some(b), (r.x, r.y, r.w, r.h), None),
                None => layer.hide(),
            }
            self.retired
                .put(std::mem::replace(&mut layer.shown, buffer));
        }
        self.pointer.layout = layout;
        self.said = wanted;
    }

    fn said(&self) -> Said {
        let percent = match &self.shows {
            Shows::Picture(s) => {
                // Of the file's pixels, also when fewer were kept.
                let kept = f64::from(s.picture.frames[0].raster.w) / f64::from(s.picture.size.0);
                Some((s.view.factor() * kept * 100.0).round() as u32)
            }
            _ => None,
        };
        Said {
            name: self
                .files
                .get(self.at)
                .map(|f| folder::name(f))
                .unwrap_or_default(),
            place: (self.files.len() > 1).then_some((self.at + 1, self.files.len())),
            percent,
            window: self.size,
            fullscreen: self.now.fullscreen,
            hover: self.pointer.hover,
            pressed: self.pointer.held.is_some(),
        }
    }

    /// A buffer for `at` at the output's scale, drawn by `paint`.
    pub(crate) fn draw(
        &self,
        at: Rect,
        paint: impl FnOnce(&Pen, &mut tiny_skia::PixmapMut),
    ) -> Option<Buffer> {
        let scale = niwoe_ui::Scale::from_steps(self.scale.steps());
        let _scale = niwoe_ui::scale::enter(scale);
        let (w, h) = (at.w.max(1) as u32, at.h.max(1) as u32);
        let mut buffer = Buffer::new(&self.wl, scale.len(w), scale.len(h))?;
        let pen = Pen {
            style: &self.style,
            square: self.square,
            at,
        };
        let mut canvas = niwoe_ui::scale::canvas(buffer.bytes(), w, h)?;
        paint(&pen, &mut canvas);
        for px in buffer.bytes().as_chunks_mut::<4>().0 {
            px.swap(0, 2);
        }
        Some(buffer)
    }
}
