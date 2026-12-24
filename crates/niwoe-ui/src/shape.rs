//! The shape of a rounded card as rectangles, for Wayland regions: what a
//! compositor blurs behind the glass, or where it takes clicks.

/// The rectangles `(x, y, w, h)` of a `w`×`h` shape with corners of radius
/// `r` (none in the compact layout): the straight middle plus a one-pixel row per corner line.
pub fn rounded_rects(w: i32, h: i32, r: i32) -> impl Iterator<Item = (i32, i32, i32, i32)> {
    let r = niwoe_tokens::corners::radius(r).clamp(0, w.min(h) / 2);
    let middle = std::iter::once((0, r, w, h - 2 * r));
    let corners = (0..r).flat_map(move |i| {
        let dy = r as f32 - i as f32 - 0.5;
        let inset = r - ((r * r) as f32 - dy * dy).max(0.0).sqrt().round() as i32;
        [
            (inset, i, w - 2 * inset, 1),
            (inset, h - 1 - i, w - 2 * inset, 1),
        ]
    });
    middle.chain(corners).filter(|&(_, _, w, h)| w > 0 && h > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rounded_shape_steps_inwards_at_the_corners() {
        let rects: Vec<_> = rounded_rects(40, 30, 8).collect();
        assert_eq!(rects[0], (0, 8, 40, 14));
        assert_eq!(rects.len(), 1 + 2 * 8);
        assert!(rects[1].0 > rects[rects.len() - 2].0);
        assert_eq!(rounded_rects(10, 8, 0).collect::<Vec<_>>(), [(0, 0, 10, 8)]);
    }
}
