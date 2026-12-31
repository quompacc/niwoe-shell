//! The columns of a list, whose widths the user pulls with the pointer: by
//! the edge between two heads, as in every table.

use niwoe_tokens::Palette;
use tiny_skia::PixmapMut;

use crate::kit::{hairline, round_fill, Rect};

/// No column gets narrower than this.
pub const LEAST: f32 = 56.0;
/// How far beside an edge it can still be taken.
const NEAR: f32 = 6.0;

/// An edge being pulled: which one, from where, and how wide all columns
/// were then. Going back with the pointer brings the old widths back.
#[derive(Debug, Clone, PartialEq)]
pub struct Pull {
    pub edge: usize,
    from: f32,
    before: Vec<f32>,
}

impl Pull {
    pub fn new(edge: usize, x: f32, widths: Vec<f32>) -> Pull {
        Pull {
            edge,
            from: x,
            before: widths,
        }
    }

    /// The widths with the pointer at `x`; the first column keeps `first`.
    pub fn at(&self, x: f32, first: f32) -> Vec<f32> {
        let mut widths = self.before.clone();
        shift(&mut widths, first, self.edge, (x - self.from).round());
        widths
    }
}

/// Move the edge after column `edge` by `by`: one side grows, the other gives
/// way, the nearest column first. All together stay as wide as they were.
fn shift(widths: &mut [f32], first: f32, edge: usize, by: f32) {
    if edge + 1 >= widths.len() {
        return;
    }
    let least = |i: usize| if i == 0 { first } else { LEAST };
    let mut left = by.abs();
    let mut give = |i: usize, w: &mut f32| {
        let part = (*w - least(i)).max(0.0).min(left);
        *w -= part;
        left -= part;
    };
    let grows = if by > 0.0 {
        for (i, w) in widths.iter_mut().enumerate().skip(edge + 1) {
            give(i, w);
        }
        edge
    } else {
        for (i, w) in widths.iter_mut().enumerate().take(edge + 1).rev() {
            give(i, w);
        }
        edge + 1
    };
    widths[grows] += by.abs() - left;
}

/// The edge at `x`.
pub fn edge_at(edges: impl IntoIterator<Item = f32>, x: f32) -> Option<usize> {
    edges.into_iter().position(|edge| (edge - x).abs() <= NEAR)
}

/// The edges in the row of the heads; `hot` is under the pointer.
pub fn draw_edges(
    out: &mut PixmapMut,
    p: Palette,
    heads: Rect,
    edges: impl IntoIterator<Item = f32>,
    hot: Option<usize>,
) {
    for (i, x) in edges.into_iter().enumerate() {
        let wide = if hot == Some(i) { 2.0 } else { 1.0 };
        let h = (heads.h * 0.5).round();
        let y = (heads.y + (heads.h - h) / 2.0).round();
        let line = Rect::new((heads.x + x - wide / 2.0).round(), y, wide, h);
        if hot == Some(i) {
            round_fill(out, line, 0.0, p.accent);
        } else {
            hairline(out, p, line);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_side_grows_by_what_the_other_gives() {
        let pull = Pull::new(0, 300.0, vec![300.0, 150.0, 100.0]);
        assert_eq!(pull.at(350.0, 200.0), [350.0, 100.0, 100.0]);
        // The nearest first, then the next one, and then it stops.
        assert_eq!(pull.at(410.0, 200.0), [410.0, LEAST, 84.0]);
        assert_eq!(pull.at(900.0, 200.0), [438.0, LEAST, LEAST]);
        // Back again, and to the other side.
        assert_eq!(pull.at(300.0, 200.0), [300.0, 150.0, 100.0]);
        assert_eq!(pull.at(0.0, 200.0), [200.0, 250.0, 100.0]);
        let pull = Pull::new(1, 0.0, vec![300.0, 150.0, 100.0]);
        assert_eq!(pull.at(-120.0, 200.0), [274.0, LEAST, 220.0]);
        assert_eq!(pull.at(20.0, 200.0), [300.0, 170.0, 80.0]);
    }

    #[test]
    fn an_edge_is_taken_from_both_sides() {
        let edges = [100.0, 200.0];
        assert_eq!(edge_at(edges, 95.0), Some(0));
        assert_eq!(edge_at(edges, 205.0), Some(1));
        assert_eq!(edge_at(edges, 150.0), None);
        // The last column has no edge behind it.
        let mut widths = [100.0, 100.0];
        shift(&mut widths, 50.0, 1, 30.0);
        assert_eq!(widths, [100.0, 100.0]);
    }
}
