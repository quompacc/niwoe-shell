// ─── Page "Datensicherung": which backup in the chosen place ─────────────────

impl BackupPage<'_> {
    fn which(
        &self,
        cards: &mut Vec<FormCard>,
        found: &[niwoe_backup::found::Found],
        new: Option<&std::path::Path>,
    ) {
        let free = self.view.work.is_none();
        let current = self.view.settings.as_ref().map(|s| s.target.as_path());
        let title = match (free, found.is_empty()) {
            (false, _) => t!("Preparing the backup"),
            (_, true) => t!("Change the place of the backup?"),
            (_, false) => t!("There are backups here already"),
        };
        let back = backup_button("backup-home", t!("Cancel"), false).filter(|_| free);
        cards.push(self.card("", [FormRow::new(title, "", back)]));
        if let Some(current) = current {
            let place = niwoe_backup::places::target_name(current);
            cards.push(self.card(
                "",
                [self.row(
                    Symbol::Warning,
                    self.pal.warning,
                    (
                        &t!("The backup on “{place}” does not go on", place = place),
                        t!("If you change, it stays there as it is and nothing is added."),
                    ),
                    None,
                )],
            ));
        }
        let rows: Vec<FormRow> = found
            .iter()
            .enumerate()
            .filter_map(|(index, found)| {
                let id = backup_id("backup-take-", index)?;
                let note = match found.last {
                    Some(at) => t!("Last: {time}", time = backup_text::at(at)),
                    None => t!("There is no backup yet").to_string(),
                };
                let control = if current == Some(found.path.as_path()) {
                    Some(Box::new(FormValue::new(t!("In use"))) as Box<dyn Widget>)
                } else {
                    backup_button(id, t!("Go on with it"), false).filter(|_| free)
                };
                Some(self.row(
                    Symbol::History,
                    self.pal.text_dim,
                    (&found.name, &note),
                    control,
                ))
            })
            .collect();
        if !rows.is_empty() {
            cards.push(self.card(t!("Backups in this place"), rows));
        }
        if let Some(new) = new {
            let name = niwoe_backup::found::name(new);
            cards.push(self.card(
                "",
                [self.row(
                    Symbol::Plus,
                    self.pal.text_dim,
                    (t!("New backup"), &name),
                    backup_button("backup-new", t!("Create"), found.is_empty()).filter(|_| free),
                )],
            ));
        }
    }
}
