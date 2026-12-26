//! Where the picture lies: the window's size for a picture, the part of it
//! that shows and where, zoom and movement. Pure arithmetic.

use niwoe_tokens::Viewer;

const V: Viewer = Viewer::DEFAULT;

/// What decides the window's size when a picture opens.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Room {
    /// Physical pixels per logical one.
    pub scale: f64,
    /// The screen without the bar (0: unknown).
    pub bounds: (i32, i32),
    /// The longer side the user gave the window by dragging.
    pub chosen: Option<i32>,
    /// The window is as large as the compositor says (fullscreen).
    pub fixed: Option<(i32, i32)>,
}

impl Room {
    /// The window for a picture `natural` logical pixels large.
    pub fn window(&self, natural: (f64, f64)) -> (i32, i32) {
        if let Some(size) = self.fixed {
            return size;
        }
        let (w, h) = (natural.0.max(1.0), natural.1.max(1.0));
        let mut k = match self.chosen {
            Some(side) => f64::from(side) / w.max(h),
            None => 1.0,
        };
        // Small pictures grow until the controls fit on them.
        k = k.max(least(w, h));
        for (bound, side) in [(self.bounds.0, w), (self.bounds.1, h)] {
            if bound > 0 {
                k = k.min(f64::from(bound) * V.screen_share / side);
            }
        }
        // Rounding must not leave a line beside the picture.
        let size = |side: f64, min: i32| ((side * k).round() as i32).max(min);
        (size(w, V.min_width), size(h, V.min_height))
    }
}

/// The scale at which a picture is as large as the smallest window, without
/// a rim beside it.
fn least(w: f64, h: f64) -> f64 {
    (f64::from(V.min_width) / w).max(f64::from(V.min_height) / h)
}

/// Which edges a drag moves: -1 left/top, 1 right/bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Grip {
    pub x: i8,
    pub y: i8,
}

impl Grip {
    /// The grip under (`x`, `y`) in a window of `size`.
    pub fn at(x: f64, y: f64, size: (i32, i32)) -> Option<Grip> {
        let side = |at: f64, len: i32, reach: i32| {
            if at < f64::from(reach) {
                -1
            } else if at >= f64::from(len - reach) {
                1
            } else {
                0
            }
        };
        let corner = Grip {
            x: side(x, size.0, V.corner),
            y: side(y, size.1, V.corner),
        };
        if corner.x != 0 && corner.y != 0 {
            return Some(corner);
        }
        let edge = Grip {
            x: side(x, size.0, V.edge),
            y: side(y, size.1, V.edge),
        };
        (edge != Grip::default()).then_some(edge)
    }
}

/// The window for the size the compositor offers, in the shape of the
/// picture. A dragged edge leads; a corner follows whichever side went
/// further; without a drag the picture stays within the offer.
pub fn follow(natural: (f64, f64), offer: (i32, i32), grip: Option<Grip>) -> (i32, i32) {
    let (w, h) = (natural.0.max(1.0), natural.1.max(1.0));
    let (kx, ky) = (f64::from(offer.0) / w, f64::from(offer.1) / h);
    let k = match grip {
        Some(Grip { y: 0, .. }) => kx,
        Some(Grip { x: 0, .. }) => ky,
        Some(_) => kx.max(ky),
        None => kx.min(ky),
    };
    let k = if grip.is_some() {
        k.max(least(w, h))
    } else {
        k
    };
    (
        ((w * k).round() as i32).max(V.min_width),
        ((h * k).round() as i32).max(V.min_height),
    )
}

/// The part of the picture that shows (`source`, in its pixels) and where
/// (`area`, logical, in the window).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placed {
    pub area: (i32, i32, i32, i32),
    pub source: (f64, f64, f64, f64),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    /// The picture's size in its pixels.
    pub image: (f64, f64),
    /// The window, logical.
    pub window: (i32, i32),
    pub scale: f64,
    /// Screen pixels per picture pixel; `None` fits the window.
    zoom: Option<f64>,
    /// The picture's pixel in the middle of the window.
    centre: (f64, f64),
}

impl View {
    pub fn new(image: (u32, u32), window: (i32, i32), scale: f64) -> View {
        let image = (f64::from(image.0.max(1)), f64::from(image.1.max(1)));
        View {
            image,
            window,
            scale,
            zoom: None,
            centre: (image.0 / 2.0, image.1 / 2.0),
        }
    }

