//! Draws a body with the processor alone. First every triangle leaves its
//! number and depth in the dots it covers, then only the dots in sight get
//! their light. All threads work on it, each on strips of the picture.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use niwoe_tokens::Color;
use tiny_skia::{IntSize, Pixmap};

use crate::solid::{dot, unit, unpack, Point, Solid};

/// Distance of the eye, in radii of the body.
const FAR: f32 = 5.0;
/// Parts of a dot corners are rounded to.
const FINE: i32 = 256;
/// Strips for each thread: a full one does not hold up the others.
const STRIPS: usize = 4;
const THREADS: usize = 16;
/// No triangle there.
const NONE: u32 = u32::MAX;

/// Where the lights stand as the eye sees it: to the right, up, nearer.
const KEY: Point = [-0.62, 0.66, 0.42];
const FILL: Point = [0.60, 0.00, 0.80];
const EYE: Point = [0.0, 0.0, 1.0];
/// Strength of the lights, of what comes from everywhere, of the shine.
const KEY_LIGHT: f32 = 0.56;
const FILL_LIGHT: f32 = 0.16;
const EYE_LIGHT: f32 = 0.30;
const SKY: f32 = 0.30;
const SHINE: f32 = 0.10;

/// How the body is looked at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    /// Turned around its upright axis, then tilted, in radians.
    pub turn: f32,
    pub tilt: f32,
    pub zoom: f32,
    /// Its middle from that of the window, in logical pixels.
    pub shift: (f32, f32),
}

/// A picture to be drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shot {
    pub view: View,
    /// Dots of the picture.
    pub size: (u32, u32),
    /// Radius of the body and its middle, in dots.
    pub radius: f32,
    pub middle: (f32, f32),
    /// Each dot is made of this many by as many.
    pub smooth: u32,
}

#[derive(Clone, Copy, Default)]
struct Corner {
    x: i32,
    y: i32,
    /// The larger, the nearer.
    near: f32,
}

/// What stays from picture to picture, so that nothing is made anew.
#[derive(Default)]
pub struct Room {
    corners: Vec<Corner>,
    depth: Vec<f32>,
    ids: Vec<u32>,
    /// For each part of the triangles: which touch each strip.
    lists: Vec<Vec<Vec<u32>>>,
}

/// Right, up and to the eye, for a body that stands upright.
fn turned(p: Point, turn: (f32, f32), tilt: (f32, f32)) -> Point {
    let (sin, cos) = turn;
    let (x, y, z) = (p[0] * cos - p[1] * sin, p[0] * sin + p[1] * cos, p[2]);
    let (sin, cos) = tilt;
    [x, z * cos + y * sin, z * sin - y * cos]
}

/// How far the body reaches from its middle, seen from `view`.
pub fn reach(solid: &Solid, view: &View) -> f32 {
    let (turn, tilt) = (view.turn.sin_cos(), view.tilt.sin_cos());
    let far = |p: &Point| {
        let [x, y, z] = turned(*p, turn, tilt);
        x.abs().max(y.abs()) * FAR / (FAR - z)
    };
    solid.points.iter().map(far).fold(0.0, f32::max)
}

fn threads() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get().min(THREADS))
}

/// Give every item to one of the threads; the first error ends it.
fn share<T: Send>(items: impl Iterator<Item = T> + Send, work: impl Fn(T) + Sync) {
    let items = Mutex::new(items);
    let run = || loop {
        let next = items.lock().unwrap_or_else(|e| e.into_inner()).next();
        match next {
            Some(item) => work(item),
            None => return,
        }
    };
    std::thread::scope(|s| {
        for _ in 1..threads() {
            s.spawn(run);
        }
        run();
    });
}

