//! CSS from mails: kept for layout, stripped of everything that can reach
//! the network or run code.
//!
//! The filter does not try to repair anything. It splits style sheets into
//! rules and declaration lists into declarations, drops every piece whose
//! text contains a dangerous construct, and finally checks the whole
//! result again: if anything dangerous is still visible (for example
//! because the splitting differed from the browser's), the whole sheet or
//! attribute is dropped. The check runs on the text with CSS escapes
//! decoded and in lower case, once as is and once without comments and
//! whitespace, so it errs towards dropping.

/// Constructs that load something or run code. Matched against decoded,
/// lower-cased text, with and without comments and whitespace.
const BLOCKED: &[&str] = &[
    "url(",
    "src(",
    "image(",
    "image-set(",
    "cross-fade(",
    "element(",
    "attr(",
    "expression(",
    "@import",
    "@font-face",
    "behavior",
    "binding",
    "javascript:",
    "vbscript:",
];

/// Deeper nesting of `@media`/`@supports` blocks is dropped.
const MAX_NESTING: usize = 8;

/// Filters the value of a `style` attribute. Returns an empty string if
/// nothing is left.
pub(super) fn filter_declarations(css: &str) -> String {
    let kept: Vec<&str> = split_declarations(css)
        .into_iter()
        .map(str::trim)
        .filter(|d| !d.is_empty() && !is_suspicious(d))
        .collect();
    let out = kept.join("; ");
    if is_suspicious(&out) {
        String::new()
    } else {
        out
    }
}

/// Filters the text of a `<style>` element. The result is written raw into
/// the element, so it must not be able to close it.
pub(super) fn filter_stylesheet(css: &str) -> String {
    let out = filter_rules(css, 0);
    if is_suspicious(&out) || out.contains("</") {
        String::new()
    } else {
        out
    }
}

fn filter_rules(css: &str, depth: usize) -> String {
    if depth > MAX_NESTING {
        return String::new();
    }
    let mut out = String::new();
    for (prelude, block) in split_rules(css) {
        let prelude = prelude.trim();
        if is_suspicious(prelude) {
            continue;
        }
        let Some(body) = block else {
            // An at-rule without block (@charset, @layer a, b;).
            out.push_str(prelude);
            out.push_str(";\n");
            continue;
        };
        let body = match at_rule_name(prelude).as_deref() {
            None => filter_declarations(body),
            Some(
                "media" | "supports" | "container" | "layer" | "scope" | "starting-style"
                | "document" | "-moz-document",
            ) => filter_rules(body, depth + 1),
            Some("page") => filter_declarations(body),
            Some("font-face" | "import") => continue,
            // @keyframes, @counter-style, unknown: all or nothing.
            Some(_) if is_suspicious(body) => continue,
            Some(_) => body.trim().to_owned(),
        };
        out.push_str(prelude);
        out.push_str(" {");
        out.push_str(&body);
        out.push_str("}\n");
    }
    out
}

/// Name of an at-rule, decoded and lower case, or `None` for a qualified
/// rule (selector).
fn at_rule_name(prelude: &str) -> Option<String> {
    let decoded = strip_comments(&decode(prelude));
    let mut rest = decoded.trim_start();
    // HTML comment markers (CDO, CDC) are ignored in style sheets.
    while let Some(after) = rest
        .strip_prefix("<!--")
        .or_else(|| rest.strip_prefix("-->"))
    {
        rest = after.trim_start();
    }
    let name = rest.strip_prefix('@')?;
    Some(
        name.chars()
            .take_while(|c| c.is_alphanumeric() || *c == '-' || *c == '_')
            .collect(),
    )
}

/// True if a `style` attribute hides the element or makes it at most 2
/// pixels wide or high: `display:none`, `visibility:hidden|collapse`,
/// `opacity` at most 0.01, `width`, `height`, `max-width` or `max-height`
/// at most 2px (or zero in any unit). Any such declaration counts, even if
/// a later one overrides it: a false hit only hides an image.
pub(super) fn hides_element(style: &str) -> bool {
    let decoded = strip_comments(&decode(style));
    split_declarations(&decoded).into_iter().any(|declaration| {
        let Some((property, value)) = declaration.split_once(':') else {
            return false;
        };
        // `!important` and anything after it.
        let value = value.split('!').next().unwrap_or_default().trim();
        match property.trim() {
            "display" => value == "none",
            "visibility" => value == "hidden" || value == "collapse",
            "opacity" => match number_and_unit(value) {
                Some((n, "")) => n <= 0.01,
                Some((n, "%")) => n <= 1.0,
                _ => false,
            },
            "width" | "height" | "max-width" | "max-height" => match number_and_unit(value) {
                Some((n, "" | "px")) => n <= 2.0,
                Some((n, _)) => n == 0.0,
                None => false,
            },
            _ => false,
        }
    })
}

/// A non-negative CSS number and the unit right after it (`1.5px` gives
/// `(1.5, "px")`).
fn number_and_unit(value: &str) -> Option<(f64, &str)> {
    let end = value
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(value.len());
    let number = value[..end].parse().ok()?;
    Some((number, value[end..].trim()))
}

/// True if the text contains anything from [`BLOCKED`] in any spelling.
fn is_suspicious(css: &str) -> bool {
    let decoded = decode(css);
    let compact: String = strip_comments(&decoded)
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    BLOCKED
        .iter()
        .any(|b| decoded.contains(b) || compact.contains(b))
}

