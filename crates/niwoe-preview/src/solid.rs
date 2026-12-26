//! A body made of triangles, as it is drawn: every corner once, moved into
//! a ball of radius one, upright, with a direction for every corner so that
//! round things look round and edges stay sharp.

use std::path::Path;

use niwoe_i18n::t;

use crate::file::Stamp;
use crate::{solid_text, solid_zip};

/// More triangles are not shown.
pub const MOST_FACES: usize = 12_000_000;
/// Triangles that meet at a flatter angle than this (its cosine) are one
/// round surface.
const ROUND: f32 = 0.86;
/// Corners where more triangles meet stay flat: comparing all of them with
/// each other would take too long.
const MEET: usize = 256;

pub type Point = [f32; 3];

#[derive(Debug, Default)]
pub struct Solid {
    pub points: Vec<Point>,
    pub faces: Vec<[u32; 3]>,
    /// Directions of the corners of each face, packed.
    pub normals: Vec<[u32; 3]>,
    /// Width, depth and height as the file has them.
    pub size: Point,
    /// They are millimetres.
    pub metric: bool,
}

#[derive(Debug)]
pub struct Opened {
    pub solid: Solid,
    pub stamp: Option<Stamp>,
}

#[derive(Debug, PartialEq)]
pub enum Trouble {
    /// There is no body in it, or it cannot be read.
    Empty,
    TooLarge,
    /// The program that unpacks it is missing or was stopped.
    Tool,
}

impl From<std::io::Error> for Trouble {
    fn from(e: std::io::Error) -> Trouble {
        tracing::warn!("reading a body: {e}");
        Trouble::Empty
    }
}

/// The kind of file, by its name.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Stl,
    Obj,
    ThreeMf,
}

fn kind(path: &Path) -> Option<Kind> {
    let end = path.extension()?.to_str()?.to_ascii_lowercase();
    match end.as_str() {
        "stl" => Some(Kind::Stl),
        "obj" => Some(Kind::Obj),
        "3mf" => Some(Kind::ThreeMf),
        _ => None,
    }
}

/// Whether `path` is to be shown as a body.
pub fn is(path: &Path) -> bool {
    kind(path).is_some() && std::fs::metadata(path).is_ok_and(|m| m.is_file())
}

pub fn open(path: &Path) -> Result<Opened, String> {
    let stamp = Stamp::of(path);
    let read = match kind(path) {
        Some(Kind::Stl) => solid_text::stl(path),
        Some(Kind::Obj) => solid_text::obj(path),
        Some(Kind::ThreeMf) => solid_zip::read(path),
        None => Err(Trouble::Empty),
    };
    let solid = read.and_then(Shell::done);
    match solid {
        Ok(solid) => Ok(Opened { solid, stamp }),
        Err(Trouble::Empty) => Err(t!("There is no 3D shape in this file.").into()),
        Err(Trouble::TooLarge) => Err(t!("This file is too large to show.").into()),
        Err(Trouble::Tool) => Err(t!("This file could not be unpacked.").into()),
    }
}

/// Collects triangles; corners at the same place become one.
#[derive(Default)]
pub struct Shell {
    points: Vec<Point>,
    faces: Vec<[u32; 3]>,
    /// Numbers of the points by a hash of their place, plus one; nought is
    /// free. The length is a power of two.
    table: Vec<u32>,
    metric: bool,
    /// Also those that were left out: they cost time as well.
    tried: usize,
}

fn hash(p: Point) -> usize {
    let mix = |h: u64, v: f32| {
        (h ^ u64::from(v.to_bits()))
            .wrapping_mul(0x9e37_79b9_7f4a_7c15)
            .rotate_left(29)
    };
    let h = p.iter().fold(0x51_7c_c1, |h, v| mix(h, *v));
    (h ^ (h >> 32)) as usize
}

impl Shell {
    /// Its numbers are millimetres.
    pub fn metric() -> Shell {
        Shell {
            metric: true,
            ..Shell::default()
        }
    }

    pub fn is_empty(&self) -> bool {
        self.faces.is_empty()
    }

    fn number(&mut self, p: Point) -> u32 {
        // Minus nought is nought.
        let p = p.map(|v| v + 0.0);
        if (self.points.len() + 1) * 2 > self.table.len() {
            let len = (self.table.len() * 2).max(1 << 10);
            self.table = vec![0; len];
            for (i, p) in self.points.iter().enumerate() {
                let mut at = hash(*p) & (len - 1);
                while self.table[at] != 0 {
                    at = (at + 1) & (len - 1);
                }
                self.table[at] = i as u32 + 1;
            }
        }
        let mask = self.table.len() - 1;
        let mut at = hash(p) & mask;
        loop {
            match self.table[at] {
                0 => break,
                n if self.points[n as usize - 1] == p => return n - 1,
                _ => at = (at + 1) & mask,
            }
        }
        self.points.push(p);
        self.table[at] = self.points.len() as u32;
        self.points.len() as u32 - 1
    }

