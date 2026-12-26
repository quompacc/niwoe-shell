//! The questions of the window and what their answers do.

use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::time::Instant;

use niwoe_folder::{disk, format, name, search};
use niwoe_i18n::t;
use niwoe_scene::field::Edit;
use niwoe_scene::keys::{Key, Mods};
use niwoe_scene::kit::Rect;

use super::app::{Action, App};
use super::card::{Button, Card, Input};
use super::work::Errand;
use crate::ops::{exists, Answer, Clash, Question, Secret, Task};

/// Names on a drive are at most this long (bytes).
const LONGEST: usize = 255;
/// Failures told by name.
const NAMED: usize = 4;
/// The kinds of archive that can be made.
const KINDS: [(&str, &str); 3] = [("ZIP", ".zip"), ("7Z", ".7z"), ("TAR.GZ", ".tar.gz")];

/// What the open card is about.
pub enum Asking {
    Rename(PathBuf),
    /// A new folder in this one.
    Folder(PathBuf),
    /// A new text file in it.
    File(PathBuf),
    Clash(Question),
    Delete(Vec<PathBuf>),
    Empty,
    Leave,
    Properties(Vec<PathBuf>),
    Pack(Vec<PathBuf>),
    Password(mpsc::Sender<Option<Secret>>),
    /// The address of a server to connect to.
    Server,
    /// A place that is being connected asks.
    Near(super::connect::Answer),
    Told,
}

/// "„Bericht.odt“" for one, "3 Objekte" for more.
fn called(paths: &[PathBuf]) -> String {
    match paths {
        [one] => t!("“{name}”", name = shown_name(one)),
        more => format::count(more.len() as u32),
    }
}

