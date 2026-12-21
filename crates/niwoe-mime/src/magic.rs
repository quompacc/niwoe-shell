//! Content sniffing with shared-mime-info's compiled `magic` file.
//!
//! Format (shared-mime-info spec, "The magic files"): the header
//! `MIME-Magic\0\n`, then sections `[priority:type]\n`, each with rule
//! lines `[indent]>offset=<u16 BE length><value>[&<mask>][~word][+range]\n`.
//! A rule with indent n+1 refines the rule with indent n above it. A
//! section matches when one of its top rules matches together with one of
//! its refinements (if it has any).

const HEADER: &[u8] = b"MIME-Magic\0\n";

/// How many bytes of a file sniffing reads at most.
pub const SNIFF_LEN: usize = 4096;

#[derive(Debug, Clone)]
struct Rule {
    indent: u32,
    offset: usize,
    range: usize,
    value: Vec<u8>,
    mask: Option<Vec<u8>>,
}

#[derive(Debug, Clone)]
struct Section {
    priority: u32,
    mime: String,
    rules: Vec<Rule>,
}

#[derive(Debug, Default)]
pub(crate) struct Magic {
    sections: Vec<Section>,
}

impl Magic {
    /// Add the sections of one `magic` file. A file without the header or
    /// with a broken section keeps what was read before the damage.
    pub(crate) fn add_file(&mut self, bytes: &[u8]) {
        let Some(mut rest) = bytes.strip_prefix(HEADER) else {
            return;
        };
        while !rest.is_empty() {
            let Some((section, after)) = parse_section(rest) else {
                tracing::debug!("magic: unreadable section, rest ignored");
                break;
            };
            self.sections.push(section);
            rest = after;
        }
        // Highest priority first; stable, so file order breaks ties.
        self.sections
            .sort_by_key(|section| std::cmp::Reverse(section.priority));
    }

    /// The best-matching type for the first bytes of a file, with its
    /// priority.
    pub(crate) fn sniff(&self, data: &[u8]) -> Option<(&str, u32)> {
        self.sections
            .iter()
            .find(|section| section_matches(&section.rules, data))
            .map(|section| (section.mime.as_str(), section.priority))
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.sections.is_empty()
    }
}

fn section_matches(rules: &[Rule], data: &[u8]) -> bool {
    let mut i = 0;
    while i < rules.len() {
        if rules[i].indent == 0 && rule_tree_matches(rules, i, data) {
            return true;
        }
        i += 1;
    }
    false
}

/// Whether rule `i` matches and, if it has refinements, one of them does.
fn rule_tree_matches(rules: &[Rule], i: usize, data: &[u8]) -> bool {
    if !rule_matches(&rules[i], data) {
        return false;
    }
    let indent = rules[i].indent;
    let mut has_children = false;
    let mut j = i + 1;
    while j < rules.len() && rules[j].indent > indent {
        if rules[j].indent == indent + 1 {
            has_children = true;
            if rule_tree_matches(rules, j, data) {
                return true;
            }
        }
        j += 1;
    }
    !has_children
}

fn rule_matches(rule: &Rule, data: &[u8]) -> bool {
    let len = rule.value.len();
    if len == 0 {
        return false;
    }
    (rule.offset..rule.offset + rule.range.max(1)).any(|start| {
        let Some(window) = data.get(start..start + len) else {
            return false;
        };
        match &rule.mask {
            None => window == rule.value.as_slice(),
            Some(mask) => window
                .iter()
                .zip(&rule.value)
                .zip(mask)
                .all(|((&d, &v), &m)| d & m == v & m),
        }
    })
}

fn parse_section(bytes: &[u8]) -> Option<(Section, &[u8])> {
    let rest = bytes.strip_prefix(b"[")?;
    let end = rest.iter().position(|&b| b == b'\n')?;
    let header = std::str::from_utf8(&rest[..end]).ok()?.strip_suffix(']')?;
    let (priority, mime) = header.split_once(':')?;
    let mut section = Section {
        priority: priority.parse().ok()?,
        mime: mime.to_owned(),
        rules: Vec::new(),
    };
    let mut rest = &rest[end + 1..];
    while !rest.is_empty() && rest[0] != b'[' {
        let (rule, after) = parse_rule(rest)?;
        if let Some(rule) = rule {
            section.rules.push(rule);
        }
        rest = after;
    }
    Some((section, rest))
}

/// One rule line. `Ok(None)` for a line with an unknown extension, which
/// the spec says to skip.
fn parse_rule(bytes: &[u8]) -> Option<(Option<Rule>, &[u8])> {
    let (indent, rest) = number(bytes);
    let rest = rest.strip_prefix(b">")?;
    let (offset, rest) = number(rest);
    let rest = rest.strip_prefix(b"=")?;
    let len = u16::from_be_bytes([*rest.first()?, *rest.get(1)?]) as usize;
    let value = rest.get(2..2 + len)?.to_vec();
    let mut rest = &rest[2 + len..];
    let mut mask = None;
    if let Some(after) = rest.strip_prefix(b"&") {
        mask = Some(after.get(..len)?.to_vec());
        rest = &after[len..];
    }
    let mut word = 1;
    if let Some(after) = rest.strip_prefix(b"~") {
        let (w, after) = number(after);
        word = w.unwrap_or(1).max(1);
        rest = after;
    }
    let mut range = 1;
    if let Some(after) = rest.strip_prefix(b"+") {
        let (r, after) = number(after);
        range = r.unwrap_or(1).max(1);
        rest = after;
    }
    match rest.strip_prefix(b"\n") {
        Some(after) => {
            let mut rule = Rule {
                indent: indent.unwrap_or(0) as u32,
                offset: offset?,
                range,
                value,
                mask,
            };
            host_order(&mut rule, word);
            Some((Some(rule), after))
        }
        None => {
            // Unknown extension: skip to the end of the line.
            let end = rest.iter().position(|&b| b == b'\n')?;
            Some((None, &rest[end + 1..]))
        }
    }
}