/// `None` when `stop` was set meanwhile.
pub fn draw(
    solid: &Solid,
    shot: &Shot,
    ink: Color,
    room: &mut Room,
    stop: &AtomicBool,
) -> Option<Pixmap> {
    let (width, height) = shot.size;
    let size = IntSize::from_wh(width, height)?;
    let smooth = shot.smooth.max(1) as usize;
    let (w, h) = (width as usize * smooth, height as usize * smooth);
    let (turn, tilt) = (shot.view.turn.sin_cos(), shot.view.tilt.sin_cos());

    let by = smooth as f32;
    let radius = shot.radius * by;
    let (mx, my) = (shot.middle.0 * by, shot.middle.1 * by);
    room.corners.resize(solid.points.len(), Corner::default());
    let part = 1 << 14;
    let places = solid.points.chunks(part).zip(room.corners.chunks_mut(part));
    share(places, |(points, corners)| {
        for (p, c) in points.iter().zip(corners) {
            let [x, y, z] = turned(*p, turn, tilt);
            let near = FAR / (FAR - z);
            // Far outside it stays far outside, and in range.
            let place = |v: f32| (v.clamp(-4e6, 4e6) * FINE as f32) as i32;
            *c = Corner {
                x: place(mx + x * radius * near),
                y: place(my - y * radius * near),
                near,
            };
        }
    });

    // Whole rows of the picture, so that no dot belongs to two strips.
    let rows = (height as usize).div_ceil(threads() * STRIPS).max(1);
    let high = rows * smooth;
    let strips = (height as usize).div_ceil(rows);
    let part = solid.faces.len().div_ceil(threads() * STRIPS).max(1 << 12);
    let parts = solid.faces.len().div_ceil(part);
    room.lists.resize_with(parts, Vec::new);
    let corners = &room.corners;
    let faces = solid.faces.chunks(part).enumerate();
    share(faces.zip(&mut room.lists), |((nth, faces), lists)| {
        lists.resize_with(strips, Vec::new);
        lists.iter_mut().for_each(Vec::clear);
        for (i, face) in faces.iter().enumerate() {
            let [a, b, c] = face.map(|i| corners[i as usize]);
            let (left, right) = dots(a.x, b.x, c.x);
            let (top, low) = dots(a.y, b.y, c.y);
            let (left, right) = (left.max(0), right.min(w as i32 - 1));
            let (top, low) = (top.max(0), low.min(h as i32 - 1));
            if left > right || top > low {
                continue;
            }
            for list in &mut lists[top as usize / high..=low as usize / high] {
                list.push((nth * part + i) as u32);
            }
        }
    });
    if stop.load(Ordering::Relaxed) {
        return None;
    }

    room.depth.resize(w * h, 0.0);
    room.ids.resize(w * h, NONE);
    let mut data = vec![0; width as usize * height as usize * 4];
    let lists = &room.lists;
    let strips = room
        .depth
        .chunks_mut(w * high)
        .zip(room.ids.chunks_mut(w * high))
        .zip(data.chunks_mut(width as usize * 4 * rows))
        .enumerate();
    share(strips, |(nth, ((depth, ids), out))| {
        if stop.load(Ordering::Relaxed) {
            return;
        }
        depth.fill(0.0);
        ids.fill(NONE);
        let mut strip = Strip {
            top: (nth * high) as i32,
            width: w,
            depth,
            ids,
        };
        for id in lists.iter().flat_map(|l| &l[nth]) {
            let face = solid.faces[*id as usize].map(|i| corners[i as usize]);
            strip.cover(*id, face);
        }
        let light = |x: usize, y: usize, id: u32| {
            let face = solid.faces[id as usize].map(|i| corners[i as usize]);
            let normals = solid.normals[id as usize];
            let n = between(face, normals, x as i32, y as i32 + strip.top);
            let n = turned(n, turn, tilt);
            // The inner side of an open body has its light, too: which one
            // is seen tells the order of its corners.
            let n = if around(face) > 0 { n.map(|v| -v) } else { n };
            lit(n, ink)
        };
        for (i, dot) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let (x, y) = (i % width as usize * smooth, i / width as usize * smooth);
            let mut sum = [0u32; 4];
            for y in y..y + smooth {
                for x in x..x + smooth {
                    let id = strip.ids[y * w + x];
                    if id != NONE {
                        let [r, g, b] = light(x, y, id);
                        sum = [sum[0] + r, sum[1] + g, sum[2] + b, sum[3] + 255];
                    }
                }
            }
            let all = (smooth * smooth) as u32;
            *dot = sum.map(|v| ((v + all / 2) / all) as u8);
        }
    });
    if stop.load(Ordering::Relaxed) {
        return None;
    }
    Pixmap::from_vec(data, size)
}

/// The first and last dot whose middle lies between three places.
fn dots(a: i32, b: i32, c: i32) -> (i32, i32) {
    let half = FINE / 2;
    let (low, high) = (a.min(b).min(c), a.max(b).max(c));
    (
        (low - half + FINE - 1).div_euclid(FINE),
        (high - half).div_euclid(FINE),
    )
}

/// Twice the area of a triangle; its sign is the way around.
fn around([a, b, c]: [Corner; 3]) -> i64 {
    let d = |a: i32, b: i32| i64::from(b) - i64::from(a);
    d(a.x, b.x) * d(a.y, c.y) - d(a.y, b.y) * d(a.x, c.x)
}

struct Strip<'a> {
    top: i32,
    width: usize,
    depth: &'a mut [f32],
    ids: &'a mut [u32],
}