fn shown_name(path: &Path) -> String {
    // In the trash things have other names than they had.
    let was = niwoe_folder::trash::look(path).map(|t| t.original);
    let path = was.as_deref().unwrap_or(path);
    let name = path.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

impl App {
    pub fn show_card(&mut self, card: Card, asking: Asking) -> Action {
        self.menu = None;
        self.work.context = None;
        self.work.cards.push_back((card, asking));
        self.arrange_card();
        Action::Redraw
    }

    pub fn arrange_card(&mut self) {
        let (w, h) = (self.layout.width, self.layout.height);
        if let Some((card, _)) = self.work.cards.front_mut() {
            card.arrange(w, h);
            card.since.get_or_insert_with(Instant::now);
        }
    }

    pub fn card(&mut self) -> Option<&mut Card> {
        self.work.cards.front_mut().map(|(card, _)| card)
    }

    // ---- the questions ----

    pub fn ask_name(&mut self, path: PathBuf) -> Action {
        let old = path.file_name().unwrap_or_default().to_string_lossy();
        let mut input = Input::new("", &old);
        let stem = match path.is_dir() {
            true => old.len(),
            false => name::split(&old).0.len(),
        };
        input.field.select(0, stem);
        let mut card = Card::new(t!("Rename").into(), String::new(), t!("Rename"));
        card.inputs = vec![input];
        self.show_card(card, Asking::Rename(path))
    }

    pub fn ask_folder(&mut self, dir: PathBuf) -> Action {
        let first = name::new_folder(|n| exists(&dir.join(n)));
        let mut input = Input::new("", &first);
        input.field.select_all();
        let mut card = Card::new(t!("New folder").into(), String::new(), t!("Create"));
        card.inputs = vec![input];
        self.show_card(card, Asking::Folder(dir))
    }

    pub fn ask_file(&mut self, dir: PathBuf) -> Action {
        let first = t!("New text file.txt");
        let first = match exists(&dir.join(first)) {
            true => name::keep_both(first, |n| exists(&dir.join(n))),
            false => first.to_owned(),
        };
        let mut input = Input::new("", &first);
        input.field.select(0, name::split(&first).0.len());
        let mut card = Card::new(t!("New text file").into(), String::new(), t!("Create"));
        card.inputs = vec![input];
        self.show_card(card, Asking::File(dir))
    }

    pub fn ask_delete(&mut self, paths: Vec<PathBuf>) -> Action {
        let title = t!("Delete {what} permanently?", what = called(&paths));
        let card = Card::new(title, String::new(), t!("Delete"));
        self.show_card(card, Asking::Delete(paths))
    }

    pub fn ask_no_trash(&mut self, paths: Vec<PathBuf>) {
        let title = t!("Delete {what} permanently?", what = called(&paths));
        let text = t!("There is no trash on this drive.").to_owned();
        let mut card = Card::new(title, text, t!("Delete"));
        card.sudden = true;
        card.enter = Button::Cancel;
        self.show_card(card, Asking::Delete(paths));
    }

    pub fn ask_empty(&mut self) -> Action {
        let title = t!("Empty the trash for good?").to_owned();
        let card = Card::new(title, String::new(), t!("Empty trash"));
        self.show_card(card, Asking::Empty)
    }

    pub fn ask_leave(&mut self) {
        let mut card = Card::new(
            t!("The window is still at work").into(),
            String::new(),
            t!("Cancel and close"),
        );
        card.buttons[0].1 = t!("Go on");
        self.show_card(card, Asking::Leave);
    }

    pub fn ask_clash(&mut self, _id: u32, q: Question) {
        let place = search::place(&q.place, &self.home);
        let now = format::now();
        let facts = |(size, at): (u64, i64), folder: bool| {
            let date = format::date(format::local(at), now);
            match folder {
                true => date,
                false => t!("{size}, {date}", size = format::size(size), date = date),
            }
        };
        let folder = q.clash == Clash::Folder;
        let title = match folder {
            true => t!("Merge folder “{name}”?", name = q.name),
            false => t!("“{name}” already exists", name = q.name),
        };
        let text = match q.clash {
            Clash::File | Clash::Folder => String::new(),
            Clash::Mixed => t!(
                "In “{place}” a file and a folder would have the same name.",
                place = place
            ),
        };
        let go = if folder { t!("Merge") } else { t!("Replace") };
        let mut card = Card::new(title, text, go);
        card.facts = vec![
            (t!("There now"), facts(q.old, folder)),
            (t!("New##file"), facts(q.new, folder)),
        ];
        card.switches = vec![(t!("For all that follow"), false, Rect::default())];
        let none = Rect::default();
        card.buttons.insert(1, (Button::Skip, t!("Skip"), none));
        card.buttons
            .insert(2, (Button::KeepBoth, t!("Keep both"), none));
        if q.clash == Clash::Mixed {
            card.buttons.pop();
        }
        card.sudden = true;
        if !folder {
            // Nothing is lost by it.
            card.enter = Button::KeepBoth;
        }
        self.show_card(card, Asking::Clash(q));
    }

    pub fn ask_pack(&mut self, items: Vec<PathBuf>) -> Action {
        let first = items.first().cloned().unwrap_or_default();
        let name = match items.len() {
            1 if first.is_dir() => shown_name(&first),
            1 => name::split(&shown_name(&first)).0.to_owned(),
            // Several: the folder they lie in names them.
            _ => shown_name(first.parent().unwrap_or(&first)),
        };
        let mut input = Input::new(t!("Name"), &name);
        input.field.select_all();
        let title = t!("Compress {what}", what = called(&items));
        let mut card = Card::new(title, String::new(), t!("Compress"));
        card.inputs = vec![input, Input::secret(t!("Password (optional)"))];
        card.picks = KINDS.map(|(label, _)| (label, Rect::default())).to_vec();
        self.show_card(card, Asking::Pack(items))
    }

    pub fn ask_password(&mut self, name: String, wrong: bool, reply: mpsc::Sender<Option<Secret>>) {
        let title = t!("“{name}” is locked", name = name);
        let mut card = Card::new(title, String::new(), t!("Extract"));
        card.inputs = vec![Input::secret(t!("Password"))];
        card.sudden = true;
        if wrong {
            card.problem = t!("Wrong password").into();
        }
        self.show_card(card, Asking::Password(reply));
    }

    pub fn tell_failed(&mut self, failed: &[(PathBuf, String)]) {
        let mut text: Vec<String> = failed
            .iter()
            .take(NAMED)
            .map(|(path, why)| t!("“{name}”: {why}", name = shown_name(path), why = why))
            .collect();
        let more = failed.len().saturating_sub(NAMED);
        if more > 0 {
            text.push(t!("And {count} more.", count = more));
        }
        let title = match failed.len() {
            1 => t!("That did not work").to_owned(),
            n => t!("That did not work for {count} items", count = n),
        };
        let mut card = Card::told(title, text.join("\n"));
        card.sudden = true;
        self.show_card(card, Asking::Told);
    }

    pub fn show_properties(&mut self, paths: Vec<PathBuf>) -> Action {
        let mut card = Card::told(called(&paths), String::new());
        card.title = card.title.trim_matches(['„', '“', '”']).to_owned();
        card.facts.push((t!("Size"), t!("Adding up …").into()));
        if let [path] = paths.as_slice() {
            let entry = self.browser.entries.iter();
            let entry = entry
                .into_iter()
                .find(|e| e.path_in(&self.browser.dir) == *path);
            if let Some(e) = entry {
                card.facts.insert(0, (t!("Type"), e.kind.to_string()));
            }
            let place = path.parent().unwrap_or(path);
            card.facts
                .push((t!("Location"), search::place(place, &self.home)));
            if let Ok(meta) = std::fs::metadata(path) {
                let date = format::date(format::local(meta.mtime()), format::now());
                card.facts.push((t!("Changed"), date));
                let own = match disk::changeable(path) {
                    true => t!("Read and change"),
                    false => t!("Read only"),
                };
                card.facts.push((t!("You may"), own.into()));
                let others = match (meta.mode() & 0o004 != 0, meta.mode() & 0o002 != 0) {
                    (_, true) => t!("Read and change"),
                    (true, false) => t!("Read only"),
                    _ => t!("Nothing##access"),
                };
                card.facts.push((t!("Others may"), others.into()));
                // SAFETY: cannot fail.
                if meta.is_file() && meta.uid() == unsafe { libc::getuid() } {
                    let on = meta.mode() & 0o100 != 0;
                    card.switches = vec![(t!("May run as a program"), on, Rect::default())];
                }
            }
        }
        let seen = card.seen();
        self.show_card(card, Asking::Properties(paths.clone()));
        Action::Do(Errand::Measure(paths, seen))
    }

    /// The sizes asked for by the properties are added up.
    pub fn measured(&mut self, of: &[PathBuf], bytes: u64, files: u64) -> bool {
        let Some((card, Asking::Properties(paths))) = self.work.cards.front_mut() else {
            return false;
        };
        if paths != of {
            return false;
        }
        let size = match files {
            0 | 1 => format::size(bytes),
            n => t!(
                "{size}, {count} files",
                size = format::size(bytes),
                count = n
            ),
        };
        if let Some(fact) = card.facts.iter_mut().find(|f| f.0 == t!("Size")) {
            fact.1 = size;
        }
        true
    }

    // ---- the answers ----

    /// A button of the card.
    pub fn answer(&mut self, button: Button) -> Action {
        let Some((mut card, asking)) = self.work.cards.pop_front() else {
            return Action::None;
        };
        if card.busy && button != Button::Cancel {
            self.work.cards.push_front((card, asking));
            return Action::None;
        }
        let done = self.answered(button, &mut card, asking);
        self.arrange_card();
        match done {
            Ok(action) => action,
            // Something is wrong with what was typed: it stays.
            Err(wrong) => {
                let (asking, problem) = *wrong;
                card.problem = problem;
                self.work.cards.push_front((card, asking));
                self.arrange_card();
                Action::Redraw
            }
        }
    }

    fn answered(
        &mut self,
        button: Button,
        card: &mut Card,
        asking: Asking,
    ) -> Result<Action, Box<(Asking, String)>> {
        if let Asking::Clash(q) = asking {
            let answer = match button {
                Button::Cancel => Answer::Cancel,
                Button::Skip => Answer::Skip,
                Button::KeepBoth => Answer::KeepBoth,
                Button::Go => Answer::Replace,
            };
            let _ = q.reply.send((answer, card.switched(0)));
            return Ok(Action::Redraw);
        }
        if let Asking::Password(reply) = asking {
            let word = (button == Button::Go).then(|| Secret(card.typed(0).to_owned()));
            let _ = reply.send(word);
            return Ok(Action::Redraw);
        }
        if let Asking::Near(answer) = asking {
            answer.give(button, card);
            return Ok(Action::Redraw);
        }
        if button == Button::Cancel {
            return Ok(Action::Redraw);
        }
        let task = match asking {
            Asking::Rename(from) => {
                let dir = from.parent().unwrap_or(&from);
                let to = dir.join(card.typed(0));
                if to == from {
                    return Ok(Action::Redraw);
                }
                match wrong_name(card.typed(0), dir) {
                    Some(problem) => return Err(Box::new((Asking::Rename(from), problem))),
                    None => Task::Rename { from, to },
                }
            }
            Asking::Folder(dir) => match wrong_name(card.typed(0), &dir) {
                Some(problem) => return Err(Box::new((Asking::Folder(dir), problem))),
                None => Task::Folder(dir.join(card.typed(0))),
            },
            Asking::File(dir) => match wrong_name(card.typed(0), &dir) {
                Some(problem) => return Err(Box::new((Asking::File(dir), problem))),
                None => Task::File(dir.join(card.typed(0))),
            },
            Asking::Pack(items) => {
                let dir = items.first().and_then(|i| i.parent());
                let dir = dir.unwrap_or(Path::new("/")).to_owned();
                let (_, end) = KINDS[card.picked.min(KINDS.len() - 1)];
                let name = format!("{}{end}", card.typed(0).trim_end_matches(end));
                let secret = card.typed(1).to_owned();
                let problem = match () {
                    _ if card.typed(0).trim().is_empty() => Some(t!("Enter a name.").to_owned()),
                    _ if end == ".tar.gz" && !secret.is_empty() => {
                        Some(t!("Only ZIP and 7Z can have a password.").to_owned())
                    }
                    _ if end == ".zip" && !secret.is_ascii() => {
                        Some(t!("A password for ZIP takes no umlauts. 7Z can do that.").to_owned())
                    }
                    _ => wrong_name(&name, &dir),
                };
                if let Some(problem) = problem {
                    return Err(Box::new((Asking::Pack(items), problem)));
                }
                Task::Pack {
                    items,
                    to: dir.join(name),
                    password: (!secret.is_empty()).then_some(Secret(secret)),
                }
            }
            Asking::Delete(paths) => Task::Delete(paths),
            Asking::Empty => Task::Empty,
            Asking::Leave => {
                self.work.leaving = true;
                for job in &self.work.jobs {
                    job.stop.store(true, Ordering::Relaxed);
                }
                // Questions still open: nobody answers them any more.
                self.work.cards.clear();
                if self.work.jobs.is_empty() {
                    return Ok(Action::Close);
                }
                return Ok(Action::Redraw);
            }
            Asking::Server => {
                let done = self.server_typed(card);
                return done.map_err(|problem| Box::new((Asking::Server, problem)));
            }
            _ => return Ok(Action::Redraw),
        };
        Ok(Action::Do(Errand::Run(task)))
    }

    /// A switch of the card was turned.
    pub fn turn(&mut self, i: usize) -> Action {
        let Some((card, asking)) = self.work.cards.front_mut() else {
            return Action::None;
        };
        let Some((_, on, _)) = card.switches.get_mut(i) else {
            return Action::None;
        };
        *on = !*on;
        if let Asking::Properties(paths) = asking {
            let run = paths.first().map(|p| set_runs(p, *on));
            if let Some(Err(e)) = run {
                *on = !*on;
                card.problem = crate::ops::reason(&e);
                self.arrange_card();
            }
        }
        Action::Redraw
    }

    /// A key while a card is open.
    pub fn card_key(&mut self, key: Key, mods: Mods, text: &str) -> Action {
        let Some(card) = self.card() else {
            return Action::None;
        };
        if !card.ready() {
            return Action::None;
        }
        let count = card.inputs.len();
        match key {
            Key::Escape => {
                // A card that only tells something has no "Abbrechen".
                let cancel = card.buttons.first().map_or(Button::Cancel, |b| b.0);
                return self.answer(cancel);
            }
            Key::Enter => {
                let enter = card.enter;
                return self.answer(enter);
            }
            Key::Tab if count > 0 => {
                let step = if mods.shift { count - 1 } else { 1 };
                card.on = (card.on + step) % count;
                if let Some(input) = card.input() {
                    input.field.select_all();
                }
                return Action::Redraw;
            }
            Key::Char('v') if mods.ctrl => return Action::Paste,
            _ => {}
        }
        let Some(input) = card.input() else {
            return Action::None;
        };
        if let (Key::Char(c @ ('c' | 'x')), true, false) = (key, mods.ctrl, input.secret) {
            let chosen = input.field.selected().to_owned();
            if chosen.is_empty() {
                return Action::None;
            }
            if c == 'x' {
                input.field.insert("");
            }
            return Action::Copy(chosen);
        }
        if input.field.key(key, mods, text) == Edit::Changed && !card.problem.is_empty() {
            card.problem.clear();
            self.arrange_card();
        }
        Action::Redraw
    }
}

/// What is wrong with a new name in `dir`.
fn wrong_name(typed: &str, dir: &Path) -> Option<String> {
    if let Some(problem) = name::check(typed, LONGEST) {
        return Some(problem.text(typed));
    }
    exists(&dir.join(typed)).then(|| t!("The name is already taken.").into())
}

fn set_runs(path: &Path, on: bool) -> std::io::Result<()> {
    let mode = std::fs::metadata(path)?.mode();
    // Who may read it may run it.
    let mode = match on {
        true => mode | (mode & 0o444) >> 2,
        false => mode & !0o111,
    };
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode & 0o7777))
}
