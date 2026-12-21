//! File name patterns of shared-mime-info (`globs2`): `weight:type:pattern`
//! with an optional `:cs` flag for case-sensitive patterns.
//!
//! Matching follows the shared-mime-info spec: the highest weight wins,
//! then the longest pattern; patterns are compared in lowercase unless
//! they are case-sensitive. `__NOGLOBS__` in a more important directory
//! drops a type's patterns from the directories after it.

use std::collections::HashSet;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Glob {
    pub(crate) weight: u32,
    pub(crate) mime: String,
    /// Lowercase unless `case_sensitive`.
    pub(crate) pattern: String,
    pub(crate) case_sensitive: bool,
    kind: Kind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// No wildcard: the whole name.
    Literal,
    /// `*.ext` with no other wildcard: a suffix (`pattern` keeps the `*`).
    Suffix,
    /// Anything else (`*`, `?`, `[…]`).
    Wild,
}

#[derive(Debug, Default)]
pub(crate) struct Globs {
    globs: Vec<Glob>,
}

const NOGLOBS: &str = "__NOGLOBS__";

impl Globs {
    /// Add the patterns of one `globs2` file; `dropped` collects the types
    /// that said `__NOGLOBS__` in this or a more important file, and their
    /// patterns from this file on are ignored.
    pub(crate) fn add_file(&mut self, text: &str, dropped: &mut HashSet<String>) {
        let mut noglobs_here = Vec::new();
        for line in text.lines() {
            let line = line.trim_end();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut parts = line.splitn(4, ':');
            let (Some(weight), Some(mime), Some(pattern)) =
                (parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            let flags = parts.next().unwrap_or("");
            let Ok(weight) = weight.parse::<u32>() else {
                continue;
            };
            if mime.is_empty() || pattern.is_empty() {
                continue;
            }
            if pattern == NOGLOBS {
                noglobs_here.push(mime.to_owned());
                continue;
            }
            if dropped.contains(mime) {
                continue;
            }
            let case_sensitive = flags.split(',').any(|flag| flag == "cs");
            let pattern = if case_sensitive {
                pattern.to_owned()
            } else {
                pattern.to_lowercase()
            };
            self.globs.push(Glob {
                weight,
                mime: mime.to_owned(),
                kind: kind_of(&pattern),
                pattern,
                case_sensitive,
            });
        }
        dropped.extend(noglobs_here);
    }

    /// The types whose patterns match `name` best: highest weight, then
    /// longest pattern. Several only when they tie; empty when none match.
    pub(crate) fn matches<'a>(&'a self, name: &str) -> Vec<&'a str> {
        let lower = name.to_lowercase();
        let mut best: Option<(u32, usize)> = None;
        let mut out: Vec<&str> = Vec::new();
        for glob in &self.globs {
            let subject = if glob.case_sensitive { name } else { &lower };
            if !glob.matches(subject) {
                continue;
            }
            let rank = (glob.weight, glob.pattern.chars().count());
            match best {
                Some(current) if rank < current => continue,
                Some(current) if rank == current => {}
                _ => {
                    best = Some(rank);
                    out.clear();
                }
            }
            if !out.contains(&glob.mime.as_str()) {
                out.push(&glob.mime);
            }
        }
        out
    }

    /// The patterns registered for `mime` (for a filter's description).
    pub(crate) fn patterns_of<'a>(&'a self, mime: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.globs
            .iter()
            .filter(move |glob| glob.mime == mime)
            .map(|glob| glob.pattern.as_str())
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.globs.is_empty()
    }
}

impl Glob {
    fn matches(&self, name: &str) -> bool {
        match self.kind {
            Kind::Literal => name == self.pattern,
            Kind::Suffix => name.ends_with(&self.pattern[1..]),
            Kind::Wild => fnmatch(self.pattern.as_bytes(), name.as_bytes()),
        }
    }
}

fn kind_of(pattern: &str) -> Kind {
    let wild = |c: char| matches!(c, '*' | '?' | '[');
    if !pattern.contains(wild) {
        Kind::Literal
    } else if pattern.starts_with('*') && !pattern[1..].contains(wild) {
        Kind::Suffix
    } else {
        Kind::Wild
    }
}

