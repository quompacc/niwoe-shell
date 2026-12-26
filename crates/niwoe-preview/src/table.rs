//! Tables of a page.

use niwoe_scene::kit::Rect;

use crate::app::M;
use crate::faces::Face;
use crate::mark::{Runs, Side};
use crate::page::{Setter, Shape, Style, BODY};

impl Setter<'_> {
    pub fn table(&mut self, sides: &[Side], rows: &[Vec<Runs>], x: f32, room: f32) {
        let columns = sides.len().max(1);
        let pad = 2.0 * M.cell_side as f32;
        let mut wants = vec![0.0f32; columns];
        for (i, row) in rows.iter().enumerate() {
            for (cell, want) in row.iter().zip(&mut wants) {
                let face = if i == 0 { Face::Strong } else { Face::Body };
                let text: String = cell.iter().map(|r| r.text.as_str()).collect();
                // Half a pixel more, so that rounding breaks no word.
                *want = want.max(self.faces.width(face, &text, M.body) * 1.04 + pad + 1.0);
            }
        }
        let widths = shares(&wants, room);
        for (i, row) in rows.iter().enumerate() {
            if i == 0 && row.iter().all(Vec::is_empty) {
                // A table without a head: a line above it closes it.
                let wide = widths.iter().sum();
                let line = Rect::new(x, self.y, wide, 1.0);
                self.page.shapes.push(Shape::Line(line));
                self.y += 1.0;
                continue;
            }
            let top = self.y;
            let slot = self.page.shapes.len();
            if i == 0 {
                self.page.shapes.push(Shape::Head(Rect::default()));
            }
            let style = Style {
                strong: i == 0,
                ..BODY
            };
            let (mut left, mut bottom) = (x, top);
            for (c, width) in widths.iter().enumerate() {
                self.y = top + M.cell_pad as f32;
                let none = Runs::new();
                let cell = row.get(c).unwrap_or(&none);
                let inner = (width - pad).max(20.0);
                let side = sides.get(c).copied().unwrap_or(Side::Left);
                self.text(cell, left + pad / 2.0, inner, style, side);
                bottom = bottom.max(self.y + M.cell_pad as f32);
                left += width;
            }
            self.y = bottom;
            let area = Rect::new(x, top, left - x, bottom - top);
            if i == 0 {
                self.page.shapes[slot] = Shape::Head(area);
            } else {
                let line = Rect::new(x, bottom - 1.0, left - x, 1.0);
                self.page.shapes.push(Shape::Line(line));
            }
        }
    }
}

/// Widths of columns that want `wants`: narrow ones get it, the wide ones
/// share what is left.
pub fn shares(wants: &[f32], room: f32) -> Vec<f32> {
    if wants.iter().sum::<f32>() <= room {
        return wants.to_vec();
    }
    let (mut left, mut open) = (room, wants.len());
    let mut out = vec![None; wants.len()];
    loop {
        let fair = left / open.max(1) as f32;
        let fits = (0..wants.len()).find(|i| out[*i].is_none() && wants[*i] <= fair);
        match fits {
            Some(i) => {
                out[i] = Some(wants[i]);
                left -= wants[i];
                open -= 1;
            }
            None => return out.into_iter().map(|w| w.unwrap_or(fair)).collect(),
        }
    }
}
