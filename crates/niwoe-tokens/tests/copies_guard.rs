//! The same code twice is a mistake waiting to be fixed in one place only.
//! What two programs need is written once, in a crate both use:
//! `niwoe-client` (window, keyboard, clipboard, log), `niwoe-scene`
//! (drawing), `niwoe-tokens` (look), `niwoe-sys` (system).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

/// So many equal lines in a row are a copy.
const RUN: usize = 8;
/// Shorter ones are brackets and arguments.
const LETTERS: usize = 120;
/// Lines that are still copies (mostly the lock, the login and the
/// password question, which share little on purpose). Only ever lowered.
const MOST: usize = 1123;

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// The lines that say something, with their numbers; no tests.
fn lines(text: &str) -> Vec<(usize, &str)> {
    let text = text.split("#[cfg(test)]\nmod tests {").next().unwrap();
    let all = text.lines().enumerate().map(|(i, l)| (i + 1, l.trim()));
    all.filter(|(_, l)| !l.is_empty() && !l.starts_with("//") && !l.starts_with("use "))
        .collect()
}

#[test]
fn no_program_copies_another() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut paths = Vec::new();
    for one in fs::read_dir(crates).unwrap().flatten() {
        let src = one.path().join("src");
        if src.is_dir() {
            sources(&src, &mut paths);
        }
    }
    paths.retain(|p| !p.file_name().unwrap().to_string_lossy().contains("test"));
    paths.sort();
    let texts: Vec<String> = paths
        .iter()
        .map(|p| fs::read_to_string(p).unwrap())
        .collect();
    let read: Vec<_> = texts.iter().map(|t| lines(t)).collect();
    let krate = |file: usize| paths[file].strip_prefix(crates).unwrap().iter().next();

    let mut seen: HashMap<String, Vec<(usize, usize)>> = HashMap::new();
    for (file, lines) in read.iter().enumerate() {
        for (at, run) in lines.windows(RUN).enumerate() {
            let text: Vec<&str> = run.iter().map(|l| l.1).collect();
            let text = text.join("\n");
            if text.len() >= LETTERS {
                seen.entry(text).or_default().push((file, at));
            }
        }
    }
    let mut copies: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    for places in seen.values() {
        let programs: BTreeSet<_> = places.iter().map(|p| krate(p.0)).collect();
        if programs.len() > 1 {
            for &(file, at) in places {
                copies.entry(file).or_default().extend(at..at + RUN);
            }
        }
    }
    let count: usize = copies.values().map(BTreeSet::len).sum();
    let mut list: Vec<_> = copies.iter().map(|(f, l)| (l.len(), *f, l)).collect();
    list.sort_by_key(|entry| std::cmp::Reverse(entry.0));
    let list: Vec<String> = list
        .iter()
        .map(|(n, f, l)| {
            let first = read[*f][*l.first().unwrap()].0;
            format!("{n:4} {}:{first}", paths[*f].display())
        })
        .collect();
    assert!(
        count <= MOST,
        "{count} copied lines, {MOST} allowed: move what is new into a shared crate\n{}",
        list.join("\n")
    );
    assert!(
        count + 40 > MOST,
        "{count} copied lines are left: lower MOST ({MOST})"
    );
}