/// Values of 2- and 4-byte words are stored big-endian; on a little-endian
/// host they are compared byte-swapped (spec: "word-size").
fn host_order(rule: &mut Rule, word: usize) {
    if cfg!(target_endian = "big") || !(word == 2 || word == 4) {
        return;
    }
    if !rule.value.len().is_multiple_of(word) {
        return;
    }
    for chunk in rule.value.chunks_mut(word) {
        chunk.reverse();
    }
    if let Some(mask) = rule.mask.as_mut() {
        for chunk in mask.chunks_mut(word) {
            chunk.reverse();
        }
    }
}

/// A decimal number at the start of `bytes` (`None` when there is none).
fn number(bytes: &[u8]) -> (Option<usize>, &[u8]) {
    let digits = bytes.iter().take_while(|b| b.is_ascii_digit()).count();
    if digits == 0 {
        return (None, bytes);
    }
    let value = std::str::from_utf8(&bytes[..digits])
        .ok()
        .and_then(|s| s.parse().ok());
    (value, &bytes[digits..])
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// One rule line in the compiled format.
    pub(crate) fn rule(indent: u32, offset: usize, value: &[u8], extra: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        if indent > 0 {
            out.extend_from_slice(indent.to_string().as_bytes());
        }
        out.push(b'>');
        out.extend_from_slice(offset.to_string().as_bytes());
        out.push(b'=');
        out.extend_from_slice(&(value.len() as u16).to_be_bytes());
        out.extend_from_slice(value);
        out.extend_from_slice(extra);
        out.push(b'\n');
        out
    }

    fn file(sections: &[(&str, Vec<u8>)]) -> Vec<u8> {
        let mut out = HEADER.to_vec();
        for (header, rules) in sections {
            out.extend_from_slice(format!("[{header}]\n").as_bytes());
            out.extend_from_slice(rules);
        }
        out
    }

    #[test]
    fn a_simple_rule_and_the_priority_order() {
        let mut magic = Magic::default();
        magic.add_file(&file(&[
            ("50:application/zip", rule(0, 0, b"PK\x03\x04", b"")),
            ("80:application/pdf", rule(0, 0, b"%PDF-", b"")),
        ]));
        assert_eq!(magic.sniff(b"%PDF-1.7\n"), Some(("application/pdf", 80)));
        assert_eq!(
            magic.sniff(b"PK\x03\x04rest"),
            Some(("application/zip", 50))
        );
        assert_eq!(magic.sniff(b"plain"), None);
    }

    #[test]
    fn ranges_masks_and_refinements() {
        let mut rules = rule(0, 0, b"RIFF", b"");
        rules.extend(rule(1, 8, b"WEBP", b""));
        let mut magic = Magic::default();
        magic.add_file(&file(&[
            ("60:image/webp", rules),
            ("50:text/x-marker", rule(0, 0, b"END", b"+16")),
            ("40:image/x-masked", rule(0, 0, b"\x40", b"&\xf0")),
        ]));
        assert_eq!(magic.sniff(b"RIFF....WEBPVP8 ").unwrap().0, "image/webp");
        assert_eq!(magic.sniff(b"RIFF....WAVEfmt ").map(|m| m.0), None);
        assert_eq!(magic.sniff(b"xxxxxEND").unwrap().0, "text/x-marker");
        assert_eq!(magic.sniff(b"\x4f").unwrap().0, "image/x-masked");
    }

    #[test]
    fn word_sized_values_are_compared_in_host_order() {
        let mut magic = Magic::default();
        magic.add_file(&file(&[(
            "50:application/x-word",
            rule(0, 0, b"\x12\x34", b"~2"),
        )]));
        let host = 0x1234u16.to_ne_bytes();
        assert_eq!(magic.sniff(&host).unwrap().0, "application/x-word");
    }

    #[test]
    fn unknown_extensions_skip_the_line_and_garbage_stops_reading() {
        let mut rules = rule(0, 0, b"AB", b"!x");
        rules.extend(rule(0, 0, b"CD", b""));
        let mut magic = Magic::default();
        magic.add_file(&file(&[("50:text/x-cd", rules)]));
        assert_eq!(magic.sniff(b"CD").unwrap().0, "text/x-cd");
        assert_eq!(magic.sniff(b"AB"), None);
        let mut broken = Magic::default();
        broken.add_file(b"not magic");
        assert!(broken.is_empty());
    }
}