    /// One more triangle; those without a surface are left out.
    pub fn add(&mut self, corners: [Point; 3]) -> Result<(), Trouble> {
        let sane = |v: &f32| v.is_finite() && v.abs() < 1e15;
        if !corners.iter().flatten().all(sane) {
            return Ok(());
        }
        self.tried += 1;
        if self.faces.len() >= MOST_FACES || self.tried > 2 * MOST_FACES {
            return Err(Trouble::TooLarge);
        }
        let [a, b, c] = corners;
        if a != b && b != c && c != a {
            let face = corners.map(|p| self.number(p));
            self.faces.push(face);
        }
        Ok(())
    }

    pub fn done(self) -> Result<Solid, Trouble> {
        let Shell {
            mut points, faces, ..
        } = self;
        if faces.is_empty() {
            return Err(Trouble::Empty);
        }
        let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
        for p in &points {
            for i in 0..3 {
                low[i] = low[i].min(p[i]);
                high[i] = high[i].max(p[i]);
            }
        }
        let size = sub(high, low);
        let middle: Point = std::array::from_fn(|i| low[i] + size[i] / 2.0);
        let far = points.iter().map(|p| length(sub(*p, middle)));
        let radius = far.fold(0.0, f32::max);
        if radius <= 0.0 {
            return Err(Trouble::Empty);
        }
        for p in &mut points {
            *p = sub(*p, middle).map(|v| v / radius);
        }
        let normals = normals(&points, &faces);
        Ok(Solid {
            points,
            faces,
            normals,
            size,
            metric: self.metric,
        })
    }
}

pub fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn dot(a: Point, b: Point) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub fn length(a: Point) -> f32 {
    dot(a, a).sqrt()
}

/// Of length one; nought stays nought.
pub fn unit(a: Point) -> Point {
    let len = length(a);
    match len > 0.0 {
        true => a.map(|v| v / len),
        false => a,
    }
}

/// Ten bits for each part of a direction.
pub fn pack(n: Point) -> u32 {
    let part = |v: f32| (v * 511.0).round() as i32 as u32 & 0x3ff;
    part(n[0]) << 20 | part(n[1]) << 10 | part(n[2])
}

pub fn unpack(n: u32) -> Point {
    let part = |by: u32| (((n << (22 - by)) as i32) >> 22) as f32 / 511.0;
    [part(20), part(10), part(0)]
}

/// Directions at the corners: where the triangles around a point are
/// almost level, their common one, larger triangles counting for more.
fn normals(points: &[Point], faces: &[[u32; 3]]) -> Vec<[u32; 3]> {
    let at = |i: u32| points[i as usize];
    let flat: Vec<(Point, f32)> = faces
        .iter()
        .map(|[a, b, c]| {
            let n = cross(sub(at(*b), at(*a)), sub(at(*c), at(*a)));
            // Tiny ones: through a longer vector no part gets lost.
            let n = n.map(|v| v * 1e6);
            (unit(n), length(n))
        })
        .collect();
    let mut out: Vec<[u32; 3]> = flat.iter().map(|(n, _)| [pack(*n); 3]).collect();
    // Which corners meet at each point.
    let mut starts = vec![0u32; points.len() + 1];
    for i in faces.iter().flatten() {
        starts[*i as usize + 1] += 1;
    }
    for i in 1..starts.len() {
        starts[i] += starts[i - 1];
    }
    let mut next = starts.clone();
    let mut meet = vec![0u32; faces.len() * 3];
    for (corner, i) in faces.iter().flatten().enumerate() {
        let slot = &mut next[*i as usize];
        meet[*slot as usize] = corner as u32;
        *slot += 1;
    }
    drop(next);
    let weight = |corner: usize| {
        let (face, k) = (&faces[corner / 3], corner % 3);
        let p = at(face[k]);
        let a = unit(sub(at(face[(k + 1) % 3]), p));
        let b = unit(sub(at(face[(k + 2) % 3]), p));
        dot(a, b).clamp(-1.0, 1.0).acos() * flat[corner / 3].1
    };
    let mut near: Vec<(Point, f32)> = Vec::new();
    for ends in starts.windows(2) {
        let corners = &meet[ends[0] as usize..ends[1] as usize];
        if corners.len() < 2 || corners.len() > MEET {
            continue;
        }
        near.clear();
        near.extend(corners.iter().map(|c| {
            let c = *c as usize;
            (flat[c / 3].0, weight(c))
        }));
        for (corner, (own, _)) in corners.iter().zip(&near) {
            let mut sum = [0.0; 3];
            for (n, weight) in near.iter().filter(|(n, _)| dot(*own, *n) > ROUND) {
                sum = std::array::from_fn(|i| sum[i] + n[i] * weight);
            }
            let corner = *corner as usize;
            if length(sum) > 0.0 {
                out[corner / 3][corner % 3] = pack(unit(sum));
            }
        }
    }
    out
}

#[cfg(test)]
#[path = "solid_tests.rs"]
pub mod tests;
