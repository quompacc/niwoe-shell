//! The provider's DMARC verdict from `Authentication-Results` (RFC 8601).

/// Longer header values are not looked at.
const MAX_HEADER_LEN: usize = 16 * 1024;

/// Result of the provider's authenticity check, taken from
/// Authentication-Results.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dmarc {
    Pass,
    Fail,
    None,
}

/// One `dmarc=` result.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Found {
    Pass,
    Fail,
    /// Anything else: `none`, `temperror`, `permerror`, unknown words.
    Other,
}

/// `headers`: all Authentication-Results header values, topmost first.
///
/// Counted is only the provider's run: the topmost headers, one after the
/// other (other header types in between do not matter), as long as each
/// is well-formed, carries one of `trusted_ids` (the user's own provider)
/// and repeats no authserv-id of the run. The first header that breaks
/// this ends the run; it and everything below it is ignored, as anything
/// below the provider's own headers may come from the sender.
///
/// The `dmarc=` results of the run decide: `Pass` if at least one says
/// pass and none says anything else; `Fail` if one says fail, or if a pass
/// meets any other result (a conflict); `None` otherwise: no run, no
/// result, or only results such as `none` or `temperror`.
///
/// A `pass` counts only if its `header.from` property equals `from_domain`
/// (the ASCII domain of the message's single From address; ASCII case
/// ignored, otherwise exact: a subdomain or parent is another domain). A
/// pass without `header.from`, with another domain, or with no From domain
/// at all is treated like any other non-pass result: alone it gives
/// `None`, next to an aligned pass it is a conflict (`Fail`).
///
/// A header the sender forged with a trusted authserv-id counts only if it
/// directly follows the provider's run (or stands at the top because the
/// provider wrote none) and its id is not already in the run. That relies
/// on the provider removing or renaming incoming headers that bear its own
/// authserv-id (RFC 8601, section 5).
pub fn dmarc(headers: &[&str], trusted_ids: &[&str], from_domain: Option<&str>) -> Dmarc {
    let mut ids: Vec<String> = Vec::new();
    let mut found: Vec<Found> = Vec::new();
    for header in headers {
        let Some((id, results)) = parse(header, trusted_ids, from_domain) else {
            break;
        };
        // A provider writes each of its ids once; a repeat is most likely
        // a forged header right below the run.
        if ids.contains(&id) {
            break;
        }
        ids.push(id);
        found.extend(results);
    }
    let pass = found.contains(&Found::Pass);
    let fail = found.contains(&Found::Fail);
    let other = found.contains(&Found::Other);
    match (pass, fail, other) {
        (true, false, false) => Dmarc::Pass,
        (_, true, _) | (true, _, true) => Dmarc::Fail,
        _ => Dmarc::None,
    }
}

/// The authserv-id (lower case) and the `dmarc=` results of one header,
/// or `None` if it is malformed or its authserv-id is not trusted. A pass
/// whose `header.from` is not `from_domain` is returned as `Other`.
fn parse(
    header: &str,
    trusted_ids: &[&str],
    from_domain: Option<&str>,
) -> Option<(String, Vec<Found>)> {
    if header.len() > MAX_HEADER_LEN {
        return None;
    }
    let text = without_comments(header)?;
    let text = strip_prefix_ci(text.trim_start(), "authentication-results:").unwrap_or(&text);
    let mut parts = split_unquoted(text, ';').into_iter();
    // authserv-id [ CFWS authres-version ]
    let head: Vec<&str> = parts.next()?.split_whitespace().collect();
    let (id, version) = match head.as_slice() {
        [id] => (*id, None),
        [id, version] => (*id, Some(*version)),
        _ => return None,
    };
    if version.is_some_and(|v| v != "1") {
        return None;
    }
    let id = id
        .strip_prefix('"')
        .and_then(|i| i.strip_suffix('"'))
        .unwrap_or(id);
    // Exact match only: a trusted id as prefix or suffix of another id
    // ("mx.google.com.attacker.example") is another id.
    if id.is_empty() || !trusted_ids.iter().any(|t| t.eq_ignore_ascii_case(id)) {
        return None;
    }
    let mut results = Vec::new();
    for part in parts {
        let part = part.trim();
        // "none" means no checks were run.
        if part.is_empty() || part.eq_ignore_ascii_case("none") {
            continue;
        }
        let (method, rest) = part.split_once('=')?;
        // method [ "/" version ]
        let method = method.split('/').next().unwrap_or_default().trim();
        if !method.eq_ignore_ascii_case("dmarc") {
            continue;
        }
        let rest = rest.trim_start();
        let value = rest.split_whitespace().next()?;
        let aligned = || {
            let checked = header_from(&rest[value.len()..]);
            matches!((checked, from_domain), (Some(c), Some(f)) if c.eq_ignore_ascii_case(f))
        };
        results.push(if value.eq_ignore_ascii_case("pass") {
            if aligned() {
                Found::Pass
            } else {
                Found::Other
            }
        } else if value.eq_ignore_ascii_case("fail") {
            Found::Fail
        } else {
            Found::Other
        });
    }
    Some((id.to_ascii_lowercase(), results))
}