    fn fit(&self) -> f64 {
        let k = |len: i32, side: f64| f64::from(len.max(1)) * self.scale / side;
        k(self.window.0, self.image.0).min(k(self.window.1, self.image.1))
    }

    /// Screen pixels per picture pixel.
    pub fn factor(&self) -> f64 {
        self.zoom.unwrap_or_else(|| self.fit())
    }

    pub fn zoomed(&self) -> bool {
        self.zoom.is_some()
    }

    pub fn resize(&mut self, window: (i32, i32), scale: f64) {
        self.window = window;
        self.scale = scale;
        if self.zoom.is_some_and(|k| k <= self.fit()) {
            self.zoom = None;
        }
        self.hold();
    }

    pub fn fit_window(&mut self) {
        self.zoom = None;
        self.centre = (self.image.0 / 2.0, self.image.1 / 2.0);
    }

    /// Zoom by `by`; the picture stays put under `at` (logical).
    pub fn zoom_by(&mut self, by: f64, at: (f64, f64)) {
        self.zoom_to(self.factor() * by, at);
    }

    pub fn zoom_to(&mut self, factor: f64, at: (f64, f64)) {
        let fit = self.fit();
        let k = factor.min(V.zoom_max.max(fit));
        if k <= fit * 1.001 {
            self.fit_window();
            return;
        }
        let p = self.placed();
        let under = |at: f64, start: i32, len: i32, from: f64, part: f64| {
            from + ((at - f64::from(start)) / f64::from(len.max(1))).clamp(0.0, 1.0) * part
        };
        let x = under(at.0, p.area.0, p.area.2, p.source.0, p.source.2);
        let y = under(at.1, p.area.1, p.area.3, p.source.1, p.source.3);
        self.zoom = Some(k);
        let off = |at: f64, len: i32| (at - f64::from(len) / 2.0) * self.scale / k;
        self.centre = (x - off(at.0, self.window.0), y - off(at.1, self.window.1));
        self.hold();
    }

    /// Drag the zoomed picture by logical pixels.
    pub fn pan(&mut self, dx: f64, dy: f64) {
        let k = self.factor();
        self.centre.0 -= dx * self.scale / k;
        self.centre.1 -= dy * self.scale / k;
        self.hold();
    }

    /// Keep the picture's edges at or outside the window's.
    fn hold(&mut self) {
        let k = self.factor();
        let hold = |centre: f64, image: f64, len: i32| {
            let half = f64::from(len) * self.scale / k / 2.0;
            if half * 2.0 >= image {
                image / 2.0
            } else {
                centre.clamp(half, image - half)
            }
        };
        self.centre = (
            hold(self.centre.0, self.image.0, self.window.0),
            hold(self.centre.1, self.image.1, self.window.1),
        );
    }

