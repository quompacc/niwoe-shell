//! Drawing the bar and messages into buffers of their own.

use niwoe_scene::Style;

use crate::faces::Faces;
use crate::picture::app::{App, Shows};
use crate::picture::controls::{bar, Layout, Said};
use crate::picture::folder;
use crate::picture::surface::Buffer;
use crate::picture::wl::Wl;

impl App {
    /// The user chose another look.
    pub fn restyle(&mut self, style: Style, faces: Option<Faces>) {
        self.style = style;
        if let Some(faces) = faces {
            self.faces = faces;
        }
        self.said = None;
        if matches!(self.shows, Shows::Note) {
            self.attach();
        }
        self.show();
    }

    pub(crate) fn show_controls(&mut self) {
        let wanted = self.pointer.awake.then(|| self.said());
        if wanted == self.said {
            return;
        }
        let layout = wanted.as_ref().map(Layout::new);
        let mut buffer = None;
        if let (Some(layout), Some(said)) = (&layout, &wanted) {
            let at = layout.surface(self.size);
            let (style, faces) = (&self.style, &mut self.faces);
            buffer = drawn(&self.wl, self.scale.steps(), (at.2, at.3), |out| {
                bar(out, layout, said, style, faces)
            });
            if let Some(b) = &buffer {
                self.bar.place(Some(b), at, None);
            }
        }
        if buffer.is_none() {
            self.bar.hide();
        }
        self.retired
            .put(std::mem::replace(&mut self.bar.shown, buffer));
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
            frame: self.now.frame,
            name: self
                .files
                .get(self.at)
                .map(|f| folder::name(f))
                .unwrap_or_default(),
            place: (self.files.len() > 1).then_some((self.at + 1, self.files.len())),
            percent,
            window: self.size,
            hover: self.pointer.hover,
            pressed: self.pointer.held.is_some(),
        }
    }
}

/// A buffer for `size` at the output's scale, drawn by `paint`.
pub(crate) fn drawn(
    wl: &Wl,
    steps: u32,
    size: (i32, i32),
    paint: impl FnOnce(&mut tiny_skia::PixmapMut),
) -> Option<Buffer> {
    let scale = niwoe_ui::Scale::from_steps(steps);
    let _scale = niwoe_ui::scale::enter(scale);
    let (w, h) = (size.0.max(1) as u32, size.1.max(1) as u32);
    let mut buffer = Buffer::new(wl, scale.len(w), scale.len(h))?;
    let mut canvas = niwoe_ui::scale::canvas(buffer.bytes(), w, h)?;
    paint(&mut canvas);
    for px in buffer.bytes().as_chunks_mut::<4>().0 {
        px.swap(0, 2);
    }
    Some(buffer)
}