/// The value of the first `header.from` property in the properties after
/// a result (`ptype.property = value`, blanks around `=` allowed, quotes
/// removed). Comments are gone already.
fn header_from(properties: &str) -> Option<&str> {
    let tokens: Vec<&str> = properties.split_whitespace().collect();
    let mut i = 0;
    while i < tokens.len() {
        let token = tokens[i];
        // `name=value`, `name= value`, `name =value` or `name = value`.
        let (name, value) = match token.split_once('=') {
            Some((name, "")) => {
                i += 1;
                (name, tokens.get(i).copied())
            }
            Some((name, value)) => (name, Some(value)),
            None => match tokens.get(i + 1) {
                Some(&"=") => {
                    i += 2;
                    (token, tokens.get(i).copied())
                }
                Some(next) if next.starts_with('=') => {
                    i += 1;
                    (token, next.get(1..))
                }
                _ => (token, None),
            },
        };
        i += 1;
        if name.eq_ignore_ascii_case("header.from") {
            let value = value?;
            return Some(
                value
                    .strip_prefix('"')
                    .and_then(|v| v.strip_suffix('"'))
                    .unwrap_or(value),
            );
        }
    }
    None
}

fn strip_prefix_ci<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let head = text.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix)
        .then(|| &text[prefix.len()..])
}

/// Unfolds and replaces RFC 5322 comments (nested, with quoted pairs) by a
/// space; quoted strings are kept. `None` if a comment or quote is not
/// closed.
fn without_comments(header: &str) -> Option<String> {
    let mut out = String::with_capacity(header.len());
    let mut depth = 0usize;
    let mut quoted = false;
    let mut chars = header.chars();
    while let Some(c) = chars.next() {
        let c = if matches!(c, '\r' | '\n' | '\t') {
            ' '
        } else {
            c
        };
        match c {
            '\\' if quoted || depth > 0 => {
                let next = chars.next()?;
                if depth == 0 {
                    out.push('\\');
                    out.push(next);
                }
            }
            '"' if depth == 0 => {
                quoted = !quoted;
                out.push(c);
            }
            '(' if !quoted => depth += 1,
            ')' if !quoted => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    out.push(' ');
                }
            }
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    (depth == 0 && !quoted).then_some(out)
}

