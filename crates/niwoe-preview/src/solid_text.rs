//! Reading STL, of both kinds, and OBJ. Safe Rust reads them itself, line
//! by line or triangle by triangle, never more than [`MOST_FACES`].

use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Read, Seek};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use crate::solid::{Point, Shell, Trouble, MOST_FACES};

/// Larger files are not opened.
const MOST_BYTES: u64 = 2 << 30;
/// Most bytes of one line, most corners of one face.
const LINE: u64 = 1 << 20;
const CORNERS: usize = 4096;
/// Head of a binary STL with the number of its triangles; one triangle.
const HEAD: u64 = 84;
const RECORD: usize = 50;

fn open(path: &Path) -> Result<(BufReader<File>, u64), Trouble> {
    // A pipe or device of that name must not hold up the program.
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOCTTY)
        .open(path)?;
    let meta = file.metadata()?;
    if !meta.is_file() {
        return Err(Trouble::Empty);
    }
    if meta.len() > MOST_BYTES {
        return Err(Trouble::TooLarge);
    }
    Ok((BufReader::with_capacity(1 << 18, file), meta.len()))
}

pub fn stl(path: &Path) -> Result<Shell, Trouble> {
    let (mut file, len) = open(path)?;
    let mut head = Vec::new();
    file.by_ref().take(HEAD).read_to_end(&mut head)?;
    let count = head
        .last_chunk::<4>()
        .filter(|_| head.len() as u64 == HEAD)
        .map(|n| u64::from(u32::from_le_bytes(*n)));
    let exact = count.is_some_and(|n| len == HEAD + n * RECORD as u64);
    let words = head.trim_ascii_start().starts_with(b"solid");
    // Some programs begin a binary file with "solid", too.
    if !exact && words {
        file.rewind()?;
        return written(file);
    }
    let there = len.saturating_sub(HEAD) / RECORD as u64;
    let count = count.ok_or(Trouble::Empty)?.min(there);
    if count > MOST_FACES as u64 {
        return Err(Trouble::TooLarge);
    }
    let mut shell = Shell::metric();
    let mut record = [0; RECORD];
    for _ in 0..count {
        file.read_exact(&mut record)?;
        let value = |i: usize| {
            let at = 12 + i * 4;
            let bytes = [record[at], record[at + 1], record[at + 2], record[at + 3]];
            f32::from_le_bytes(bytes)
        };
        let point = |k: usize| [value(k * 3), value(k * 3 + 1), value(k * 3 + 2)];
        shell.add([point(0), point(1), point(2)])?;
    }
    Ok(shell)
}

/// Every line of a file, without what is no text.
fn lines(
    mut file: BufReader<File>,
    mut each: impl FnMut(&str) -> Result<(), Trouble>,
) -> Result<(), Trouble> {
    let mut line = Vec::new();
    loop {
        line.clear();
        if file.by_ref().take(LINE).read_until(b'\n', &mut line)? == 0 {
            return Ok(());
        }
        each(&String::from_utf8_lossy(&line))?;
    }
}

fn point<'a>(words: &mut impl Iterator<Item = &'a str>) -> Option<Point> {
    let mut next = || words.next()?.parse().ok();
    Some([next()?, next()?, next()?])
}

/// An STL as text: "vertex 1 2 3", three to a triangle.
fn written(file: BufReader<File>) -> Result<Shell, Trouble> {
    let mut shell = Shell::metric();
    let mut corners: Vec<Point> = Vec::new();
    lines(file, |line| {
        let mut words = line.split_ascii_whitespace();
        match words.next() {
            Some("vertex") => corners.extend(point(&mut words)),
            Some("outer" | "endloop") => corners.clear(),
            _ => {}
        }
        if let [a, b, c] = corners[..] {
            corners.clear();
            shell.add([a, b, c])?;
        }
        Ok(())
    })?;
    Ok(shell)
}

/// OBJ: "v 1 2 3" and "f 1/1/1 2 -1". Height is its second number.
pub fn obj(path: &Path) -> Result<Shell, Trouble> {
    let (file, _) = open(path)?;
    let mut shell = Shell::default();
    let mut points: Vec<Point> = Vec::new();
    let mut face: Vec<Point> = Vec::new();
    lines(file, |line| {
        let mut words = line.split_ascii_whitespace();
        match words.next() {
            Some("v") => {
                if points.len() >= MOST_FACES * 3 {
                    return Err(Trouble::TooLarge);
                }
                // One that cannot be read still has its number.
                let [x, y, z] = point(&mut words).unwrap_or([f32::NAN; 3]);
                points.push([x, -z, y]);
            }
            Some("f") => {
                face.clear();
                face.extend(words.take(CORNERS).map(|w| {
                    let at: Option<i64> = w.split('/').next().and_then(|n| n.parse().ok());
                    let at = match at {
                        Some(n) if n > 0 => n - 1,
                        Some(n) if n < 0 => points.len() as i64 + n,
                        _ => -1,
                    };
                    let point = usize::try_from(at).ok().and_then(|i| points.get(i));
                    point.copied().unwrap_or([f32::NAN; 3])
                }));
                for i in 2..face.len() {
                    shell.add([face[0], face[i - 1], face[i]])?;
                }
            }
            _ => {}
        }
        Ok(())
    })?;
    Ok(shell)
}