/// Decodes CSS escapes (`\75`, `\000075 `, `\u`) and lower-cases. Escaped
/// line breaks are dropped. Invalid code points become U+FFFD, as in the
/// browser.
fn decode(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut chars = css.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.extend(c.to_lowercase());
            continue;
        }
        let mut value: u32 = 0;
        let mut digits = 0;
        while digits < 6 {
            match chars.peek().and_then(|c| c.to_digit(16)) {
                Some(d) => {
                    value = value * 16 + d;
                    digits += 1;
                    chars.next();
                }
                None => break,
            }
        }
        if digits > 0 {
            // One whitespace character after a hex escape belongs to it.
            if chars.peek().is_some_and(|c| c.is_ascii_whitespace()) {
                chars.next();
            }
            let decoded = char::from_u32(value)
                .filter(|&c| c != '\0')
                .unwrap_or('\u{FFFD}');
            out.extend(decoded.to_lowercase());
        } else {
            match chars.next() {
                Some('\n' | '\r' | '\u{0C}') | None => {}
                Some(other) => out.extend(other.to_lowercase()),
            }
        }
    }
    out
}

/// Removes `/* ... */` without regard to strings. Only used for the extra,
/// stricter check, so cutting through a string can only cause a drop.
fn strip_comments(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        match rest[start + 2..].find("*/") {
            Some(end) => rest = &rest[start + 2 + end + 2..],
            None => return out,
        }
    }
    out.push_str(rest);
    out
}

/// A small scanner that knows strings, comments, escapes and brackets.
struct Scanner<'a> {
    text: &'a str,
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Scanner<'a> {
    fn new(text: &'a str) -> Self {
        Scanner {
            text,
            bytes: text.as_bytes(),
            pos: 0,
        }
    }

    /// Skips a backslash and the whole character after it.
    fn skip_escape(&mut self) {
        self.pos += 1;
        if self.pos < self.bytes.len() {
            self.pos += 1;
            while self.pos < self.bytes.len() && !self.text.is_char_boundary(self.pos) {
                self.pos += 1;
            }
        }
    }

    /// Advances over one token-like unit (a string, a comment, an escape or
    /// a single byte) and returns the byte it started with, or `None` if
    /// the unit was a string, comment or escape.
    fn step(&mut self) -> Option<u8> {
        let b = self.bytes[self.pos];
        match b {
            b'\\' => {
                self.skip_escape();
                None
            }
            b'"' | b'\'' => {
                self.pos += 1;
                while self.pos < self.bytes.len() {
                    match self.bytes[self.pos] {
                        b'\\' => self.skip_escape(),
                        // An unescaped line break ends a string.
                        c if c == b || c == b'\n' => {
                            self.pos += 1;
                            break;
                        }
                        _ => self.pos += 1,
                    }
                }
                self.pos = self.pos.min(self.bytes.len());
                None
            }
            b'/' if self.bytes.get(self.pos + 1) == Some(&b'*') => {
                self.pos = match find(&self.bytes[self.pos + 2..], b"*/") {
                    Some(end) => self.pos + 2 + end + 2,
                    None => self.bytes.len(),
                };
                None
            }
            _ => {
                self.pos += 1;
                Some(b)
            }
        }
    }

    fn done(&self) -> bool {
        self.pos >= self.bytes.len()
    }
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// Splits a declaration list at `;` outside strings, comments and
/// brackets.
fn split_declarations(css: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut scanner = Scanner::new(css);
    let mut start = 0;
    let mut depth: usize = 0;
    while !scanner.done() {
        match scanner.step() {
            Some(b'(' | b'[' | b'{') => depth += 1,
            Some(b')' | b']' | b'}') => depth = depth.saturating_sub(1),
            Some(b';') if depth == 0 => {
                parts.push(slice(css, start, scanner.pos - 1));
                start = scanner.pos;
            }
            _ => {}
        }
    }
    parts.push(slice(css, start, css.len()));
    parts
}

/// Splits a style sheet into (prelude, block) pairs. At-rules without a
/// block end at `;` and have no block. A rule left open at the end is
/// closed, as browsers do; a prelude without any block is dropped.
fn split_rules(css: &str) -> Vec<(&str, Option<&str>)> {
    let mut rules = Vec::new();
    let mut scanner = Scanner::new(css);
    let mut start = 0;
    let mut depth: usize = 0;
    while !scanner.done() {
        match scanner.step() {
            Some(b'(' | b'[') => depth += 1,
            Some(b')' | b']') => depth = depth.saturating_sub(1),
            Some(b';')
                if depth == 0 && slice(css, start, scanner.pos).trim_start().starts_with('@') =>
            {
                rules.push((slice(css, start, scanner.pos - 1), None));
                start = scanner.pos;
            }
            Some(b'{') if depth == 0 => {
                let prelude = slice(css, start, scanner.pos - 1);
                let body_start = scanner.pos;
                let mut level = 1;
                let mut body_end = css.len();
                while !scanner.done() {
                    match scanner.step() {
                        Some(b'{') => level += 1,
                        Some(b'}') => {
                            level -= 1;
                            if level == 0 {
                                body_end = scanner.pos - 1;
                                break;
                            }
                        }
                        _ => {}
                    }
                }
                rules.push((prelude, Some(slice(css, body_start, body_end))));
                start = scanner.pos;
                depth = 0;
            }
            _ => {}
        }
    }
    rules
}

/// `&css[start..end]`. The scanner only stops on character boundaries, so
/// the empty fallback is never taken.
fn slice(css: &str, start: usize, end: usize) -> &str {
    css.get(start..end.min(css.len())).unwrap_or_default()
}

#[cfg(test)]
#[path = "css_tests.rs"]
mod tests;
