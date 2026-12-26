//! The menu of the right button: what can be done with the thing under the
//! pointer. Only what works here is listed.

use niwoe_i18n::t;
use niwoe_scene::kit::Rect;
use niwoe_tokens::Files;
use niwoe_ui::effect::Symbol;

const M: Files = Files::DEFAULT;

/// What an entry does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Do {
    Open,
    /// Opens the list of programs beside it.
    With,
    /// The program of that number in the list.
    Program(usize),
    OtherProgram,
    Window,
    Wallpaper,
    ExtractHere,
    ExtractOwn,
    ExtractTo,
    Cut,
    Copy,
    Paste,
    CopyTo,
    MoveTo,
    /// To the folder of the other half.
    CopyOver,
    MoveOver,
    Pack,
    Rename,
    Trash,
    Delete,
    Restore,
    Empty,
    Bookmark,
    Terminal,
    Folder,
    TextFile,
    Undo,
    Eject,
    Disconnect,
    Connect,
    Server,
    Forget,
    Properties,
}

/// What the menu is for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct About {
    pub count: usize,
    pub folder: bool,
    pub picture: bool,
    pub archive: bool,
    /// A folder that has a bookmark already.
    pub marked: bool,
    /// Files wait in the clipboard.
    pub paste: bool,
    /// The folder may be written to.
    pub writable: bool,
    /// Found by a search or in "Zuletzt verwendet": not all in one folder.
    pub scattered: bool,
    pub undo: bool,
    /// Another folder is open beside this one and takes files.
    pub across: bool,
}

