//! The one way to parse an SVG that somebody else made: a download in the
//! file dialog, a tray icon named by a program. usvg parses recursively
//! and follows references to files; a crafted file could overflow the
//! stack (which ends the process), read a device without end or wait on a
//! FIFO. Such files are refused before usvg sees them.

use resvg::usvg;

/// Elements inside each other. Real drawings stay far below.
const MAX_DEPTH: usize = 200;

/// The parsed drawing, or `None` when it is broken or not harmless.
/// Pictures inside it are left out, compressed files (`svgz`) refused.
pub fn parse(data: &[u8]) -> Option<usvg::Tree> {
    let text = std::str::from_utf8(data).ok()?;
    if !harmless(text) {
        return None;
    }
    let options = usvg::Options {
        image_href_resolver: usvg::ImageHrefResolver {
            resolve_data: Box::new(|_, _, _| None),
            resolve_string: Box::new(|_, _| None),
        },
        ..usvg::Options::default()
    };
    usvg::Tree::from_str(text, &options).ok()
}

/// Not nested too deep, and no entities that could bring in more elements.
fn harmless(text: &str) -> bool {
    let mut depth = 0usize;
    let mut rest = text;
    while let Some(at) = rest.find('<') {
        rest = &rest[at..];
        let skipped = [("<!--", "-->"), ("<![CDATA[", "]]>"), ("<?", "?>")]
            .into_iter()
            .find(|(start, _)| rest.starts_with(start));
        if let Some((start, end)) = skipped {
            let body = &rest[start.len()..];
            let Some(len) = body.find(end) else {
                return false;
            };
            rest = &body[len + end.len()..];
        } else if let Some(body) = rest.strip_prefix("<!ENTITY") {
            if !plain_entity(body) {
                return false;
            }
            rest = body;
        } else if let Some(body) = rest.strip_prefix("<!") {
            rest = body;
        } else if let Some(body) = rest.strip_prefix("</") {
            depth = depth.saturating_sub(1);
            rest = body;
        } else {
            let Some(end) = tag_end(rest) else {
                return false;
            };
            if !rest[..end].ends_with('/') {
                depth += 1;
                if depth > MAX_DEPTH {
                    return false;
                }
            }
            rest = &rest[end..];
        }
    }
    true
}

/// Where the `>` of the tag at the start of `text` is, outside quotes.
fn tag_end(text: &str) -> Option<usize> {
    let mut quote = None;
    for (i, b) in text.bytes().enumerate() {
        match quote {
            Some(q) if b == q => quote = None,
            Some(_) => {}
            None if b == b'"' || b == b'\'' => quote = Some(b),
            None if b == b'>' => return Some(i),
            None => {}
        }
    }
    None
}

/// Drawing programs name their XML namespaces with entities; those are
/// plain text. A value with markup or further references is refused.
fn plain_entity(body: &str) -> bool {
    let Some(start) = body.find(['"', '\'']) else {
        return false;
    };
    let quote = char::from(body.as_bytes()[start]);
    let value = &body[start + 1..];
    value
        .find(quote)
        .is_some_and(|end| !value[..end].contains(['<', '&', '%']))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn svg(inside: &str) -> String {
        format!("<svg xmlns='http://www.w3.org/2000/svg' xmlns:xlink='http://www.w3.org/1999/xlink' width='10' height='10'>{inside}</svg>")
    }

    #[test]
    fn deep_nesting_is_refused_and_ordinary_nesting_is_not() {
        let nested = |n: usize| {
            svg(&format!(
                "{}<rect width='1' height='1'/>{}",
                "<g>".repeat(n),
                "</g>".repeat(n)
            ))
        };
        assert!(parse(nested(150).as_bytes()).is_some());
        assert!(parse(nested(5000).as_bytes()).is_none());
        assert!(parse(nested(100_000).as_bytes()).is_none());
        // Many side by side are no depth.
        let wide = svg(&"<g><rect width='1' height='1'/></g>".repeat(3000));
        assert!(parse(wide.as_bytes()).is_some());
    }

    #[test]
    fn hiding_the_nesting_does_not_help() {
        let deep = "<g>".repeat(300);
        for text in [
            svg(&format!("<!-- </g></g> -->{deep}")),
            svg(&"<g a='/>'>".repeat(300)),
            svg(&"<g a=\"</g>\">".repeat(300)),
            svg(&"<g><![CDATA[</g>]]>".repeat(300)),
        ] {
            assert!(!harmless(&text), "{}", &text[..160]);
        }
        let entity = |value: &str| format!("<!DOCTYPE svg [<!ENTITY a {value}>]>{}", svg("&a;"));
        assert!(!harmless(&entity("'<g><g>'")));
        assert!(!harmless(&entity("'&#60;g>'")));
        assert!(harmless(&entity("'http://ns.adobe.com/x'")));
    }

    #[test]
    fn files_named_inside_are_never_opened() {
        // Would read without end if it were followed.
        let text = svg(
            "<image width='10' height='10' xlink:href='/dev/zero'/><rect width='1' height='1'/>",
        );
        assert!(parse(text.as_bytes()).is_some());
    }

    #[test]
    fn compressed_files_are_refused() {
        assert!(parse(&[0x1f, 0x8b, 8, 0, 0, 0]).is_none());
    }
}
