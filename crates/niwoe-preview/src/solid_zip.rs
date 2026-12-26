//! Reading 3MF: a ZIP with XML in it. 7-Zip unpacks it in a sandbox
//! (`sandbox.rs`); of the XML only the few tags that make up the bodies
//! are looked at, one at a time.

use std::collections::HashMap;
use std::io::{BufRead, Read};
use std::path::Path;

use crate::sandbox::{boxed, run, FILE, MEMORY};
use crate::solid::{Point, Shell, Trouble, MOST_FACES};

const SECONDS: u64 = 60;
/// Of all models in the file, unpacked.
const MOST_BYTES: u64 = 4 << 30;
/// Most bytes of one tag, most models, most bodies placed.
const TAG: u64 = 1 << 16;
const MODELS: usize = 4096;
const PLACED: usize = 100_000;
/// Bodies made of bodies: this deep at most.
const DEEP: usize = 16;

/// Twelve numbers: a point as a row times this.
type Matrix = [f32; 12];
const SAME: Matrix = [1., 0., 0., 0., 1., 0., 0., 0., 1., 0., 0., 0.];

fn moved(p: Point, m: &Matrix) -> Point {
    std::array::from_fn(|i| p[0] * m[i] + p[1] * m[3 + i] + p[2] * m[6 + i] + m[9 + i])
}

/// First `a`, then `b`.
fn both(a: &Matrix, b: &Matrix) -> Matrix {
    std::array::from_fn(|i| {
        let (row, k) = (i / 3 * 3, i % 3);
        let own = a[row] * b[k] + a[row + 1] * b[3 + k] + a[row + 2] * b[6 + k];
        own + if row == 9 { b[9 + k] } else { 0.0 }
    })
}

/// A body stands somewhere: which one, in which model, how.
#[derive(Debug, Clone)]
struct Place {
    model: String,
    id: u32,
    how: Matrix,
}

#[derive(Debug, Default)]
struct Body {
    points: Vec<Point>,
    faces: Vec<[u32; 3]>,
    parts: Vec<Place>,
    /// Only for the slicer: supports, places with other settings.
    aside: bool,
}

#[derive(Default)]
pub struct Package {
    bodies: HashMap<(String, u32), Body>,
    items: Vec<Place>,
    /// Millimetres to a unit.
    unit: f32,
    held: usize,
}

pub fn read(path: &Path) -> Result<Shell, Trouble> {
    let models = list(path)?;
    let mut command = boxed(path, "7z", SECONDS, MEMORY).ok_or(Trouble::Tool)?;
    command.args(["x", "-tzip", "-so", "-bd", "-p", "-r", "-i!*.model", FILE]);
    let (_running, mut out) = run(command).ok_or(Trouble::Tool)?;
    let mut package = Package::default();
    for (name, size) in &models {
        package.model(name, &mut out.by_ref().take(*size))?;
    }
    package.shell()
}

/// Names and sizes of the models, in the order they are unpacked.
fn list(path: &Path) -> Result<Vec<(String, u64)>, Trouble> {
    let mut command = boxed(path, "7z", SECONDS, MEMORY).ok_or(Trouble::Tool)?;
    command.args(["l", "-tzip", "-slt", "-ba", "-p", "-r", "-i!*.model", FILE]);
    let (_running, out) = run(command).ok_or(Trouble::Tool)?;
    let mut said = String::new();
    out.take(MODELS as u64 * 1024).read_to_string(&mut said)?;
    let models = listed(&said);
    let all: u64 = models.iter().map(|m| m.1).fold(0, u64::saturating_add);
    match () {
        _ if models.is_empty() => Err(Trouble::Empty),
        _ if all > MOST_BYTES || models.len() > MODELS => Err(Trouble::TooLarge),
        _ => Ok(models),
    }
}

/// `Path = 3D/3dmodel.model`, further down `Size = 4711`.
fn listed(said: &str) -> Vec<(String, u64)> {
    let mut out: Vec<(String, u64)> = Vec::new();
    for line in said.lines() {
        if let Some(name) = line.strip_prefix("Path = ") {
            out.push((plain(name), 0));
        } else if let Some(size) = line.strip_prefix("Size = ") {
            if let (Some(last), Ok(size)) = (out.last_mut(), size.trim().parse()) {
                last.1 = size;
            }
        }
    }
    out
}

/// Models name each other with a stroke in front, and in any case.
fn plain(name: &str) -> String {
    name.trim_start_matches('/').to_ascii_lowercase()
}

/// The value of an attribute, whatever stands before its colon.
fn value<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let mut rest = tag;
    loop {
        let (key, after) = rest.split_once('=')?;
        let after = after.trim_start();
        let quote = after.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        let (value, next) = after[1..].split_once(quote)?;
        let key = key.split_ascii_whitespace().next_back()?;
        if key.rsplit(':').next() == Some(name) {
            return Some(value);
        }
        rest = next;
    }
}

fn number<T: std::str::FromStr>(tag: &str, name: &str) -> Option<T> {
    value(tag, name)?.trim().parse().ok()
}