/// What a place at the left can do beside being opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lies {
    Fixed,
    Bookmark,
    /// A drive that can be ejected.
    Drive,
    /// Open in the network: can be let go; `true`: can be kept at the left.
    Share(bool),
    /// Known, not connected; the second: put there by the user.
    Known(bool),
    /// "Durchsuchen" and the ground of its lists.
    Around,
    /// In such a list.
    Found,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Line {
    Entry {
        what: Do,
        sign: Symbol,
        label: String,
        key: &'static str,
        rect: Rect,
    },
    Rule(Rect),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Context {
    pub rect: Rect,
    pub lines: Vec<Line>,
    /// The programs beside "Öffnen mit", while it is open.
    pub programs: Option<Box<Context>>,
}

/// An entry, or a line between two groups.
pub type Item = Option<(Do, Symbol, &'static str, &'static str)>;

const RULE: Item = None;

fn item(what: Do) -> Item {
    let (sign, label, key) = match what {
        Do::Open => (Symbol::Enter, t!("Open"), t!("Enter##key")),
        Do::With => (Symbol::Start, t!("Open with"), ""),
        Do::Program(_) => (Symbol::Start, "", ""),
        Do::OtherProgram => (Symbol::Search, t!("Another program …"), ""),
        Do::Window => (Symbol::Window, t!("Open in new window"), ""),
        Do::Wallpaper => (Symbol::Image, t!("Set as wallpaper"), ""),
        Do::ExtractHere => (Symbol::Archive, t!("Extract here"), ""),
        Do::ExtractOwn => (Symbol::Folder, t!("Extract into its own folder"), ""),
        Do::ExtractTo => (Symbol::Enter, t!("Extract to …"), ""),
        Do::Cut => (Symbol::Cut, t!("Cut"), t!("Ctrl X")),
        Do::Copy => (Symbol::Copy, t!("Copy"), t!("Ctrl C")),
        Do::Paste => (Symbol::Paste, t!("Paste"), t!("Ctrl V")),
        Do::CopyTo => (Symbol::Copy, t!("Copy to …"), ""),
        Do::MoveTo => (Symbol::Enter, t!("Move to …"), ""),
        Do::CopyOver => (Symbol::Copy, t!("Copy to the other side"), ""),
        Do::MoveOver => (Symbol::Enter, t!("Move to the other side"), ""),
        Do::Pack => (Symbol::Archive, t!("Compress …"), ""),
        Do::Rename => (Symbol::Pencil, t!("Rename"), t!("F2")),
        Do::Trash => (Symbol::Trash, t!("Move to trash"), t!("Del")),
        Do::Delete => (Symbol::Trash, t!("Delete permanently"), t!("Shift Del")),
        Do::Restore => (Symbol::Undo, t!("Restore##trash"), ""),
        Do::Empty => (Symbol::Trash, t!("Empty trash"), ""),
        Do::Bookmark => (Symbol::Bookmark, t!("Add to the sidebar"), ""),
        Do::Terminal => (Symbol::Terminal, t!("Open in terminal"), ""),
        Do::Folder => (Symbol::FolderPlus, t!("New folder"), t!("Shift Ctrl N")),
        Do::TextFile => (Symbol::Document, t!("New text file"), ""),
        Do::Undo => (Symbol::Undo, t!("Undo##files"), t!("Ctrl Z")),
        Do::Eject => (Symbol::Eject, t!("Eject"), ""),
        Do::Disconnect => (Symbol::Eject, t!("Disconnect"), ""),
        Do::Connect => (Symbol::NetworkWired, t!("Connect##share"), ""),
        Do::Server => (Symbol::NetworkWired, t!("Connect to server …"), ""),
        Do::Forget => (Symbol::Close, t!("Remove from the sidebar"), ""),
        Do::Properties => (Symbol::Info, t!("Properties"), ""),
    };
    Some((what, sign, label, key))
}

/// The entries for things in a folder.
pub fn for_items(a: About) -> Vec<Item> {
    let one = a.count == 1;
    let mut out = vec![item(Do::Open)];
    if one && a.folder {
        out.extend([item(Do::Window), item(Do::Terminal)]);
    }
    if !a.folder {
        out.push(item(Do::With));
    }
    if one && a.picture {
        out.extend([RULE, item(Do::Wallpaper)]);
    }
    if a.archive {
        out.push(RULE);
        if a.writable {
            out.push(item(Do::ExtractHere));
            out.push(item(Do::ExtractOwn));
        }
        out.push(item(Do::ExtractTo));
    }
    out.push(RULE);
    if a.writable {
        out.push(item(Do::Cut));
    }
    out.push(item(Do::Copy));
    if one && a.folder && a.paste {
        out.push(item(Do::Paste));
    }
    let (copy, carry) = match a.across {
        true => (Do::CopyOver, Do::MoveOver),
        false => (Do::CopyTo, Do::MoveTo),
    };
    out.push(item(copy));
    if a.writable {
        out.push(item(carry));
    }
    out.push(RULE);
    if one && a.folder && !a.marked {
        out.push(item(Do::Bookmark));
    }
    if !a.archive && !a.scattered && a.writable {
        out.push(item(Do::Pack));
    }
    if a.writable {
        if one {
            out.push(item(Do::Rename));
        }
        out.push(item(Do::Trash));
    }
    out.extend([RULE, item(Do::Properties)]);
    out
}

/// The entries for the free ground of a folder.
pub fn for_ground(a: About) -> Vec<Item> {
    let mut out = Vec::new();
    if a.writable {
        out.extend([item(Do::Folder), item(Do::TextFile), RULE]);
        if a.paste {
            out.push(item(Do::Paste));
        }
    }
    if a.undo {
        out.push(item(Do::Undo));
    }
    out.extend([RULE, item(Do::Terminal), item(Do::Properties)]);
    out
}

pub fn for_thrown(count: usize) -> Vec<Item> {
    match count {
        0 => vec![item(Do::Empty)],
        _ => vec![item(Do::Restore), RULE, item(Do::Delete), item(Do::Empty)],
    }
}

pub fn for_place(lies: Lies) -> Vec<Item> {
    match lies {
        Lies::Fixed => vec![item(Do::Open), item(Do::Window), item(Do::Terminal)],
        Lies::Bookmark => vec![item(Do::Open), item(Do::Window), RULE, item(Do::Forget)],
        Lies::Drive => vec![item(Do::Open), item(Do::Window), RULE, item(Do::Eject)],
        Lies::Share(new) => {
            let mut out = vec![item(Do::Open), item(Do::Window), RULE];
            if new {
                out.push(item(Do::Bookmark));
            }
            out.push(item(Do::Disconnect));
            out
        }
        Lies::Around => vec![item(Do::Open), item(Do::Server)],
        Lies::Found => vec![item(Do::Open), RULE, item(Do::Bookmark)],
        Lies::Known(own) => {
            let mut out = vec![item(Do::Connect)];
            if own {
                out.extend([RULE, item(Do::Forget)]);
            }
            out
        }
    }
}

impl Context {
    /// The menu at the pointer, kept within a window of `size`.
    pub fn new(items: Vec<Item>, at: (f32, f32), size: (f32, f32)) -> Context {
        let named = items
            .into_iter()
            .map(|item| item.map(|(what, sign, label, key)| (what, sign, label.to_owned(), key)));
        Context::lay(named.collect(), at, size, M.context as f32)
    }

    fn lay(
        mut items: Vec<Option<(Do, Symbol, String, &'static str)>>,
        at: (f32, f32),
        size: (f32, f32),
        width: f32,
    ) -> Context {
        // No line at the ends, none twice.
        while items.last().is_some_and(Option::is_none) {
            items.pop();
        }
        let mut before = true;
        items.retain(|item| !std::mem::replace(&mut before, item.is_none()) || item.is_some());
        let (pad, gap) = (M.menu_pad as f32, M.menu_pad as f32);
        let row = M.context_row as f32;
        let height: f32 = items
            .iter()
            .map(|i| if i.is_some() { row } else { 2.0 * gap + 1.0 })
            .sum::<f32>()
            + 2.0 * pad;
        // Down and to the right, else up and to the left; never outside.
        let place = |at: f32, long: f32, room: f32| {
            let to = if at + long + pad <= room {
                at
            } else {
                at - long
            };
            to.min(room - long - pad).max(pad)
        };
        let x = place(at.0, width, size.0).round();
        let y = (at.1.min(size.1 - height - pad)).max(pad).round();
        let mut top = y + pad;
        let lines = items
            .into_iter()
            .map(|item| match item {
                Some((what, sign, label, key)) => {
                    let rect = Rect::new(x + pad, top, width - 2.0 * pad, row);
                    top += row;
                    Line::Entry {
                        what,
                        sign,
                        label,
                        key,
                        rect,
                    }
                }
                None => {
                    let edge = M.tile_gap as f32;
                    let inner = width - 2.0 * (pad + edge);
                    let rect = Rect::new(x + pad + edge, top + gap, inner, 1.0);
                    top += 2.0 * gap + 1.0;
                    Line::Rule(rect)
                }
            })
            .collect();
        Context {
            rect: Rect::new(x, y, width, height),
            lines,
            programs: None,
        }
    }

    /// Show the programs `names` beside "Öffnen mit".
    pub fn show_programs(&mut self, names: &[String], size: (f32, f32)) {
        let Some(from) = self.rect_of(Do::With) else {
            return;
        };
        let mut items: Vec<_> = names
            .iter()
            .enumerate()
            .map(|(i, name)| Some((Do::Program(i), Symbol::Start, name.clone(), "")))
            .collect();
        if !items.is_empty() {
            items.push(None);
        }
        if let Some((what, sign, label, key)) = item(Do::OtherProgram) {
            items.push(Some((what, sign, label.to_owned(), key)));
        }
        let width = M.programs as f32;
        let fits = self.rect.right() + width + M.menu_pad as f32 <= size.0;
        let x = if fits {
            self.rect.right() - M.menu_pad as f32
        } else {
            (self.rect.x - width + M.menu_pad as f32).max(0.0)
        };
        let at = (x, from.y - M.menu_pad as f32);
        // Its place is settled: `size` only bounds the height.
        let beside = Context::lay(items, at, (f32::MAX, size.1), width);
        self.programs = Some(Box::new(beside));
    }

    fn rect_of(&self, wanted: Do) -> Option<Rect> {
        self.lines.iter().find_map(|line| match line {
            Line::Entry { what, rect, .. } if *what == wanted => Some(*rect),
            _ => None,
        })
    }

    /// Whether (x, y) is on the menu, and the entry there.
    pub fn at(&self, x: f64, y: f64) -> Option<Option<Do>> {
        if let Some(hit) = self.programs.as_ref().and_then(|p| p.at(x, y)) {
            return Some(hit);
        }
        self.rect.contains(x, y).then(|| {
            self.lines.iter().find_map(|line| match line {
                Line::Entry { what, rect, .. } if rect.contains(x, y) => Some(*what),
                _ => None,
            })
        })
    }

    /// The entries in order, for the keyboard: those of the programs while
    /// they are open.
    pub fn entries(&self) -> Vec<Do> {
        let lines = self.programs.as_ref().map_or(&self.lines, |p| &p.lines);
        lines
            .iter()
            .filter_map(|line| match line {
                Line::Entry { what, .. } => Some(*what),
                Line::Rule(_) => None,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn whats(items: Vec<Item>) -> Vec<Do> {
        Context::new(items, (10.0, 10.0), (1200.0, 760.0)).entries()
    }

    #[test]
    fn a_picture_can_become_the_wallpaper_and_an_archive_be_extracted() {
        let file = About {
            count: 1,
            writable: true,
            ..About::default()
        };
        let plain = whats(for_items(file));
        assert!(!plain.contains(&Do::Wallpaper) && !plain.contains(&Do::ExtractHere));
        let picture = About {
            picture: true,
            ..file
        };
        assert!(whats(for_items(picture)).contains(&Do::Wallpaper));
        let archive = About {
            archive: true,
            ..file
        };
        let archive = whats(for_items(archive));
        assert!(archive.contains(&Do::ExtractHere) && !archive.contains(&Do::Pack));
        for list in [plain, archive] {
            assert!(list.len() <= 15, "{list:?}");
        }
    }

    #[test]
    fn where_nothing_may_be_written_nothing_is_offered_that_writes() {
        let shut = whats(for_items(About {
            count: 2,
            ..About::default()
        }));
        for what in [Do::Cut, Do::Rename, Do::Trash, Do::MoveTo, Do::Pack] {
            assert!(!shut.contains(&what), "{what:?}");
        }
        assert!(shut.contains(&Do::Copy));
        let ground = whats(for_ground(About::default()));
        assert_eq!(ground, [Do::Terminal, Do::Properties]);
    }

    #[test]
    fn menu_and_programs_stay_in_the_window_and_every_entry_can_be_hit() {
        let size = (M.min_width as f32, 620.0);
        for at in [(5.0, 5.0), (570.0, 610.0)] {
            let about = About {
                count: 1,
                writable: true,
                archive: true,
                ..About::default()
            };
            let mut menu = Context::new(for_items(about), at, size);
            menu.show_programs(&["Loupe".into(), "GIMP".into()], size);
            let programs = menu.programs.clone().unwrap();
            for r in [menu.rect, programs.rect] {
                assert!(r.x >= 0.0 && r.right() <= size.0, "{r:?}");
                assert!(r.y >= 0.0 && r.bottom() <= size.1, "{r:?}");
            }
            assert_eq!(menu.entries().len(), 3);
            for line in &programs.lines {
                if let Line::Entry { what, rect, .. } = line {
                    let (x, y) = (f64::from(rect.x + 9.0), f64::from(rect.middle()));
                    assert_eq!(menu.at(x, y), Some(Some(*what)));
                }
            }
            assert_eq!(menu.at(0.5, 0.5), None);
        }
    }
}
