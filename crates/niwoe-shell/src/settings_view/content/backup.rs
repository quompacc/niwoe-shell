// ─── Page "Datensicherung" ──────────────────────────────────────────────────

use crate::backup::{action as backup_action, text as backup_text, Kind, Note, Step};
use niwoe_backup::{Failure, Settings as BackupSettings};
use niwoe_ui::effect::Symbol;

const LIST_BACKUP_EVERY: &str = "list-backup-every";
const LIST_BACKUP_DAYS: &str = "list-backup-days";
const LIST_BACKUP_WEEKS: &str = "list-backup-weeks";
const LIST_BACKUP_MONTHS: &str = "list-backup-months";

fn build_backup_content(ctx: &SettingsContentContext<'_>) -> Box<dyn Widget> {
    BackupPage {
        size: (ctx.content_w, ctx.content_h),
        form: ctx.form,
        view: ctx.backup,
        pal: ctx.pal,
    }
    .build()
}

/// A list of the retention: its id, title, choices and the one in use.
type KeepList = (&'static str, &'static str, &'static [(&'static str, u32)], u32);

struct BackupPage<'a> {
    size: (u32, u32),
    form: FormView,
    view: &'a crate::backup::View,
    pal: &'a niwoe_ui::style::Palette,
}

fn backup_button(id: &'static str, label: &'static str, primary: bool) -> Option<Box<dyn Widget>> {
    Some(Box::new(FormButton {
        id: Some(id),
        label: label.into(),
        primary,
    }))
}

