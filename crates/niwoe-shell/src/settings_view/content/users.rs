// ─── Page "Benutzer" ────────────────────────────────────────────────────────

fn build_users_content(ctx: &SettingsContentContext<'_>) -> Box<dyn Widget> {
    let cards = match ctx.user_accounts {
        crate::users::UserState::Loading => {
            let row = FormRow::new(t!("Loading accounts"), "", None);
            vec![form_card(ctx, "", vec![row])]
        }
        crate::users::UserState::Unavailable => {
            let row = FormRow::new(
                t!("Account list unavailable"),
                t!("The local accounts could not be read."),
                None,
            );
            vec![form_card(ctx, "", vec![row])]
        }
        crate::users::UserState::Ready(accounts) => user_cards(ctx, accounts),
    };
    build_form_page(ctx, cards)
}

fn user_cards(
    ctx: &SettingsContentContext<'_>,
    accounts: &crate::users::UserAccounts,
) -> Vec<FormCard> {
    use crate::users::{Field, Notice};
    let mut cards = Vec::new();
    let notice = match accounts.notice {
        Notice::None => None,
        Notice::NameNotChanged => Some((
            t!("The name was not changed"),
            t!("The system did not take the change."),
        )),
        Notice::NotSaved => Some((
            t!("That could not be saved"),
            t!("The file with your details cannot be written."),
        )),
    };
    if let Some((title, note)) = notice {
        cards.push(form_card(ctx, "", [FormRow::new(title, note, None)]));
    }

    let mut details: Vec<FormRow> = Field::ALL
        .into_iter()
        .filter(|field| *field == Field::Name || accounts.profile.is_some())
        .map(|field| user_detail_row(ctx, accounts, field))
        .collect();
    details.push(if accounts.profile.is_some() {
        FormRow::new(
            t!("Who sees this"),
            t!("Sign-in and lock show only the name. E-mail and phone stay in your account."),
            None,
        )
    } else {
        FormRow::new(
            t!("E-mail and phone cannot be read"),
            t!("Check the file profile.toml in ~/.config/niwoe."),
            None,
        )
    });
    cards.push(form_card(ctx, t!("About you"), details));

    let kind = if accounts.admin {
        t!("Administrator")
    } else {
        t!("Standard")
    };
    cards.push(form_card(
        ctx,
        t!("Account"),
        [
            fact_row(t!("Login name"), &accounts.login),
            fact_row(t!("Account type"), kind),
            fact_row(t!("Home folder"), &accounts.home),
            fact_row(t!("Command line"), &accounts.shell),
        ],
    ));
    if !accounts.others.is_empty() {
        let rows: Vec<FormRow> = accounts
            .others
            .iter()
            .map(|(shown, login)| fact_row(shown.as_str(), login))
            .collect();
        cards.push(form_card(ctx, t!("Other people on this computer"), rows));
    }
    cards
}

/// A detail with its button, or the line while it is typed.
fn user_detail_row(
    ctx: &SettingsContentContext<'_>,
    accounts: &crate::users::UserAccounts,
    field: crate::users::Field,
) -> FormRow {
    if let Some(edit) = ctx.user_edit.filter(|edit| edit.field == field) {
        let note: String = if edit.refused {
            t!("This cannot be saved. Please check it.").into()
        } else {
            t!("{field} · Enter saves · Esc cancels", field = field.label())
        };
        let buttons = two_buttons([
            ("user-cancel", t!("Cancel"), false),
            ("user-save", t!("Save"), true),
        ]);
        return FormRow::new(format!("{}|", edit.typed), note, Some(buttons));
    }
    let value = match accounts.value(field) {
        "" => t!("Not given"),
        value => value,
    };
    let button = FormButton {
        id: Some(field.edit_id()),
        label: t!("Change").into(),
        primary: false,
    };
    FormRow::new(field.label(), value.to_owned(), Some(Box::new(button)))
}