    pub fn placed(&self) -> Placed {
        let k = self.factor();
        let axis = |image: f64, centre: f64, len: i32| {
            let shown = image * k / self.scale;
            // Within a pixel and a half it fills the window: rounding only.
            if shown > f64::from(len) - 1.5 {
                let part = (f64::from(len) * self.scale / k).min(image);
                let from = (centre - part / 2.0).clamp(0.0, image - part);
                (0, len.max(1), from, part)
            } else {
                let shown = (shown.round() as i32).max(1);
                ((len - shown) / 2, shown, 0.0, image)
            }
        };
        let (x, w, sx, sw) = axis(self.image.0, self.centre.0, self.window.0);
        let (y, h, sy, sh) = axis(self.image.1, self.centre.1, self.window.1);
        Placed {
            area: (x, y, w, h),
            source: (sx, sy, sw, sh),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room() -> Room {
        Room {
            scale: 1.5,
            bounds: (2560, 1396),
            chosen: None,
            fixed: None,
        }
    }

    #[test]
    fn a_picture_opens_at_its_size_within_the_screen() {
        assert_eq!(room().window((900.0, 600.0)), (900, 600));
        let (w, h) = room().window((6000.0, 4000.0));
        assert_eq!(h, (1396.0_f64 * V.screen_share).round() as i32);
        assert!((f64::from(w) / f64::from(h) - 1.5).abs() < 0.002);
        // Small ones grow until the controls have room, in their shape.
        for small in [(16.0, 16.0), (320.0, 240.0), (200.0, 300.0)] {
            let (w, h) = room().window(small);
            assert!(w >= V.min_width && h >= V.min_height);
            assert!((f64::from(w) / f64::from(h) - small.0 / small.1).abs() < 0.01);
        }
        let corner = Some(Grip { x: 1, y: 1 });
        assert_eq!(follow((320.0, 240.0), (50, 50), corner), (400, 300));
        let fixed = Room {
            fixed: Some((2560, 1440)),
            ..room()
        };
        assert_eq!(fixed.window((100.0, 900.0)), (2560, 1440));
        let chosen = Room {
            chosen: Some(1000),
            ..room()
        };
        assert_eq!(chosen.window((4000.0, 2000.0)), (1000, 500));
    }

    #[test]
    fn the_window_keeps_the_shape_of_the_picture() {
        let n = (3000.0, 2000.0);
        let corner = Grip { x: 1, y: 1 };
        assert_eq!(follow(n, (900, 500), Some(corner)), (900, 600));
        assert_eq!(follow(n, (900, 500), None), (750, 500));
        assert_eq!(follow(n, (900, 500), Some(Grip { x: 1, y: 0 })), (900, 600));
        assert_eq!(follow(n, (900, 500), Some(Grip { x: 0, y: 1 })), (750, 500));
    }

    #[test]
    fn corners_reach_further_than_edges() {
        let size = (800, 600);
        assert_eq!(Grip::at(20.0, 20.0, size), Some(Grip { x: -1, y: -1 }));
        assert_eq!(Grip::at(799.0, 300.0, size), Some(Grip { x: 1, y: 0 }));
        assert_eq!(Grip::at(20.0, 300.0, size), None);
        assert_eq!(Grip::at(400.0, 300.0, size), None);
    }

    #[test]
    fn a_fitting_picture_fills_the_window_to_the_last_pixel() {
        for image in [(6000, 4000), (4031, 3024), (1001, 667)] {
            let natural = (f64::from(image.0), f64::from(image.1));
            let window = room().window(natural);
            let p = View::new(image, window, 1.5).placed();
            assert_eq!(p.area, (0, 0, window.0, window.1), "{image:?}");
        }
    }

    #[test]
    fn a_picture_of_another_shape_lies_in_the_middle() {
        let p = View::new((1000, 1000), (2000, 1000), 1.0).placed();
        assert_eq!(p.area, (500, 0, 1000, 1000));
        assert_eq!(p.source, (0.0, 0.0, 1000.0, 1000.0));
    }

    #[test]
    fn zooming_keeps_the_point_under_the_pointer() {
        let mut v = View::new((4000, 3000), (800, 600), 1.0);
        let at = (200.0, 150.0);
        let point = |v: &View| {
            let p = v.placed();
            (
                p.source.0 + at.0 / 800.0 * p.source.2,
                p.source.1 + at.1 / 600.0 * p.source.3,
            )
        };
        let before = point(&v);
        for _ in 0..5 {
            v.zoom_by(1.2, at);
            let now = point(&v);
            assert!((now.0 - before.0).abs() < 0.01 && (now.1 - before.1).abs() < 0.01);
        }
        assert!(v.zoomed());
        for _ in 0..9 {
            v.zoom_by(1.0 / 1.2, (799.0, 599.0));
        }
        assert!(!v.zoomed());
        assert_eq!(v.placed().source, (0.0, 0.0, 4000.0, 3000.0));
    }

    #[test]
    fn the_source_never_leaves_the_picture() {
        let mut v = View::new((4000, 3000), (800, 600), 1.5);
        v.zoom_to(2.0, (790.0, 10.0));
        for step in [(-9000.0, 9000.0), (9000.0, -9000.0), (13.3, -7.7)] {
            v.pan(step.0, step.1);
            let (x, y, w, h) = v.placed().source;
            assert!(x >= 0.0 && y >= 0.0 && x + w <= 4000.0 && y + h <= 3000.0);
        }
        // A larger window that holds the whole picture ends the zoom.
        v.resize((8000, 6000), 1.5);
        assert!(!v.zoomed());
    }
}