fn matrix(tag: &str) -> Matrix {
    let Some(said) = value(tag, "transform") else {
        return SAME;
    };
    let mut words = said.split_ascii_whitespace().map(|w| w.parse().ok());
    let mut out = SAME;
    for v in &mut out {
        match words.next().flatten() {
            Some(n) => *v = n,
            None => return SAME,
        }
    }
    out
}

impl Package {
    /// One of the models: its bodies, and which stand where.
    pub fn model(&mut self, name: &str, xml: &mut impl BufRead) -> Result<(), Trouble> {
        let mut bytes = Vec::new();
        let mut open: Option<(u32, Body)> = None;
        let place = |tag: &str| {
            let model = value(tag, "path").map_or_else(|| name.to_owned(), plain);
            let how = matrix(tag);
            number(tag, "objectid").map(|id| Place { model, id, how })
        };
        loop {
            bytes.clear();
            if xml.by_ref().take(TAG).read_until(b'>', &mut bytes)? == 0 {
                break;
            }
            let text = String::from_utf8_lossy(&bytes);
            let Some((_, tag)) = text.rsplit_once('<') else {
                continue;
            };
            let tag = tag.trim_end_matches('>').trim_end_matches('/');
            let word = tag.split_ascii_whitespace().next().unwrap_or("");
            let body = open.as_mut().map(|o| &mut o.1);
            let ends = word.starts_with('/');
            let kind = word.trim_start_matches('/').rsplit(':').next();
            match (kind.unwrap_or(""), body) {
                ("object", _) if ends => {
                    if let Some((id, body)) = open.take() {
                        self.bodies.insert((name.to_owned(), id), body);
                    }
                }
                _ if ends => {}
                ("vertex", Some(body)) => {
                    self.held += 1;
                    let part = |name| number(tag, name).unwrap_or(f32::NAN);
                    body.points.push([part("x"), part("y"), part("z")]);
                }
                ("triangle", Some(body)) => {
                    self.held += 1;
                    let part = |name| number(tag, name).unwrap_or(u32::MAX);
                    body.faces.push([part("v1"), part("v2"), part("v3")]);
                }
                ("component", Some(body)) => {
                    self.held += 1;
                    body.parts.extend(place(tag));
                }
                ("object", None) => {
                    let aside = matches!(value(tag, "type"), Some("other" | "support"));
                    let body = Body {
                        aside,
                        ..Body::default()
                    };
                    open = number(tag, "id").map(|id| (id, body));
                }
                ("item", _) => {
                    self.held += 1;
                    self.items.extend(place(tag));
                }
                ("model", _) if self.unit == 0.0 => {
                    self.unit = match value(tag, "unit") {
                        Some("micron") => 0.001,
                        Some("centimeter") => 10.0,
                        Some("inch") => 25.4,
                        Some("foot") => 304.8,
                        Some("meter") => 1000.0,
                        _ => 1.0,
                    }
                }
                _ => {}
            }
            if self.held > MOST_FACES * 2 {
                return Err(Trouble::TooLarge);
            }
        }
        Ok(())
    }

    /// Everything where it stands.
    pub fn shell(self) -> Result<Shell, Trouble> {
        let mut shell = Shell::metric();
        let unit = if self.unit > 0.0 { self.unit } else { 1.0 };
        let scale = SAME.map(|v| v * unit);
        let mut stands = self.items.clone();
        if stands.is_empty() {
            // Nothing is placed: show all there is.
            let mut all: Vec<_> = self.bodies.keys().cloned().collect();
            all.sort();
            let place = |(model, id)| Place {
                model,
                id,
                how: SAME,
            };
            stands = all.into_iter().map(place).collect();
        }
        for aside in [false, true] {
            let mut left = PLACED;
            for place in &stands {
                self.put(place, &scale, &mut Vec::new(), aside, &mut left, &mut shell)?;
            }
            // A file with nothing but supports shows those.
            if !shell.is_empty() {
                break;
            }
        }
        Ok(shell)
    }

    fn put(
        &self,
        place: &Place,
        around: &Matrix,
        within: &mut Vec<(String, u32)>,
        aside: bool,
        left: &mut usize,
        shell: &mut Shell,
    ) -> Result<(), Trouble> {
        let key = (place.model.clone(), place.id);
        let Some(body) = self.bodies.get(&key) else {
            return Ok(());
        };
        // One that holds itself is not shown in itself again.
        let again = within.len() > DEEP || within.contains(&key);
        if again || *left == 0 || (body.aside && !aside) {
            return Ok(());
        }
        *left -= 1;
        let how = both(&place.how, around);
        for face in &body.faces {
            let corner = |i: u32| body.points.get(i as usize).map(|p| moved(*p, &how));
            if let [Some(a), Some(b), Some(c)] = face.map(corner) {
                shell.add([a, b, c])?;
            }
        }
        within.push(key);
        for part in &body.parts {
            self.put(part, &how, within, aside, left, shell)?;
        }
        within.pop();
        Ok(())
    }
}

#[cfg(test)]
#[path = "solid_zip_tests.rs"]
mod tests;