impl Strip<'_> {
    /// Leave the number of a triangle where it is the nearest.
    fn cover(&mut self, id: u32, face: [Corner; 3]) {
        let area = around(face);
        if area == 0 {
            return;
        }
        let [a, mut b, mut c] = face;
        if area < 0 {
            std::mem::swap(&mut b, &mut c);
        }
        let rows = (self.depth.len() / self.width) as i32;
        let (left, right) = dots(a.x, b.x, c.x);
        let (left, right) = (left.max(0), right.min(self.width as i32 - 1));
        let (top, low) = dots(a.y, b.y, c.y);
        let (top, low) = (top.max(self.top), low.min(self.top + rows - 1));

        // Depth goes up evenly over the triangle.
        let one = 1.0 / FINE as f32;
        let d = |p: Corner| {
            let (x, y) = (p.x.wrapping_sub(a.x), p.y.wrapping_sub(a.y));
            (x as f32 * one, y as f32 * one, p.near - a.near)
        };
        let ((bx, by, bn), (cx, cy, cn)) = (d(b), d(c));
        let whole = bx * cy - by * cx;
        let (dx, dy) = ((bn * cy - cn * by) / whole, (cn * bx - bn * cx) / whole);
        let nearest = a.near.max(b.near).max(c.near);
        let farthest = a.near.min(b.near).min(c.near);

        // A dot is in it when it is on the inner side of all edges; the
        // same edge of two triangles is the same numbers, so none is lost.
        let edges = [(a, b), (b, c), (c, a)].map(|(p, q)| {
            let along = i64::from(p.y) - i64::from(q.y);
            let down = i64::from(q.x) - i64::from(p.x);
            let half = i64::from(FINE / 2);
            let at = along * (half - i64::from(p.x)) + down * (half - i64::from(p.y));
            (along * i64::from(FINE), down * i64::from(FINE), at)
        });
        for y in top..=low {
            let (mut from, mut to) = (i64::from(left), i64::from(right));
            for (along, down, at) in edges {
                let at = at + down * i64::from(y);
                match along {
                    0 if at < 0 => to = -1,
                    0 => {}
                    n if n > 0 => from = from.max(-at.div_euclid(n)),
                    n => to = to.min(at.div_euclid(-n)),
                }
            }
            if from > to {
                continue;
            }
            let row = (y - self.top) as usize * self.width;
            let (from, to) = (row + from as usize, row + to as usize);
            let x = (from - row) as f32 + 0.5 - a.x as f32 * one;
            let start = a.near + dy * (y as f32 + 0.5 - a.y as f32 * one) + dx * x;
            let depths = self.depth[from..=to].iter_mut();
            for (i, (depth, own)) in depths.zip(&mut self.ids[from..=to]).enumerate() {
                let near = (start + dx * i as f32).max(farthest).min(nearest);
                if near > *depth {
                    (*depth, *own) = (near, id);
                }
            }
        }
    }
}

/// The direction at a dot, between those of the corners.
fn between(face: [Corner; 3], normals: [u32; 3], x: i32, y: i32) -> Point {
    let [n, m, o] = normals.map(unpack);
    if normals[0] == normals[1] && normals[1] == normals[2] {
        return n;
    }
    let [a, b, c] = face;
    let d = |p: Corner| {
        let (dx, dy) = (p.x.wrapping_sub(a.x), p.y.wrapping_sub(a.y));
        (dx as f32, dy as f32)
    };
    let ((bx, by), (cx, cy)) = (d(b), d(c));
    let (px, py) = (
        (x * FINE + FINE / 2).wrapping_sub(a.x) as f32,
        (y * FINE + FINE / 2).wrapping_sub(a.y) as f32,
    );
    let whole = bx * cy - by * cx;
    if whole == 0.0 {
        return n;
    }
    let u = ((px * cy - py * cx) / whole).clamp(0.0, 1.0);
    let v = ((bx * py - by * px) / whole).clamp(0.0, 1.0 - u);
    unit(std::array::from_fn(|i| {
        n[i] * (1.0 - u - v) + m[i] * u + o[i] * v
    }))
}

/// The colour of a place that looks this way.
fn lit(n: Point, ink: Color) -> [u32; 3] {
    let key = dot(n, KEY).max(0.0);
    let fill = dot(n, FILL).max(0.0);
    let sky = SKY * (0.75 + 0.25 * n[1]);
    // Halfway between the light and the eye.
    let half = unit([KEY[0], KEY[1], KEY[2] + 1.0]);
    let shine = dot(n, half).max(0.0).powi(32) * SHINE * 255.0;
    let eye = EYE_LIGHT * dot(n, EYE).max(0.0);
    let light = sky + KEY_LIGHT * key + FILL_LIGHT * fill + eye;
    [ink.r, ink.g, ink.b].map(|v| (f32::from(v) * light + shine).min(255.0) as u32)
}

#[cfg(test)]
#[path = "raster_tests.rs"]
mod tests;
