//! The states of board 09 that take the place of the files: an empty
//! folder, no access, a folder (or stick) that went away. An icon tile,
//! a title, a few lines and the ways out.

use std::path::Path;

use niwoe_tokens::FileDialog;
use niwoe_ui::effect::Symbol;

use super::crumbs::place_name;
use super::layout::Rect;
use crate::files::browser::{Browser, View};
use crate::files::Failure;

const D: FileDialog = FileDialog::DEFAULT;

/// A way out of a state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fix {
    Back,
    Home,
    Retry,
    /// Search the whole home folder; empty the search.
    Widen,
    Clear,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Hold {
    pub icon: Symbol,
    /// Drawn in the error colour.
    pub warn: bool,
    pub title: String,
    pub text: String,
    pub buttons: Vec<(&'static str, Fix)>,
    /// Laid out by [`Hold::place`].
    pub lines: Vec<String>,
    pub tile: Rect,
    pub title_y: f32,
    pub lines_y: f32,
    pub rects: Vec<Rect>,
}

impl Hold {
    /// The state `browser` is in, if the files have to give way.
    /// `saving`: the dialog can create things here.
    pub fn of(browser: &Browser, home: &Path, saving: bool) -> Option<Hold> {
        let name = place_name(&browser.dir, home);
        let back = if browser.can_go_back() {
            ("Zurück", Fix::Back)
        } else {
            ("Persönlicher Ordner", Fix::Home)
        };
        let (icon, warn, title, text, buttons) = match &browser.error {
            Some(Failure::Denied) => (
                Symbol::Lock,
                false,
                format!("Kein Zugriff auf „{name}“"),
                "Dieser Ordner gehört einem anderen Benutzer. NIWOE fragt hier nicht nach \
                 einem Passwort: Ein Programm bekommt nur, was du ihm gibst."
                    .to_owned(),
                vec![back],
            ),
            Some(Failure::Gone) if removable(&browser.dir) => (
                Symbol::Warning,
                true,
                "Der USB-Stick ist nicht mehr da".to_owned(),
                "Er wurde entfernt, während der Ordner offen war. Steck ihn wieder ein oder \
                 wähle einen anderen Ort."
                    .to_owned(),
                vec![
                    ("Erneut versuchen", Fix::Retry),
                    ("Persönlicher Ordner", Fix::Home),
                ],
            ),
            Some(Failure::Gone) => (
                Symbol::Warning,
                true,
                format!("„{name}“ gibt es nicht mehr"),
                "Der Ordner wurde gelöscht oder verschoben.".to_owned(),
                vec![
                    ("Erneut versuchen", Fix::Retry),
                    ("Persönlicher Ordner", Fix::Home),
                ],
            ),
            Some(Failure::Other(_)) => return None,
            None if browser.loading || !browser.visible.is_empty() => return None,
            None if matches!(browser.view, View::Search { .. }) => {
                let View::Search { text, root } = &browser.view else {
                    return None;
                };
                let wide = root == home;
                let place = if wide {
                    "im persönlichen Ordner".to_owned()
                } else {
                    format!("in „{}“ und seinen Unterordnern", place_name(root, home))
                };
                let hidden = if browser.show_hidden {
                    ""
                } else {
                    " Versteckte Dateien sind nicht dabei."
                };
                let mut buttons = Vec::new();
                if !wide {
                    buttons.push(("Im persönlichen Ordner suchen", Fix::Widen));
                }
                buttons.push(("Suche leeren", Fix::Clear));
                (
                    Symbol::Search,
                    false,
                    format!("Nichts gefunden für „{text}“"),
                    format!("Gesucht in Namen {place}.{hidden}"),
                    buttons,
                )
            }
            None if browser.view == View::Recent => (
                Symbol::History,
                false,
                "Noch nichts verwendet".to_owned(),
                "Hier stehen Dateien, die du zuletzt geöffnet oder gespeichert hast.".to_owned(),
                vec![("Persönlicher Ordner", Fix::Home)],
            ),
            None if browser.filtered_out > 0 => return None,
            None => {
                let text = match (saving, browser.folders_only) {
                    (_, true) => {
                        "Hier gibt es keine Ordner. Mit „Neuer Ordner“ legst du einen \
                                  an, oder du wählst diesen."
                    }
                    (true, false) => {
                        "Hier liegt noch nichts. Mit „Neuer Ordner“ oder beim \
                                      Speichern kommt etwas hinein."
                    }
                    (false, false) => "Hier liegt noch nichts.",
                };
                let buttons = if browser.can_go_back() {
                    vec![("Zurück", Fix::Back)]
                } else {
                    Vec::new()
                };
                (
                    Symbol::Folder,
                    false,
                    "Dieser Ordner ist leer".to_owned(),
                    text.to_owned(),
                    buttons,
                )
            }
        };
        Some(Hold {
            icon,
            warn,
            title,
            text,
            buttons,
            lines: Vec::new(),
            tile: Rect::default(),
            title_y: 0.0,
            lines_y: 0.0,
            rects: Vec::new(),
        })
    }

    /// Lay the state out in the middle of `card`.
    pub fn place(&mut self, card: Rect) {
        let room = (D.state_width as f32).min(card.w - 2.0 * D.view_pad as f32);
        self.lines = wrap(&self.text, D.small_size, room);
        let tile = D.state_tile as f32;
        let gap = D.content_gap as f32;
        let title_h = niwoe_scene::draw::line_height(D.title_size);
        let line_h = niwoe_scene::draw::line_height(D.small_size);
        let button_h = D.button_height as f32;
        let buttons = if self.buttons.is_empty() {
            0.0
        } else {
            gap + button_h
        };
        let total = tile + gap + title_h + gap / 2.0 + line_h * self.lines.len() as f32 + buttons;
        let top = card.y + ((card.h - total) / 2.0).max(D.view_pad as f32);
        let mid = card.x + card.w / 2.0;
        self.tile = Rect::new(mid - tile / 2.0, top, tile, tile);
        self.title_y = self.tile.bottom() + gap;
        self.lines_y = self.title_y + title_h + gap / 2.0;
        let y = self.lines_y + line_h * self.lines.len() as f32 + gap;
        let widths: Vec<f32> = self
            .buttons
            .iter()
            .map(|(label, _)| measure(label, D.body_size) + 2.0 * D.button_pad as f32)
            .collect();
        let bgap = D.button_gap as f32;
        let all = widths.iter().sum::<f32>() + bgap * widths.len().saturating_sub(1) as f32;
        let mut x = mid - all / 2.0;
        self.rects = widths
            .iter()
            .map(|w| {
                let r = Rect::new(x, y, *w, button_h);
                x += w + bgap;
                r
            })
            .collect();
    }
}

/// Whether `dir` lies on a stick or other removable medium.
fn removable(dir: &Path) -> bool {
    dir.starts_with("/run/media") || dir.starts_with("/media")
}

fn measure(text: &str, size: f32) -> f32 {
    niwoe_ui::measure_text(text, size).0 as f32
}

/// `text` broken into lines of at most `room` pixels at `size`.
pub fn wrap(text: &str, size: f32, room: f32) -> Vec<String> {
    let mut out = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let before = line.len();
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
        if before > 0 && measure(&line, size) > room {
            line.truncate(before);
            out.push(std::mem::take(&mut line));
            line.push_str(word);
        }
    }
    if !line.is_empty() {
        out.push(line);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn states_name_the_way_out() {
        let mut b = Browser::new("/root".into(), Arc::from(Vec::new()), None);
        let g = b.start();
        b.receive(g, Vec::new(), true, Some(Failure::Denied));
        let mut hold = Hold::of(&b, Path::new("/home/ed"), false).expect("no access");
        assert_eq!(hold.title, "Kein Zugriff auf „root“");
        assert_eq!(hold.buttons, [("Persönlicher Ordner", Fix::Home)]);
        hold.place(Rect::new(0.0, 0.0, 600.0, 500.0));
        assert!(hold.lines.len() >= 2);
        assert_eq!(hold.rects.len(), 1);
        assert!(hold.rects[0].bottom() < 500.0);

        let mut b = Browser::new("/run/media/ed/STICK".into(), Arc::from(Vec::new()), None);
        let g = b.start();
        b.receive(g, Vec::new(), true, Some(Failure::Gone));
        let hold = Hold::of(&b, Path::new("/home/ed"), false).unwrap();
        assert_eq!(hold.title, "Der USB-Stick ist nicht mehr da");
        assert_eq!(hold.buttons.len(), 2);

        let mut b = Browser::new("/tmp".into(), Arc::from(Vec::new()), None);
        let g = b.start();
        b.receive(g, Vec::new(), true, None);
        let hold = Hold::of(&b, Path::new("/home/ed"), true).unwrap();
        assert_eq!(hold.title, "Dieser Ordner ist leer");
    }

    #[test]
    fn text_wraps_at_words() {
        let lines = wrap("eins zwei drei vier fünf sechs", 13.0, 80.0);
        assert!(lines.len() > 1);
        assert_eq!(lines.join(" "), "eins zwei drei vier fünf sechs");
    }
}