/// Shell-style matching of `name` against `pattern` (`*`, `?`, `[abc]`,
/// `[a-z]`, `[!x]`), byte-wise, without special meaning for `/` (file
/// names here have none). Iterative with one backtrack point for `*`.
pub(crate) fn fnmatch(pattern: &[u8], name: &[u8]) -> bool {
    let (mut p, mut n) = (0, 0);
    let mut star: Option<(usize, usize)> = None;
    while n < name.len() {
        if p < pattern.len() {
            match pattern[p] {
                b'*' => {
                    star = Some((p, n));
                    p += 1;
                    continue;
                }
                b'?' => {
                    p += 1;
                    n += 1;
                    continue;
                }
                b'[' => {
                    if let Some((hit, next)) = class(&pattern[p..], name[n]) {
                        if hit {
                            p += next;
                            n += 1;
                            continue;
                        }
                    } else if name[n] == b'[' {
                        p += 1;
                        n += 1;
                        continue;
                    }
                }
                c if c == name[n] => {
                    p += 1;
                    n += 1;
                    continue;
                }
                _ => {}
            }
        }
        // Mismatch: let the last `*` take one more byte.
        match star {
            Some((sp, sn)) => {
                p = sp + 1;
                n = sn + 1;
                star = Some((sp, sn + 1));
            }
            None => return false,
        }
    }
    pattern[p..].iter().all(|&c| c == b'*')
}

/// A bracket class at the start of `pattern`: whether `c` is in it and the
/// class's length. `None` when the bracket is not closed (then a literal).
fn class(pattern: &[u8], c: u8) -> Option<(bool, usize)> {
    let mut i = 1;
    let negate = matches!(pattern.get(i), Some(b'!') | Some(b'^'));
    if negate {
        i += 1;
    }
    let mut hit = false;
    let mut first = true;
    while i < pattern.len() {
        let lo = pattern[i];
        if lo == b']' && !first {
            return Some((hit != negate, i + 1));
        }
        first = false;
        if pattern.get(i + 1) == Some(&b'-') && pattern.get(i + 2).is_some_and(|&hi| hi != b']') {
            let hi = pattern[i + 2];
            hit |= lo <= c && c <= hi;
            i += 3;
        } else {
            hit |= lo == c;
            i += 1;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fnmatch_knows_the_shell_wildcards() {
        assert!(fnmatch(b"*.tar.gz", b"a.tar.gz"));
        assert!(!fnmatch(b"*.tar.gz", b"a.tar.bz2"));
        assert!(fnmatch(b"readme*", b"readme.txt"));
        assert!(fnmatch(b"*.[ch]", b"main.c"));
        assert!(!fnmatch(b"*.[!ch]", b"main.c"));
        assert!(fnmatch(b"*.[0-9]", b"ls.1"));
        assert!(fnmatch(b"?akefile", b"makefile"));
        assert!(fnmatch(b"*", b""));
        assert!(!fnmatch(b"?", b""));
        assert!(fnmatch(b"a[", b"a["));
    }

    #[test]
    fn the_highest_weight_then_the_longest_pattern_wins() {
        let mut globs = Globs::default();
        globs.add_file(
            "50:application/gzip:*.gz\n\
             50:application/x-compressed-tar:*.tar.gz\n\
             40:text/x-readme:readme*\n\
             60:text/plain:*.txt\n",
            &mut HashSet::new(),
        );
        assert_eq!(globs.matches("a.tar.gz"), ["application/x-compressed-tar"]);
        assert_eq!(globs.matches("a.gz"), ["application/gzip"]);
        assert_eq!(globs.matches("README.txt"), ["text/plain"]);
        assert!(globs.matches("noext").is_empty());
    }

    #[test]
    fn case_sensitive_patterns_keep_their_case() {
        let mut globs = Globs::default();
        globs.add_file(
            "50:text/x-c++src:*.C:cs\n50:text/x-csrc:*.c\n",
            &mut HashSet::new(),
        );
        assert_eq!(globs.matches("x.C"), ["text/x-c++src", "text/x-csrc"]);
        assert_eq!(globs.matches("x.c"), ["text/x-csrc"]);
    }

    #[test]
    fn noglobs_drops_patterns_of_less_important_files() {
        let mut dropped = HashSet::new();
        let mut globs = Globs::default();
        globs.add_file("0:text/x-foo:__NOGLOBS__\n", &mut dropped);
        globs.add_file("50:text/x-foo:*.foo\n50:text/plain:*.txt\n", &mut dropped);
        assert!(globs.matches("a.foo").is_empty());
        assert_eq!(globs.matches("a.txt"), ["text/plain"]);
    }
}
