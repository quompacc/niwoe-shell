//! Link targets: which URLs may be opened, how hosts are shown, and what
//! looks like phishing.

use std::ops::Range;

use unicode_script::{Script, UnicodeScript};
use url::{Host, Url};

use super::text::is_hidden;

/// Longer URLs are refused; real links in mails stay far below this.
const MAX_URL_LEN: usize = 16 * 1024;
/// Most links reported for one plain-text body.
const MAX_TEXT_LINKS: usize = 5000;

/// The checked link target, as stored in [`crate::Link::href`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    /// Normalised absolute URL exactly as it appears in the cleaned
    /// document's href.
    pub href: String,
    pub verdict: LinkVerdict,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkVerdict {
    Plain,
    Suspicious(Vec<LinkWarning>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LinkWarning {
    /// Visible text looks like a URL/domain different from the real target's
    /// registrable domain.
    TextShowsOtherDomain,
    /// Host is an IP literal.
    IpAddressHost,
    /// Host mixes scripts or is otherwise a likely homograph; shown in
    /// punycode.
    LookalikeDomain,
    /// URL carries userinfo ("https://bank.example@evil.example/").
    EmbeddedCredentials,
    /// Non-default port.
    UnusualPort,
}

/// A URL that may be opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckedUrl {
    /// Normalised, ASCII only (punycode hosts, percent-encoded path).
    pub url: String,
    /// Host for display (see [`display_host`]); for `mailto:` the domain of
    /// the first recipient, empty if there is none.
    pub display_host: String,
    pub warnings: Vec<LinkWarning>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UrlRefused {
    /// Anything but http, https and mailto.
    Scheme,
    /// Not an absolute URL, unparsable or too long.
    Malformed,
    /// `file:`, UNC (`\\host\share`, `//host/share`) or a drive path: would
    /// make Windows contact a server with the user's credentials.
    LocalPath,
}

/// Validates a URL the user wants to open (from a click). Only http, https
/// and mailto pass.
pub fn check_url(href: &str) -> Result<CheckedUrl, UrlRefused> {
    // As browsers do: outer controls and spaces are ignored, tabs and line
    // breaks inside are dropped.
    let trimmed = href.trim_matches(|c: char| c <= ' ');
    if trimmed.is_empty() || trimmed.len() > MAX_URL_LEN {
        return Err(UrlRefused::Malformed);
    }
    let compact: String = trimmed
        .chars()
        .filter(|c| !matches!(c, '\t' | '\n' | '\r'))
        .collect();
    if is_local_path(&compact) {
        return Err(UrlRefused::LocalPath);
    }
    let url = Url::parse(&compact).map_err(|_| UrlRefused::Malformed)?;
    match url.scheme() {
        "http" | "https" => check_web(url),
        "mailto" => Ok(check_mailto(url)),
        "file" => Err(UrlRefused::LocalPath),
        _ => Err(UrlRefused::Scheme),
    }
}

/// UNC paths and drive letters. A one-letter "scheme" is always a drive.
fn is_local_path(s: &str) -> bool {
    let b = s.as_bytes();
    let slash = |c: u8| c == b'/' || c == b'\\';
    (b.len() >= 2 && slash(b[0]) && slash(b[1]))
        || (b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':')
}

fn check_web(url: Url) -> Result<CheckedUrl, UrlRefused> {
    let mut warnings = Vec::new();
    let display = match url.host() {
        Some(Host::Domain(domain)) => {
            let (display, lookalike) = assess_domain(domain);
            if lookalike {
                warnings.push(LinkWarning::LookalikeDomain);
            }
            display
        }
        Some(ip) => {
            warnings.push(LinkWarning::IpAddressHost);
            ip.to_string()
        }
        None => return Err(UrlRefused::Malformed),
    };
    if !url.username().is_empty() || url.password().is_some() {
        warnings.push(LinkWarning::EmbeddedCredentials);
    }
    // The url crate drops default ports, so any port left is unusual.
    if url.port().is_some() {
        warnings.push(LinkWarning::UnusualPort);
    }
    Ok(CheckedUrl {
        url: url.as_str().to_owned(),
        display_host: display,
        warnings,
    })
}

fn check_mailto(url: Url) -> CheckedUrl {
    let mut warnings = Vec::new();
    let display = match mailto_domain(&url) {
        Some(domain) => {
            let (display, lookalike) = assess_host(&domain);
            if lookalike {
                warnings.push(LinkWarning::LookalikeDomain);
            }
            display
        }
        None => String::new(),
    };
    CheckedUrl {
        url: url.as_str().to_owned(),
        display_host: display,
        warnings,
    }
}

/// Domain of the first recipient of a `mailto:` URL.
fn mailto_domain(url: &Url) -> Option<String> {
    let path = percent_decode(url.path());
    let first = path.split(',').next()?.trim();
    let (_, domain) = first.rsplit_once('@')?;
    (!domain.is_empty()).then(|| domain.to_owned())
}

/// Decodes `%XX` sequences; invalid UTF-8 becomes U+FFFD.
pub(crate) fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| (c as char).to_digit(16);
        let digit = |at: usize| b.get(at).and_then(|d| hex(*d));
        let pair = digit(i + 1).zip(digit(i + 2));
        if let (b'%', Some((h, l))) = (b[i], pair) {
            // Two hex digits always fit into one byte.
            out.push(u8::try_from(h * 16 + l).unwrap_or(b'?'));
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Display host: ASCII lowercase; punycode for IDNs that mix scripts or
/// contain confusable characters, Unicode otherwise.
pub fn display_host(host: &str) -> String {
    assess_host(host).0
}

/// Display form of a host plus whether it is a likely homograph.
pub(super) fn assess_host(host: &str) -> (String, bool) {
    match Host::parse(host.trim().trim_end_matches('.')) {
        Ok(Host::Domain(ascii)) => assess_domain(&ascii),
        Ok(ip) => (ip.to_string(), false),
        // Not a valid host: show it escaped so nothing invisible or
        // misleading reaches the screen.
        Err(_) => (escape_host(host), true),
    }
}

fn escape_host(host: &str) -> String {
    let mut out = String::with_capacity(host.len());
    for c in host.chars() {
        if c.is_ascii_graphic() {
            out.push(c.to_ascii_lowercase());
        } else {
            out.extend(c.escape_unicode());
        }
    }
    out
}

/// `ascii` is a lowercase ASCII (punycode) domain as the url crate returns.
fn assess_domain(ascii: &str) -> (String, bool) {
    if !ascii.split('.').any(|label| label.starts_with("xn--")) {
        return (ascii.to_owned(), false);
    }
    let (unicode, result) = idna::domain_to_unicode(ascii);
    if result.is_err() {
        return (ascii.to_owned(), true);
    }
    let labels: Vec<&str> = unicode.split('.').collect();
    let tld_is_ascii = labels.last().is_some_and(|tld| tld.is_ascii());
    if labels.iter().any(|l| label_suspicious(l, tld_is_ascii)) {
        (ascii.to_owned(), true)
    } else {
        (unicode, false)
    }
}

/// Roughly Chrome's IDN display policy (UTS 39 "highly restrictive"): one
/// script per label, except the CJK combinations with Latin; no invisible or
/// combining characters next to Latin, Greek or Cyrillic; no characters
/// that are near-copies of ASCII letters; no labels made only of Cyrillic,
/// Greek or Armenian letters that look like Latin ones (under an ASCII TLD).
pub(super) fn label_suspicious(label: &str, tld_is_ascii: bool) -> bool {
    let mut scripts: Vec<Script> = Vec::new();
    let mut inherited = false;
    for c in label.chars() {
        if is_hidden(c) || is_confusable_latin(c) {
            return true;
        }
        match c.script() {
            Script::Common => {}
            Script::Inherited => inherited = true,
            Script::Unknown => return true,
            s if !s.is_recommended() => return true,
            s => {
                if !scripts.contains(&s) {
                    scripts.push(s);
                }
            }
        }
    }
    let european = |s: &Script| matches!(s, Script::Latin | Script::Greek | Script::Cyrillic);
    if inherited && scripts.iter().any(european) {
        return true;
    }
    let within = |allowed: &[Script]| scripts.iter().all(|s| allowed.contains(s));
    let mixed = scripts.len() > 1
        && !within(&[
            Script::Latin,
            Script::Han,
            Script::Hiragana,
            Script::Katakana,
        ])
        && !within(&[Script::Latin, Script::Han, Script::Bopomofo])
        && !within(&[Script::Latin, Script::Han, Script::Hangul]);
    if mixed {
        return true;
    }
    if tld_is_ascii {
        let letters = || label.chars().filter(|c| c.script() != Script::Common);
        let only = |set: &str| letters().next().is_some() && letters().all(|c| set.contains(c));
        match scripts.first() {
            Some(Script::Cyrillic) => only("асԁеһіјӏорԛѕԝхуъьҽпгѵѡ"),
            Some(Script::Greek) => only("αικνορυχω"),
            Some(Script::Armenian) => only("օսհոցզ"),
            _ => false,
        }
    } else {
        false
    }
}

/// Latin letters outside the common European alphabets that look like
/// plain ASCII letters (dotless i, long s, IPA and small capitals, letters
/// with dots below/above from Latin Extended Additional, ...).
fn is_confusable_latin(c: char) -> bool {
    matches!(
        c,
        '\u{0131}'               // ı
            | '\u{0138}'         // ĸ
            | '\u{017F}'         // ſ
            | '\u{0180}'..='\u{0217}'
            | '\u{021C}'..='\u{024F}' // Latin Extended-B, except Romanian ș ț
            | '\u{0250}'..='\u{02AF}' // IPA
            | '\u{1D00}'..='\u{1DBF}' // phonetic extensions
            | '\u{1E00}'..='\u{1EFF}' // Latin Extended Additional
            | '\u{2C60}'..='\u{2C7F}'
            | '\u{A720}'..='\u{A7FF}'
            | '\u{AB30}'..='\u{AB6F}'
    )
}

/// The registrable domain ("bank.example" for "login.bank.example") of an
/// ASCII host, by the public suffix list; IP literals and hosts without a
/// known registrable part are returned whole.
pub(super) fn registrable(ascii_host: &str) -> String {
    let host = ascii_host.trim_end_matches('.').to_ascii_lowercase();
    if host.starts_with('[') || host.parse::<std::net::IpAddr>().is_ok() {
        return host;
    }
    match psl::domain_str(&host) {
        Some(domain) => domain.to_owned(),
        None => host,
    }
}

/// Host or mail domain a checked URL leads to, ASCII.
fn target_host(url: &Url) -> Option<String> {
    match url.scheme() {
        "mailto" => {
            let domain = mailto_domain(url)?;
            match Host::parse(&domain).ok()? {
                Host::Domain(d) => Some(d),
                ip => Some(ip.to_string()),
            }
        }
        _ => url.host_str().map(str::to_owned),
    }
}

/// Checks a link from an HTML part: the target plus the visible text.
/// `None` if the target may not be opened.
pub fn link_from_html(href: &str, text: &str) -> Option<(CheckedUrl, Link)> {
    let checked = check_url(href).ok()?;
    let mut warnings = checked.warnings.clone();
    let target = Url::parse(&checked.url).ok();
    if let Some(target) = target.as_ref().and_then(target_host) {
        let target = registrable(&target);
        if domains_in_text(text)
            .iter()
            .any(|shown| registrable(shown) != target)
        {
            warnings.insert(0, LinkWarning::TextShowsOtherDomain);
        }
    }
    let link = Link {
        href: checked.url.clone(),
        verdict: verdict(warnings),
    };
    Some((checked, link))
}

fn verdict(warnings: Vec<LinkWarning>) -> LinkVerdict {
    if warnings.is_empty() {
        LinkVerdict::Plain
    } else {
        LinkVerdict::Suspicious(warnings)
    }
}

/// Hosts (ASCII) that visible text presents as a URL, domain or address.
fn domains_in_text(text: &str) -> Vec<String> {
    let separators = |c: char| {
        c.is_whitespace()
            || is_hidden(c)
            || matches!(
                c,
                '<' | '>'
                    | '('
                    | ')'
                    | '['
                    | ']'
                    | '{'
                    | '}'
                    | '"'
                    | '\''
                    | '«'
                    | '»'
                    | ','
                    | ';'
                    | '|'
            )
    };
    let mut hosts = Vec::new();
    for token in text.split(separators) {
        let token = token.trim_matches(|c: char| matches!(c, '.' | ':' | '!' | '?' | '*'));
        let host = host_in_token(token);
        hosts.extend(host.filter(|h| !hosts.contains(h)));
    }
    hosts
}

fn host_in_token(token: &str) -> Option<String> {
    if token.contains("://") {
        let url = Url::parse(token).ok()?;
        return matches!(url.scheme(), "http" | "https")
            .then(|| url.host_str().map(str::to_owned))
            .flatten();
    }
    let after_at = token.rsplit('@').next().unwrap_or(token);
    let candidate = after_at.split(['/', '?', '#']).next().unwrap_or_default();
    if !candidate.contains('.') || candidate.starts_with('.') || candidate.ends_with('.') {
        return None;
    }
    match Host::parse(candidate).ok()? {
        Host::Domain(ascii) => psl::suffix(ascii.as_bytes())
            .is_some_and(|s| s.is_known())
            .then_some(ascii),
        // Only the usual dotted quad counts; "1.5" in text is a number.
        Host::Ipv4(ip) => {
            let dotted = candidate.split('.').count() == 4
                && candidate.chars().all(|c| c.is_ascii_digit() || c == '.');
            dotted.then(|| ip.to_string())
        }
        Host::Ipv6(_) => None,
    }
}

/// Finds http/https links in a plain-text body, also without that beginning: byte ranges plus the
/// checked link.
pub fn links_in_text(text: &str) -> Vec<(Range<usize>, Link)> {
    let lower = text.to_ascii_lowercase();
    let mut found = Vec::new();
    let mut from = 0;
    // Many leave the first part out; what is meant is safe to add.
    const BEGINNINGS: [(&str, &str); 3] = [("http://", ""), ("https://", ""), ("www.", "https://")];
    while let Some(offset) = lower[from..].find(['h', 'w']) {
        let start = from + offset;
        let begins = |(word, _): &&(&str, &str)| lower[start..].starts_with(word);
        let Some((word, missing)) = BEGINNINGS.iter().find(begins) else {
            from = start + 1;
            continue;
        };
        let scheme_end = start + word.len();
        let boundary = text[..start]
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_alphanumeric());
        let end = url_end(text, scheme_end);
        from = end.max(scheme_end);
        if !boundary || end <= scheme_end {
            continue;
        }
        if let Ok(checked) = check_url(&format!("{missing}{}", &text[start..end])) {
            found.push((
                start..end,
                Link {
                    href: checked.url,
                    verdict: verdict(checked.warnings),
                },
            ));
            if found.len() >= MAX_TEXT_LINKS {
                break;
            }
        }
    }
    found
}

/// End of a URL starting before `from`: up to whitespace or characters that
/// never end up inside a link in running text, minus trailing punctuation
/// and unbalanced closing brackets.
fn url_end(text: &str, from: usize) -> usize {
    let stop = |c: char| {
        c.is_whitespace()
            || is_hidden(c)
            || matches!(
                c,
                '<' | '>' | '"' | '`' | '\u{3000}'..='\u{303F}' | '\u{FF08}' | '\u{FF09}'
            )
    };
    let mut end = text[from..]
        .find(stop)
        .map_or(text.len(), |offset| from + offset);
    loop {
        let candidate = &text[from..end];
        let Some(last) = candidate.chars().next_back() else {
            break;
        };
        let unbalanced = |open: char, close: char| {
            last == close && candidate.matches(close).count() > candidate.matches(open).count()
        };
        if matches!(last, '.' | ',' | ':' | ';' | '!' | '?' | '\'' | '*')
            || unbalanced('(', ')')
            || unbalanced('[', ']')
        {
            end -= last.len_utf8();
        } else {
            break;
        }
    }
    end
}

#[cfg(test)]
#[path = "link_tests.rs"]
mod tests;