/// The id `<prefix><n>` of a row's button.
fn backup_id(prefix: &'static str, n: usize) -> Option<&'static str> {
    use std::sync::OnceLock;
    static PLACES: OnceLock<Vec<&'static str>> = OnceLock::new();
    static FOLDERS: OnceLock<Vec<&'static str>> = OnceLock::new();
    static TAKE: OnceLock<Vec<&'static str>> = OnceLock::new();
    static BROWSE: OnceLock<Vec<&'static str>> = OnceLock::new();
    static ALL: OnceLock<Vec<&'static str>> = OnceLock::new();
    let (cell, count) = match prefix {
        "backup-place-" => (&PLACES, backup_action::MAX_PLACES),
        "backup-take-" => (&TAKE, backup_action::MAX_FOUND),
        "backup-folder-drop-" => (&FOLDERS, backup_action::MAX_FOLDERS),
        "backup-browse-" => (&BROWSE, backup_action::MAX_SNAPSHOTS),
        _ => (&ALL, backup_action::MAX_SNAPSHOTS),
    };
    indexed_ids(cell, prefix, count, n)
}

impl BackupPage<'_> {
    fn build(&self) -> Box<dyn Widget> {
        let v = self.view;
        let mut cards = Vec::new();
        cards.extend(self.note());
        match (&v.settings, &v.step) {
            _ if !v.loaded => {}
            (_, Step::Places { existing }) => self.places(&mut cards, *existing),
            (_, Step::Which { found, new }) => self.which(&mut cards, found, new.as_deref()),
            (_, Step::Key { key, .. }) => self.new_key(&mut cards, key),
            (_, Step::Unlock { typed, failed, .. }) => {
                cards.push(self.unlock(typed, *failed));
            }
            (None, _) => self.not_set_up(&mut cards),
            (Some(settings), Step::Folders) => self.folders(&mut cards, settings),
            (Some(_), Step::Restore) => self.restore(&mut cards),
            (Some(settings), Step::Home) => self.home(&mut cards, settings),
        }
        form_page(self.size, self.form, cards)
    }

    fn card(
        &self,
        heading: &'static str,
        rows: impl IntoIterator<Item = FormRow>,
    ) -> FormCard {
        FormCard::new(heading, rows, settings_group_width(self.size.0))
    }

    fn row(
        &self,
        symbol: Symbol,
        color: Color,
        (title, note): (&str, &str),
        control: Option<Box<dyn Widget>>,
    ) -> FormRow {
        restore_row(symbol, color, (title, note), control)
    }

    /// The result of the last click.
    fn note(&self) -> Option<FormCard> {
        let place = self
            .view
            .settings
            .as_ref()
            .map(|s| niwoe_backup::places::target_name(&s.target))
            .unwrap_or_default();
        let (good, title, text) = match self.view.note.as_ref()? {
            Note::Failed(Failure::Cancelled) => return None,
            // Before there is a backup its place has no name yet.
            Note::Failed(Failure::Missing | Failure::ReadOnly | Failure::Full)
                if place.is_empty() =>
            {
                (
                    false,
                    t!("That did not work"),
                    t!("The place cannot be written to or has no space left.").into(),
                )
            }
            Note::Failed(failure) => (
                false,
                t!("That did not work"),
                backup_text::failure(*failure, &place),
            ),
            Note::NoBackupThere => (
                false,
                t!("There is no backup in this place"),
                t!("Choose the folder the backup is in.").into(),
            ),
            Note::NotOpened => (
                false,
                t!("The drive could not be opened"),
                t!("Try it in the file manager, then come back.").into(),
            ),
            Note::Restored(path) => {
                let row = self.row(
                    Symbol::CheckCircle,
                    self.pal.success,
                    (t!("The files are back"), &backup_text::short(path)),
                    backup_button("backup-restored-open", t!("Open"), true),
                );
                return Some(self.card("", [row]));
            }
            Note::KeyCopied => (
                true,
                t!("The key is copied"),
                t!("Paste it into your password manager within a minute.").into(),
            ),
            Note::KeyPrinted => (true, t!("The key is being printed"), String::new()),
            Note::NotPrinted => (
                false,
                t!("The key could not be printed"),
                t!("Is a printer set up?").into(),
            ),
            Note::NothingToPaste => (false, t!("There is no text to paste"), String::new()),
            Note::NotSaved => (
                false,
                t!("The change could not be saved"),
                t!("Is there space left on this computer?").into(),
            ),
        };
        let (symbol, color) = if good {
            (Symbol::CheckCircle, self.pal.success)
        } else {
            (Symbol::Warning, self.pal.warning)
        };
        Some(self.card("", [self.row(symbol, color, (title, &text), None)]))
    }

    fn not_set_up(&self, cards: &mut Vec<FormCard>) {
        let free = self.view.work.is_none();
        cards.push(self.card(
            "",
            [self.row(
                Symbol::Disk,
                self.pal.text_dim,
                (
                    t!("Your files are not backed up"),
                    t!("A copy on a USB drive or in the network, every day and encrypted"),
                ),
                backup_button("backup-set-up", t!("Set up"), true).filter(|_| free),
            )],
        ));
        cards.push(self.card(
            "",
            [self.row(
                Symbol::History,
                self.pal.text_dim,
                (
                    t!("There is a backup already"),
                    t!("From an earlier computer or made with restic"),
                ),
                backup_button("backup-existing", t!("Use it"), false).filter(|_| free),
            )],
        ));
    }

    fn places(&self, cards: &mut Vec<FormCard>, existing: bool) {
        use niwoe_backup::places::Kind as PlaceKind;
        let checking = self.view.work.is_some();
        let (title, note) = if checking {
            (t!("Looking at the place"), "")
        } else if existing {
            (
                t!("Where is the backup?"),
                t!("The drive or the folder it is in"),
            )
        } else {
            (t!("Back up to where?"), t!("Step 1 of 2"))
        };
        let back = backup_button("backup-home", t!("Back"), false).filter(|_| !checking);
        cards.push(self.card("", [FormRow::new(title, note, back)]));
        let list = self.view.places.as_deref().unwrap_or_default();
        let rows = |kind: PlaceKind| -> Vec<FormRow> {
            list.iter()
                .enumerate()
                .filter(|(_, place)| place.kind == kind)
                .filter_map(|(index, place)| {
                    let id = backup_id("backup-place-", index)?;
                    let current = self.view.settings.as_ref();
                    let current = current.is_some_and(|s| s.target.starts_with(&place.path));
                    let state = if place.closed {
                        t!("Is opened when you choose it").to_string()
                    } else {
                        place.free.map_or_else(String::new, |free| {
                            t!("{size} free", size = backup_text::size(free))
                        })
                    };
                    let here = if current { t!("Your backup is here") } else { "" };
                    let parts = [here, &place.detail, &state];
                    let parts: Vec<&str> = parts.into_iter().filter(|p| !p.is_empty()).collect();
                    let note = parts.join(" · ");
                    let symbol = match kind {
                        PlaceKind::Share => Symbol::NetworkWired,
                        _ => Symbol::Disk,
                    };
                    let button = backup_button(id, t!("Choose"), false).filter(|_| !checking);
                    Some(self.row(symbol, self.pal.text_dim, (&place.name, &note), button))
                })
                .collect()
        };
        let mut drives = rows(PlaceKind::Drive);
        if drives.is_empty() {
            let (title, note) = if self.view.places.is_none() {
                (t!("Looking for drives"), "")
            } else {
                (
                    t!("No USB drive found"),
                    t!("Plug it in and look again."),
                )
            };
            let again = backup_button("backup-search", t!("Look again"), false)
                .filter(|_| !checking && self.view.places.is_some());
            drives.push(self.row(Symbol::Disk, self.pal.text_dim, (title, note), again));
        }
        cards.push(self.card(t!("Plugged in"), drives));
        let mut shares = rows(PlaceKind::Share);
        shares.push(self.row(
            Symbol::Network,
            self.pal.text_dim,
            (
                t!("Network folder (NAS)"),
                t!("Open it there as smb://nas/folder and have the password kept. Then it is listed here."),
            ),
            backup_button("backup-network", t!("Connect"), false).filter(|_| !checking),
        ));
        cards.push(self.card(t!("In the network"), shares));
        cards.push(self.card(
            "",
            [self.row(
                Symbol::Folder,
                self.pal.text_dim,
                (
                    t!("Another folder"),
                    t!("On a second drive, for example"),
                ),
                backup_button("backup-other", t!("Choose …"), false).filter(|_| !checking),
            )],
        ));
    }

    /// The key as large text, and what to do with it.
    fn key_rows(&self, key: &str) -> [FormRow; 2] {
        [
            FormRow::new(key, "", None),
            FormRow::new(
                t!("Password manager or paper"),
                "",
                Some(two_buttons([
                    ("backup-key-copy", t!("Copy"), false),
                    ("backup-key-print", t!("Print it"), false),
                ])),
            ),
        ]
    }

    fn new_key(&self, cards: &mut Vec<FormCard>, key: &str) {
        let warning = self.row(
            Symbol::Lock,
            self.pal.accent,
            (
                t!("Keep this key"),
                t!("Without it nobody can read the backup, not even you. Not only on this computer."),
            ),
            None,
        );
        let mut rows = vec![warning];
        rows.extend(self.key_rows(key));
        cards.push(self.card(t!("Step 2 of 2"), rows));
        let checking = self.view.work.is_some();
        let start = if checking {
            FormRow::new(t!("Preparing the backup"), "", None)
        } else {
            FormRow::new(
                t!("The key is in a safe place"),
                t!("Then the first backup begins."),
                Some(two_buttons([
                    ("backup-home", t!("Cancel"), false),
                    ("backup-start", t!("Start"), true),
                ])),
            )
        };
        cards.push(self.card("", [start]));
    }

    fn unlock(&self, typed: &str, failed: Option<Failure>) -> FormCard {
        let checking = self.view.work.is_some();
        let hidden = "•".repeat(typed.chars().count().min(40));
        let note = match failed {
            Some(failure) => backup_text::failure(failure, ""),
            None => String::new(),
        };
        let title = if checking {
            t!("Trying the key").to_string()
        } else {
            t!("Key: {typed}|", typed = hidden)
        };
        let paste = backup_button("backup-paste", t!("Paste"), false).filter(|_| !checking);
        let go = FormRow::new(
            t!("Older backups stay as they are"),
            t!("New ones are added; only those are cleaned up later."),
            (!checking).then(|| {
                two_buttons([
                    ("backup-home", t!("Cancel"), false),
                    ("backup-unlock", t!("Use it"), true),
                ])
            }),
        );
        self.card(
            t!("The key of this backup"),
            [FormRow::new(title, note, paste), go],
        )
    }

    fn folders(&self, cards: &mut Vec<FormCard>, settings: &BackupSettings) {
        let back = FormRow::new(
            t!("Folders that are left out"),
            t!("Caches and the trash never are in the backup."),
            Some(two_buttons([
                ("backup-home", t!("Back"), false),
                ("backup-folder-add", t!("Add …"), true),
            ])),
        );
        cards.push(self.card("", [back]));
        let rows: Vec<FormRow> = settings
            .exclude
            .iter()
            .enumerate()
            .filter_map(|(index, folder)| {
                let id = backup_id("backup-folder-drop-", index)?;
                Some(self.row(
                    Symbol::Folder,
                    self.pal.text_dim,
                    (&backup_text::short(folder), ""),
                    backup_button(id, t!("Back up again"), false),
                ))
            })
            .collect();
        if !rows.is_empty() {
            cards.push(self.card("", rows));
        }
    }

    fn restore(&self, cards: &mut Vec<FormCard>) {
        let back = FormRow::new(
            t!("Get files back"),
            t!("Files you have now are never overwritten."),
            backup_button("backup-home", t!("Back"), false),
        );
        cards.push(self.card("", [back]));
        cards.extend(self.work_card());
        if self.view.showing {
            cards.push(self.card(
                "",
                [self.row(
                    Symbol::Folder,
                    self.pal.accent,
                    (
                        t!("The backups are open in the file manager"),
                        t!("Copy what you need from there."),
                    ),
                    backup_button("backup-browse-end", t!("Close"), false),
                )],
            ));
        }
        let free = self.view.work.is_none();
        let list = match &self.view.snapshots {
            Some(Ok(list)) => list.as_slice(),
            _ => &[],
        };
        let rows: Vec<FormRow> = list
            .iter()
            .enumerate()
            .filter_map(|(index, snapshot)| {
                let browse = backup_id("backup-browse-", index)?;
                let all = backup_id("backup-all-", index)?;
                let buttons = two_buttons([
                    (browse, t!("Look inside"), false),
                    (all, t!("Everything"), false),
                ]);
                let title = backup_text::when(&snapshot.time);
                Some(FormRow::new(title, "", free.then_some(buttons)))
            })
            .collect();
        if rows.is_empty() {
            cards.push(self.card("", [self.restore_row()]));
            return;
        }
        cards.push(self.card(t!("Choose a backup"), rows));
        cards.push(self.card(
            "",
            [
                FormRow::new(
                    t!("“Look inside” opens the backup in the file manager"),
                    t!("Copy what you need from there."),
                    None,
                ),
                FormRow::new(
                    t!("“Everything” makes a copy of all files"),
                    t!("In the folder “{name}”, beside your files", name = t!("Restored files")),
                    None,
                ),
            ],
        ));
    }
}
