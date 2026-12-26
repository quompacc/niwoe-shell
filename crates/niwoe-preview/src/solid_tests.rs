use std::path::PathBuf;

use super::*;
use crate::pdf::tests::on_disk;

/// Six squares, each as its four corners.
const SIDES: [[usize; 4]; 6] = [
    [0, 2, 3, 1],
    [4, 5, 7, 6],
    [0, 1, 5, 4],
    [2, 6, 7, 3],
    [0, 4, 6, 2],
    [1, 3, 7, 5],
];

fn corner(i: usize) -> Point {
    [
        (i & 1) as f32 * 80.0,
        (i >> 1 & 1) as f32 * 40.0,
        (i >> 2) as f32 * 22.5,
    ]
}

fn block() -> Vec<[Point; 3]> {
    let halves = |s: [usize; 4]| [[s[0], s[1], s[2]], [s[0], s[2], s[3]]];
    SIDES
        .into_iter()
        .flat_map(halves)
        .map(|f| f.map(corner))
        .collect()
}

pub fn stl(faces: &[[Point; 3]], head: &str) -> Vec<u8> {
    let mut out = head.as_bytes().to_vec();
    out.resize(80, 0);
    out.extend((faces.len() as u32).to_le_bytes());
    for face in faces {
        out.extend([0; 12]);
        out.extend(face.iter().flatten().flat_map(|v| v.to_le_bytes()));
        out.extend([0; 2]);
    }
    out
}

/// A ring, round in both directions.
pub fn ring(around: usize, thick: usize) -> Vec<[Point; 3]> {
    let at = |i: usize, k: usize| {
        let a = (i % around) as f32 / around as f32 * std::f32::consts::TAU;
        let b = (k % thick) as f32 / thick as f32 * std::f32::consts::TAU;
        let r = 30.0 + 11.0 * b.cos();
        [r * a.cos(), r * a.sin(), 11.0 * b.sin()]
    };
    let one = |n| {
        let (i, k) = (n / thick, n % thick);
        let (a, b) = (at(i, k), at(i + 1, k));
        let (c, d) = (at(i + 1, k + 1), at(i, k + 1));
        [[a, b, c], [a, c, d]]
    };
    (0..around * thick).flat_map(one).collect()
}

pub fn shell(faces: &[[Point; 3]]) -> Solid {
    let mut shell = Shell::metric();
    faces.iter().for_each(|f| shell.add(*f).unwrap());
    shell.done().unwrap()
}

fn read(name: &str, bytes: &[u8]) -> Result<Solid, String> {
    let path: PathBuf = on_disk(name, bytes);
    assert!(is(&path));
    let opened = open(&path);
    std::fs::remove_file(path).unwrap();
    opened.map(|o| o.solid)
}

fn is_block(solid: &Solid) {
    assert_eq!((solid.points.len(), solid.faces.len()), (8, 12));
    assert_eq!(solid.size, [80.0, 40.0, 22.5]);
    // Its edges are sharp: every corner looks straight out of its side.
    for n in solid.normals.iter().flatten().map(|n| unpack(*n)) {
        let straight = n.iter().filter(|v| v.abs() > 0.99).count();
        assert_eq!(straight, 1, "{n:?}");
    }
    let far = solid.points.iter().map(|p| length(*p)).fold(0.0, f32::max);
    assert!((far - 1.0).abs() < 1e-4);
}

#[test]
fn both_kinds_of_stl_are_the_same_body() {
    is_block(&read("a.stl", &stl(&block(), "Halter")).unwrap());
    // Some programs write "solid" before a binary one, too.
    is_block(&read("b.STL", &stl(&block(), "solid Halter")).unwrap());
    let mut text = String::from("solid Halter\n");
    for face in block() {
        text += "facet normal 0 0 0\n outer loop\n";
        for [x, y, z] in face {
            text += &format!("  vertex {x:e} {y} {z}\n");
        }
        text += " endloop\nendfacet\n";
    }
    text += "endsolid Halter\n";
    is_block(&read("c.stl", text.as_bytes()).unwrap());
}

#[test]
fn an_obj_has_faces_of_any_length_and_counts_from_behind() {
    let mut text = String::from("# Halter\nmtllib nichts.mtl\n");
    for [x, y, z] in (0..8).map(corner) {
        text += &format!("v {x} {z} {}\n", -y);
    }
    for (i, side) in SIDES.iter().enumerate() {
        let name = |at: &usize| match i % 2 {
            0 => format!("{}/1/2", at + 1),
            _ => format!("{}//3", *at as i32 - 8),
        };
        text += &format!(
            "f {}\n",
            side.iter().map(name).collect::<Vec<_>>().join(" ")
        );
    }
    let solid = read("d.obj", text.as_bytes()).unwrap();
    is_block(&solid);
    assert!(!solid.metric);
}

#[test]
fn round_things_are_round_and_what_is_broken_does_no_harm() {
    let solid = shell(&ring(96, 48));
    assert_eq!(solid.points.len(), 96 * 48);
    // The same place has the same direction in all its triangles.
    let mut seen = std::collections::HashMap::new();
    for (face, normals) in solid.faces.iter().zip(&solid.normals) {
        for (i, n) in face.iter().zip(normals) {
            let first = *seen.entry(*i).or_insert(*n);
            assert!(dot(unpack(first), unpack(*n)) > 0.99);
        }
    }
    let whole = stl(&block(), "Halter");
    let cut = read("e.stl", &whole[..whole.len() - 70]).unwrap();
    assert_eq!(cut.faces.len(), 10);
    let mut wild = block();
    wild.push([[f32::NAN; 3], [1.0; 3], [2.0; 3]]);
    wild.push([[1.0; 3], [1.0; 3], [2.0; 3]]);
    is_block(&read("f.stl", &stl(&wild, "")).unwrap_or_else(|e| panic!("{e}")));
    for bytes in [&b""[..], b"solid\n", b"solid leer\nendsolid\n", &[0; 84]] {
        assert!(read("g.stl", bytes).is_err());
    }
    let mut many = [0; 134];
    many[80..84].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(read("h.stl", &many).is_err());
    assert!(read("i.obj", b"v 1 2 3\nf 1 2 9999999999999999999\nf -7 0 1\n").is_err());
    assert!(read("j.3mf", b"kein ZIP").is_err());
}

#[test]
fn directions_survive_packing() {
    for n in [[1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [-0.6, 0.0, 0.8]] {
        let back = unpack(pack(n));
        assert!(length(sub(n, back)) < 0.003, "{n:?} {back:?}");
    }
}
