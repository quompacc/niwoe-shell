//! The one way to parse an SVG that somebody else made: a download in the
//! file dialog, a tray icon named by a program. usvg parses recursively
//! and follows references to files; a crafted file could overflow the
//! stack (which ends the process), read a device without end or wait on a
//! FIFO. Such files are refused before usvg sees them.

use resvg::usvg;

/// Elements inside each other. Real drawings stay far below.
const MAX_DEPTH: usize = 200;

/// So much stack is enough for each element that is worked on inside
/// another one.
const FRAME: usize = 16 << 10;
/// What every thread has.
const USUAL: usize = 2 << 20;
/// More than this is no drawing any more.
const MOST: usize = 256 << 20;

/// Work with the parsed drawing. `None` when it is broken or not harmless.
/// Pictures inside it are left out, compressed files (`svgz`) refused.
///
/// Masks, patterns and the like can use one another in a long chain, and
/// each is worked on inside the one before. A drawing with room for such a
/// chain gets a thread with a stack that is large enough for it.
pub fn with<T: Send>(data: &[u8], work: impl FnOnce(&usvg::Tree) -> Option<T> + Send) -> Option<T> {
    let text = std::str::from_utf8(data).ok()?;
    let stack = deepest(text)?.saturating_mul(FRAME);
    // The tree is taken down where it was put up: that goes as deep.
    let all = || parse(text).and_then(|tree| work(&tree));
    if stack <= USUAL / 2 {
        return all();
    }
    if stack > MOST {
        return None;
    }
    std::thread::scope(|scope| {
        let thread = std::thread::Builder::new().stack_size(stack + USUAL);
        thread.spawn_scoped(scope, all).ok()?.join().ok()?
    })
}

fn parse(text: &str) -> Option<usvg::Tree> {
    let options = usvg::Options {
        image_href_resolver: usvg::ImageHrefResolver {
            resolve_data: Box::new(|_, _, _| None),
            resolve_string: Box::new(|_, _| None),
        },
        ..usvg::Options::default()
    };
    usvg::Tree::from_str(text, &options).ok()
}

/// How many elements can be worked on inside each other at most, also by
/// using one another. `None`: nested too deep, or with entities that could
/// bring in more elements.
fn deepest(text: &str) -> Option<usize> {
    let mut depth = 0usize;
    let mut most = 0usize;
    // Where the outermost of those that are used by others began, and how
    // deep it goes; the sum of all of them; and how many use any element.
    let mut within: Option<(usize, usize)> = None;
    let (mut chain, mut uses) = (0usize, 0usize);
    let mut rest = text;
    while let Some(at) = rest.find('<') {
        rest = &rest[at..];
        let skipped = [("<!--", "-->"), ("<![CDATA[", "]]>"), ("<?", "?>")]
            .into_iter()
            .find(|(start, _)| rest.starts_with(start));
        if let Some((start, end)) = skipped {
            let body = &rest[start.len()..];
            let len = body.find(end)?;
            rest = &body[len + end.len()..];
        } else if let Some(body) = rest.strip_prefix("<!ENTITY") {
            if !plain_entity(body) {
                return None;
            }
            rest = body;
        } else if let Some(body) = rest.strip_prefix("<!") {
            rest = body;
        } else if let Some(body) = rest.strip_prefix("</") {
            depth = depth.saturating_sub(1);
            if let Some((_, deep)) = within.take_if(|(from, _)| *from >= depth) {
                chain += deep;
            }
            rest = body;
        } else {
            let end = tag_end(rest)?;
            let tag = &rest[1..end];
            let name = tag.split(|c: char| c.is_whitespace() || c == '/').next();
            let name = name.unwrap_or_default();
            let name = name.rsplit(':').next().unwrap_or_default();
            uses += usize::from(matches!(name, "use" | "feImage"));
            let used = matches!(name, "mask" | "clipPath" | "pattern" | "filter" | "marker");
            if used && within.is_none() {
                within = Some((depth, 1));
            }
            if !tag.ends_with('/') {
                depth += 1;
                if depth > MAX_DEPTH {
                    return None;
                }
                most = most.max(depth);
            }
            if let Some((from, deep)) = &mut within {
                *deep = (*deep).max(depth.saturating_sub(*from));
                if tag.ends_with('/') && *from == depth {
                    chain += *deep;
                    within = None;
                }
            }
            rest = &rest[end..];
        }
    }
    Some(most + chain + uses.saturating_mul(most))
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

    /// Whether it can be drawn.
    fn draws(data: &str) -> bool {
        let work = |tree: &usvg::Tree| {
            let mut to = resvg::tiny_skia::Pixmap::new(10, 10)?;
            resvg::render(tree, Default::default(), &mut to.as_mut());
            Some(())
        };
        with(data.as_bytes(), work).is_some()
    }

    fn harmless(text: &str) -> bool {
        deepest(text).is_some()
    }

    #[test]
    fn a_long_chain_of_masks_does_not_break_the_program() {
        for (tag, by) in [
            ("mask", "mask"),
            ("clipPath", "clip-path"),
            ("pattern width='1' height='1'", "fill"),
        ] {
            let name = tag.split(' ').next().unwrap();
            let chain = |n: usize| {
                let one = |i| {
                    let next = i + 1;
                    format!("<{tag} id='m{i}'><g><rect width='9' height='9' {by}='url(#m{next})'/></g></{name}>")
                };
                let all: String = (0..n).map(one).collect();
                svg(&format!(
                    "{all}<rect width='9' height='9' {by}='url(#m0)'/>"
                ))
            };
            // On the small stack of a thread, as in the programs.
            let few = std::thread::spawn({
                let few = chain(1500);
                move || draws(&few)
            });
            few.join().unwrap();
            assert!(!draws(&chain(100_000)), "{name}");
        }
    }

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
        assert!(draws(&nested(150)));
        assert!(!draws(&nested(5000)));
        assert!(!draws(&nested(100_000)));
        // Many side by side are no depth.
        let wide = svg(&"<g><rect width='1' height='1'/></g>".repeat(3000));
        assert!(draws(&wide));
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
        assert!(draws(&text));
    }

    #[test]
    fn compressed_files_are_refused() {
        assert!(with(&[0x1f, 0x8b, 8, 0, 0, 0], |_| Some(())).is_none());
    }
}