/// Splits at `sep` outside quoted strings.
fn split_unquoted(text: &str, sep: char) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut quoted = false;
    let mut escaped = false;
    let mut start = 0;
    for (i, c) in text.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' if quoted => escaped = true,
            '"' => quoted = !quoted,
            c if c == sep && !quoted => {
                parts.push(&text[start..i]);
                start = i + c.len_utf8();
            }
            _ => {}
        }
    }
    parts.push(&text[start..]);
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    const TRUSTED: &[&str] = &["mx.google.com"];
    const FROM: Option<&str> = Some("example.com");

    /// With the provider id and From domain most tests use.
    fn d(headers: &[&str]) -> Dmarc {
        dmarc(headers, TRUSTED, FROM)
    }

    #[test]
    fn results() {
        let pass = "mx.google.com;\r\n       dkim=pass header.i=@example.com;\r\n       spf=pass (google.com: domain of a@example.com designates 1.2.3.4) smtp.mailfrom=a@example.com;\r\n       dmarc=pass (p=REJECT sp=REJECT dis=NONE) header.from=example.com";
        assert_eq!(d(&[pass]), Dmarc::Pass);
        assert_eq!(
            d(&["MX.Google.com; dmarc=FAIL (p=NONE) header.from=x.example"]),
            Dmarc::Fail
        );
        assert_eq!(
            d(&["mx.google.com 1; dmarc = pass header.from = example.com"]),
            Dmarc::Pass
        );
        assert_eq!(d(&["mx.google.com; none"]), Dmarc::None);
        assert_eq!(
            d(&["mx.google.com; dmarc=bestguesspass header.from=example.com"]),
            Dmarc::None
        );
        assert_eq!(
            d(&["mx.google.com; dmarc=pass header.from=example.com; dmarc=fail"]),
            Dmarc::Fail
        );
        assert_eq!(
            d(&["mx.google.com; dmarc=temperror; dmarc=pass header.from=example.com"]),
            Dmarc::Fail
        );
        assert_eq!(d(&["mx.google.com; dmarc=temperror"]), Dmarc::None);
        assert_eq!(
            d(&["mx.google.com; dmarc=permerror; dmarc=fail"]),
            Dmarc::Fail
        );
        assert_eq!(d(&[]), Dmarc::None);
        assert_eq!(
            dmarc(
                &["mx.google.com; dmarc=pass header.from=example.com"],
                &[],
                FROM
            ),
            Dmarc::None
        );
    }

    #[test]
    fn pass_needs_the_from_domain() {
        // Case is ignored, nothing else.
        assert_eq!(
            d(&["mx.google.com; dmarc=pass header.from=EXAMPLE.com"]),
            Dmarc::Pass
        );
        assert_eq!(
            d(&["mx.google.com; dmarc=pass HEADER.FROM=\"example.com\""]),
            Dmarc::Pass
        );
        for other in [
            // No header.from at all.
            "mx.google.com; dmarc=pass",
            "mx.google.com; dmarc=pass (p=NONE) header.d=example.com",
            // Another domain, a subdomain, a parent, a trailing dot.
            "mx.google.com; dmarc=pass header.from=attacker.example",
            "mx.google.com; dmarc=pass header.from=mail.example.com",
            "mx.google.com; dmarc=pass header.from=com",
            "mx.google.com; dmarc=pass header.from=example.com.",
            "mx.google.com; dmarc=pass header.from=example.com.attacker.example",
            // A property that only ends with the name.
            "mx.google.com; dmarc=pass xheader.from=example.com",
            "mx.google.com; dmarc=pass header.from=",
        ] {
            assert_eq!(d(&[other]), Dmarc::None, "{other}");
        }
        // No From domain: no pass.
        assert_eq!(
            dmarc(
                &["mx.google.com; dmarc=pass header.from=example.com"],
                TRUSTED,
                None
            ),
            Dmarc::None
        );
        // A misaligned pass next to an aligned one is a conflict.
        assert_eq!(
            d(&[
                "mx.google.com; dmarc=pass header.from=example.com; dmarc=pass header.from=other.example"
            ]),
            Dmarc::Fail
        );
        // A fail needs no alignment.
        assert_eq!(d(&["mx.google.com; dmarc=fail"]), Dmarc::Fail);
    }

    #[test]
    fn header_from_forms() {
        assert_eq!(header_from(" header.from=a.example"), Some("a.example"));
        assert_eq!(header_from(" header.from= a.example"), Some("a.example"));
        assert_eq!(header_from(" header.from =a.example"), Some("a.example"));
        assert_eq!(header_from(" header.from = a.example"), Some("a.example"));
        assert_eq!(
            header_from(" policy.dmarc=reject header.from=a.example header.from=b.example"),
            Some("a.example")
        );
        assert_eq!(header_from(" header.from=\"a.example\""), Some("a.example"));
        assert_eq!(header_from(" header.from"), None);
        assert_eq!(header_from(" header.from ="), None);
        assert_eq!(header_from(""), None);
    }

    #[test]
    fn runs() {
        const RUN: &[&str] = &["a.example", "b.example", "c.example"];
        let d = |headers: &[&str]| dmarc(headers, RUN, FROM);
        // DMARC in the second header of the run.
        assert_eq!(
            d(&[
                "a.example; bimi=skipped",
                "b.example; dmarc=pass header.from=example.com"
            ]),
            Dmarc::Pass
        );
        // No result anywhere in the run.
        assert_eq!(
            d(&["a.example; spf=pass", "b.example; dkim=pass"]),
            Dmarc::None
        );
        // Pass and fail in one run.
        assert_eq!(
            d(&[
                "a.example; dmarc=pass header.from=example.com",
                "b.example; dmarc=fail"
            ]),
            Dmarc::Fail
        );
        // A foreign id ends the run; a pass below it does not count.
        assert_eq!(
            d(&[
                "a.example; spf=pass",
                "attacker.example; dmarc=pass header.from=example.com",
                "b.example; dmarc=pass header.from=example.com"
            ]),
            Dmarc::None
        );
        // So does a malformed header, even with a trusted id.
        assert_eq!(
            d(&[
                "a.example; dmarc=pass header.from=example.com",
                "b.example; dmarc=fail (open",
                "c.example; dmarc=fail"
            ]),
            Dmarc::Pass
        );
        assert_eq!(
            d(&[
                "a.example; dmarc=pass header.from=example.com",
                "b.example; garbage"
            ]),
            Dmarc::Pass
        );
        // A repeated id ends the run: a forged copy right below it.
        assert_eq!(
            d(&[
                "a.example; spf=pass",
                "A.example; dmarc=pass header.from=example.com"
            ]),
            Dmarc::None
        );
        assert_eq!(
            d(&[
                "a.example; dmarc=fail",
                "b.example; dkim=pass",
                "a.example; dmarc=pass header.from=example.com"
            ]),
            Dmarc::Fail
        );
        // Untrusted or malformed topmost header: nothing counts.
        assert_eq!(
            d(&[
                "attacker.example; dmarc=fail",
                "a.example; dmarc=pass header.from=example.com"
            ]),
            Dmarc::None
        );
        assert_eq!(
            d(&[
                "a.example dmarc=pass header.from=example.com",
                "b.example; dmarc=pass header.from=example.com"
            ]),
            Dmarc::None
        );
    }

    #[test]
    fn comments_and_quotes() {
        assert_eq!(
            d(&["mx.google.com (dmarc=fail; x); dmarc=pass header.from=example.com"]),
            Dmarc::Pass
        );
        // A quoted `;` does not split the result.
        assert_eq!(
            dmarc(
                &["(c) mx.google.com (nested (c)); dmarc=pass header.from=\"a;b\""],
                TRUSTED,
                Some("a;b")
            ),
            Dmarc::Pass
        );
        // A comment between value and property is dropped.
        assert_eq!(
            d(&[
                "mx.google.com; dmarc=pass (header.from=attacker.example) header.from=example.com"
            ]),
            Dmarc::Pass
        );
        assert_eq!(
            d(&["mx.google.com; dmarc=pass header.from=example.com (unclosed"]),
            Dmarc::None
        );
        assert_eq!(
            d(&["mx.google.com; dmarc=pass header.from=\"open"]),
            Dmarc::None
        );
        assert_eq!(
            d(&["\"mx.google.com\"; dmarc=pass header.from=example.com"]),
            Dmarc::Pass
        );
    }
}
