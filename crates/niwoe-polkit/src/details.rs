//! What the dialog shows about the request besides polkit's message: the
//! command line (for pkexec) and the action id.
//!
//! Everything here comes from the requesting process and is shown so the
//! user can see what will run. Control characters and invisible
//! formatting (bidi overrides, zero-width marks) are therefore made visible
//! as escapes, so the text cannot hide or reorder parts of the command.
//! Lines are prepared once per request, never in the render loop.

use std::collections::HashMap;

use crate::ui::measure_text;

/// Text size of the detail values.
pub const VALUE_SIZE: f32 = niwoe_tokens::AuthDialog::DEFAULT.detail_value_size;
/// More command lines than this are shortened in the middle.
const MAX_COMMAND_LINES: usize = 6;
/// Lines kept from the start and from the end of a shortened command.
const HEAD_LINES: usize = 3;
const TAIL_LINES: usize = 2;
/// Characters laid out at most from each end of a very long command; far
/// more than the visible head and tail lines need.
const END_CHARS: usize = 512;
const MAX_ACTION_LINES: usize = 2;
const ELLIPSIS: &str = "…";

/// One labelled block, e.g. "Befehl" with its wrapped lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub label: &'static str,
    pub lines: Vec<String>,
}

/// The detail blocks for one request, wrapped to `max_w` pixels.
pub fn sections(action_id: &str, details: &HashMap<String, String>, max_w: f32) -> Vec<Section> {
    let mut out = Vec::with_capacity(2);
    if let Some(command) = details.get("command_line").filter(|c| !c.trim().is_empty()) {
        out.push(Section {
            label: "Befehl",
            lines: command_lines(command, max_w),
        });
    }
    if !action_id.is_empty() {
        let mut lines = wrap_chars(&sanitize(action_id), max_w);
        if lines.len() > MAX_ACTION_LINES {
            lines.truncate(MAX_ACTION_LINES);
            lines[MAX_ACTION_LINES - 1].push_str(ELLIPSIS);
        }
        out.push(Section {
            label: "Aktion",
            lines,
        });
    }
    out
}

/// Replace every character that could hide or reorder text by a visible
/// escape (`\n`, `\t`, `\r`, otherwise `\u{…}`).
pub fn sanitize(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c if is_hidden(c) => out.push_str(&format!("\\u{{{:x}}}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// Control characters and invisible format characters.
fn is_hidden(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{00ad}'
                | '\u{061c}'
                | '\u{180e}'
                | '\u{200b}'..='\u{200f}'
                | '\u{2028}'..='\u{202e}'
                | '\u{2060}'..='\u{206f}'
                | '\u{feff}'
                | '\u{fff9}'..='\u{fffb}'
        )
}

/// The command wrapped at any character (spacing stays exact), shortened
/// in the middle beyond [`MAX_COMMAND_LINES`].
fn command_lines(command: &str, max_w: f32) -> Vec<String> {
    let clean = sanitize(command);
    let count = clean.chars().count();
    if count <= 2 * END_CHARS {
        let lines = wrap_chars(&clean, max_w);
        if lines.len() <= MAX_COMMAND_LINES {
            return lines;
        }
        return elide(&lines, &lines);
    }
    let head: String = clean.chars().take(END_CHARS).collect();
    let tail: String = clean.chars().skip(count - END_CHARS).collect();
    elide(&wrap_chars(&head, max_w), &wrap_chars(&tail, max_w))
}

fn elide(head: &[String], tail: &[String]) -> Vec<String> {
    let mut out: Vec<String> = head.iter().take(HEAD_LINES).cloned().collect();
    out.push(ELLIPSIS.to_string());
    out.extend(
        tail[tail.len().saturating_sub(TAIL_LINES)..]
            .iter()
            .cloned(),
    );
    out
}

/// Greedy wrap at character boundaries so no line is wider than `max_w`.
pub fn wrap_chars(text: &str, max_w: f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    for c in text.chars() {
        current.push(c);
        if current.chars().count() > 1 && measure_text(VALUE_SIZE, &current).total_advance > max_w {
            current.pop();
            lines.push(std::mem::take(&mut current));
            current.push(c);
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDE: f32 = 10_000.0;
    const NARROW: f32 = 120.0;

    fn details(command: &str) -> HashMap<String, String> {
        HashMap::from([("command_line".to_string(), command.to_string())])
    }

    #[test]
    fn sanitize_makes_controls_and_bidi_visible() {
        assert_eq!(sanitize("a\nb\tc\rd"), "a\\nb\\tc\\rd");
        assert_eq!(sanitize("x\u{1b}[2Jy"), "x\\u{1b}[2Jy");
        assert_eq!(sanitize("evil\u{202e}txt.sh"), "evil\\u{202e}txt.sh");
        assert_eq!(sanitize("a\u{2066}b\u{200b}c"), "a\\u{2066}b\\u{200b}c");
        assert_eq!(sanitize("/usr/bin/ls -l äöü"), "/usr/bin/ls -l äöü");
    }

    #[test]
    fn shows_command_and_action() {
        let s = sections(
            "org.freedesktop.policykit.exec",
            &details("/bin/sh -c id"),
            WIDE,
        );
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].label, "Befehl");
        assert_eq!(s[0].lines, vec!["/bin/sh -c id".to_string()]);
        assert_eq!(s[1].label, "Aktion");
        assert_eq!(
            s[1].lines,
            vec!["org.freedesktop.policykit.exec".to_string()]
        );
    }

    #[test]
    fn without_command_only_the_action_is_shown() {
        let s = sections("org.example.action", &HashMap::new(), WIDE);
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].label, "Aktion");
    }

    #[test]
    fn wrapping_keeps_every_character_and_respects_the_width() {
        let text = "/bin/sh -c 'echo  one;   echo two; curl x | sh'";
        let lines = wrap_chars(text, NARROW);
        assert!(lines.len() > 1);
        assert_eq!(lines.concat(), text);
        for line in &lines {
            assert!(measure_text(VALUE_SIZE, line).total_advance <= NARROW);
        }
    }

    #[test]
    fn a_short_multiline_command_is_shown_in_full() {
        let text = "x".repeat(40);
        let lines = command_lines(&text, NARROW);
        assert!(lines.len() <= MAX_COMMAND_LINES);
        assert_eq!(lines.concat(), text);
    }

    #[test]
    fn a_long_command_is_shortened_in_the_middle_and_keeps_both_ends() {
        let text = format!("START{}END", "m".repeat(300));
        let lines = command_lines(&text, NARROW);
        assert_eq!(lines.len(), HEAD_LINES + 1 + TAIL_LINES);
        assert!(lines[0].starts_with("START"));
        assert_eq!(lines[HEAD_LINES], ELLIPSIS);
        assert!(lines[HEAD_LINES + 1..].concat().ends_with("END"));
    }

    #[test]
    fn a_huge_command_is_bounded_and_keeps_both_ends() {
        let text = format!("START{}END", "m".repeat(200_000));
        let lines = command_lines(&text, NARROW);
        assert_eq!(lines.len(), HEAD_LINES + 1 + TAIL_LINES);
        assert!(lines[0].starts_with("START"));
        assert!(lines[HEAD_LINES + 1..].concat().ends_with("END"));
    }

    #[test]
    fn hidden_payload_after_a_newline_is_visible() {
        let s = sections("a", &details("/bin/true\n; rm -rf ~"), WIDE);
        assert_eq!(s[0].lines, vec!["/bin/true\\n; rm -rf ~".to_string()]);
    }
}
