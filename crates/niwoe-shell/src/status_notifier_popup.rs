//! The menu of the bar: of a tray icon, or of a program on the taskbar.
use niwoe_config::ThemeConfig;
use niwoe_tokens::spacing::ContextMenu;

use crate::menu_card::{plan, Ground, Line, Plan, Row};
use crate::status_notifier::DbusMenuEntry;

fn lines<'a>(title: &'a str, entries: &'a [DbusMenuEntry]) -> Vec<Line<'a>> {
    let title = match title.trim() {
        "" => "Tray",
        title => title,
    };
    let row = |entry: &'a DbusMenuEntry| {
        if entry.separator {
            return Line::Rule;
        }
        let label = match entry.label.trim() {
            "" => niwoe_i18n::t!("Untitled"),
            label => label,
        };
        Line::Row(Row {
            enabled: entry.enabled,
            depth: (entry.depth as i32).min(3),
            ..Row::new(entry.icon, label)
        })
    };
    let head = [Line::Title(title), Line::Rule];
    head.into_iter().chain(entries.iter().map(row)).collect()
}

fn laid(lines: &[Line<'_>]) -> Plan {
    plan(lines, None, ContextMenu::HIGHEST)
}

/// Before the first entry: the title and its rule.
const HEAD: usize = 2;

pub(crate) fn size(title: &str, entries: &[DbusMenuEntry]) -> (u32, u32) {
    let plan = laid(&lines(title, entries));
    (plan.width as u32, plan.height as u32)
}

/// The entry at a place in the menu.
pub(crate) fn hit_item(title: &str, entries: &[DbusMenuEntry], x: f64, y: f64) -> Option<i32> {
    let lines = lines(title, entries);
    let line = laid(&lines).hit(&lines, x, y)?;
    Some(entries.get(line.checked_sub(HEAD)?)?.id)
}

/// Draw it onto a BGRA canvas of its [`size`].
pub(crate) fn draw(
    canvas: &mut [u8],
    theme: &ThemeConfig,
    title: &str,
    entries: &[DbusMenuEntry],
    hovered: Option<i32>,
) {
    let lines = lines(title, entries);
    let plan = laid(&lines);
    let lit = |entry: &DbusMenuEntry| !entry.separator && hovered == Some(entry.id);
    let lit = entries.iter().position(lit).map(|at| at + HEAD);
    if let Some(card) = plan.paint(&lines, lit, theme, Ground::Glass) {
        crate::glass_kit::copy_to_bgra(card.data(), canvas);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: i32, label: &str, enabled: bool, separator: bool) -> DbusMenuEntry {
        DbusMenuEntry {
            id,
            icon: None,
            label: label.to_string(),
            enabled,
            separator,
            depth: 0,
        }
    }

    #[test]
    fn only_rows_that_can_be_chosen_answer() {
        let entries = [
            entry(7, "Open", true, false),
            entry(8, "Off", false, false),
            entry(9, "", true, true),
            entry(10, "Quit", true, false),
        ];
        let height = size("Programm", &entries).1;
        let mut hit: Vec<i32> = (0..height)
            .filter_map(|y| hit_item("Programm", &entries, 40.0, f64::from(y)))
            .collect();
        hit.dedup();
        assert_eq!(hit, [7, 10]);
    }

    #[test]
    fn a_long_menu_ends_at_the_limit() {
        let entries = vec![entry(1, "Open", true, false); 50];
        assert!(size("", &entries[..5]).1 > size("", &entries[..1]).1);
        assert!(size("", &entries).1 <= ContextMenu::HIGHEST as u32);
    }
}
