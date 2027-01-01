// ─── Page "Datensicherung": its start with state, settings and retention ─────

impl BackupPage<'_> {
    fn working(&self) -> Option<FormRow> {
        let work = self.view.work.as_ref()?;
        let p = work.progress;
        let of = t!(
            "{done} of {total}. You can go on working.",
            done = backup_text::size(p.done),
            total = backup_text::size(p.total)
        );
        let first = self.view.record.last_success == 0;
        let (title, note) = match work.kind {
            Kind::Checking => (t!("Preparing the backup"), String::new()),
            Kind::CleaningUp => (
                t!("Making room"),
                t!("Your files are backed up; old backups are let go.").into(),
            ),
            Kind::Testing => (
                t!("Checking whether the backup can be read"),
                t!("Once a month. Your files are backed up.").into(),
            ),
            Kind::BackingUp if first => (t!("The first backup is running"), of),
            Kind::BackingUp => (t!("The backup is running"), of),
            Kind::Restoring => (t!("The files are coming back"), of),
        };
        let note = if p.total == 0 && matches!(work.kind, Kind::BackingUp | Kind::Restoring) {
            t!("Looking through the files").into()
        } else {
            note
        };
        let stop = if work.stopping {
            Some(Box::new(FormValue::new(t!("Stopping …"))) as Box<dyn Widget>)
        } else {
            backup_button("backup-stop", t!("Stop"), false)
        };
        Some(self.row(Symbol::Refresh, self.pal.accent, (title, &note), stop))
    }

    /// The card at the top while something runs, with how far it is.
    fn work_card(&self) -> Option<FormCard> {
        let row = self.working()?;
        let width = settings_group_width(self.size.0);
        let percent = (self.view.work.as_ref()?.progress.fraction * 100.0) as u8;
        let bar = niwoe_ui::widget::form_slider::Meter { percent, width };
        Some(FormCard::new("", [row], width).above(Box::new(bar), bar.height()))
    }

    fn home(&self, cards: &mut Vec<FormCard>, settings: &BackupSettings) {
        cards.push(self.work_card().unwrap_or_else(|| self.status(settings)));
        cards.push(self.card("", [self.restore_row()]));
        cards.push(self.settings(settings));
        cards.push(self.card(t!("How long backups stay"), self.keep(settings)));
    }

    fn status(&self, settings: &BackupSettings) -> FormCard {
        use niwoe_backup::Every;
        let record = &self.view.record;
        let place = niwoe_backup::places::target_name(&settings.target);
        let last = (record.last_success > 0).then(|| {
            t!("Last: {time}", time = backup_text::at(record.last_success))
        });
        let failure = Failure::from_code(&record.failure);
        let (symbol, color, title, note) = if let Some(failure) = failure {
            let why = backup_text::failure(failure, &place);
            let note = last.map_or(why.clone(), |last| format!("{why} {last}"));
            let title = if failure == Failure::Cancelled {
                t!("The backup was stopped")
            } else {
                t!("The last backup failed")
            };
            (Symbol::Warning, self.pal.warning, title, note)
        } else if record.damaged {
            (
                Symbol::Warning,
                self.pal.warning,
                t!("The backup is damaged"),
                backup_text::damaged().to_string(),
            )
        } else if record.last_success == 0 {
            (
                Symbol::Disk,
                self.pal.text_dim,
                t!("Nothing is backed up yet"),
                String::new(),
            )
        } else {
            let mut note = backup_text::at(record.last_success);
            if record.unread > 0 {
                note = t!(
                    "{time}. Files that could not be read: {count}",
                    time = note,
                    count = record.unread
                );
            }
            let quiet = !settings.on || settings.every == Every::Never;
            let title = if quiet {
                t!("Backed up; the next one only by hand")
            } else if record.unread > 0 {
                t!("Backed up, except for some files")
            } else if !self.view.elsewhere.is_empty() {
                t!("Backed up, without the other drives")
            } else {
                t!("Everything is backed up")
            };
            if record.unread > 0 {
                (Symbol::Warning, self.pal.warning, title, note)
            } else {
                (Symbol::CheckCircle, self.pal.success, title, note)
            }
        };
        let button = backup_button("backup-now", t!("Back up now"), failure.is_some());
        self.card("", [self.row(symbol, color, (title, &note), button)])
    }

    fn restore_row(&self) -> FormRow {
        let (note, open) = match &self.view.snapshots {
            None => (t!("Reading the backups").to_string(), false),
            Some(Err(_)) => (
                t!("Only while the place of the backup can be reached").into(),
                false,
            ),
            Some(Ok(list)) => match list.last() {
                None => (t!("There is no backup yet").into(), false),
                Some(oldest) => (
                    t!(
                        "Backups: {count}, the oldest: {time}",
                        count = list.len(),
                        time = backup_text::when(&oldest.time)
                    ),
                    true,
                ),
            },
        };
        self.row(
            Symbol::History,
            self.pal.text_dim,
            (t!("Get files back"), &note),
            backup_button("backup-restore", t!("Open"), false).filter(|_| open),
        )
    }

    fn settings(&self, settings: &BackupSettings) -> FormCard {
        use niwoe_backup::Every;
        let free = self.view.work.is_none();
        let mut place = niwoe_backup::places::target_name(&settings.target);
        if niwoe_backup::found::is_ours(&settings.target) {
            place = format!("{place} · {}", niwoe_backup::found::name(&settings.target));
        }
        let mut rows = vec![FormRow::new(
            t!("Place"),
            place,
            backup_button("backup-set-up", t!("Change"), false).filter(|_| free),
        )];
        let names = |every| match every {
            Every::Hour => t!("Every hour"),
            Every::Day => t!("Every day"),
            Every::Week => t!("Every week"),
            Every::Never => t!("Only by hand"),
        };
        rows.extend(open_list_rows(
            self.form.open,
            LIST_BACKUP_EVERY,
            (t!("How often"), t!("NIWOE catches up on missed backups.")),
            "",
            backup_action::EVERY.map(|(id, every)| (id, names(every), every == settings.every)),
        ));
        let folders: Vec<String> = settings
            .exclude
            .iter()
            .map(|folder| niwoe_backup::places::name(folder))
            .collect();
        let folders = if folders.is_empty() {
            t!("Only caches and the trash").to_string()
        } else {
            folders.join(", ")
        };
        let drives = self.view.elsewhere.iter().map(|place| backup_text::short(place));
        let drives = drives.collect::<Vec<_>>().join(", ");
        let folders = match drives.is_empty() {
            true => folders,
            false => t!("{folders}, other drives: {drives}", folders = folders, drives = drives),
        };
        rows.push(FormRow::new(
            t!("Left out"),
            folders,
            backup_button("backup-folders", t!("Edit"), false),
        ));
        rows.push(FormRow::new(
            t!("Key"),
            t!("Needed to get at the files on another computer"),
            if self.view.key.is_some() {
                backup_button("backup-key-hide", t!("Hide"), false)
            } else {
                backup_button("backup-key-show", t!("Show"), false)
            },
        ));
        if let Some(key) = &self.view.key {
            rows.extend(self.key_rows(key));
        }
        rows.push(switch_row(
            t!("Back up automatically"),
            "",
            &[("backup-on", true, ""), ("backup-off", false, "")],
            settings.on,
        ));
        self.card(t!("Settings"), rows)
    }

    fn keep(&self, settings: &BackupSettings) -> Vec<FormRow> {
        let keep = settings.keep;
        let lists: [KeepList; 3] = [
            (LIST_BACKUP_DAYS, t!("One backup per day"), &backup_action::DAYS, keep.days),
            (LIST_BACKUP_WEEKS, t!("One backup per week"), &backup_action::WEEKS, keep.weeks),
            (LIST_BACKUP_MONTHS, t!("One backup per month"), &backup_action::MONTHS, keep.months),
        ];
        let mut rows = Vec::new();
        for (list, title, choices, now) in lists {
            let name = |n: u32| match list {
                _ if n == 0 => t!("None").to_string(),
                LIST_BACKUP_DAYS => t!("{count} days", count = n),
                LIST_BACKUP_WEEKS => t!("{count} weeks", count = n),
                _ => t!("{count} months", count = n),
            };
            let names: Vec<String> = choices.iter().map(|(_, n)| name(*n)).collect();
            let choices = choices
                .iter()
                .zip(&names)
                .map(|((id, n), name)| (*id, name.as_str(), *n == now));
            rows.extend(open_list_rows(
                self.form.open,
                list,
                (title, ""),
                &name(now),
                choices,
            ));
        }
        rows
    }
}
