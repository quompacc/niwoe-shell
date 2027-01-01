/// The YubiKeys of the person and what a touch of them is enough for.
fn stick_card(
    ctx: &SettingsContentContext<'_>,
    accounts: &crate::users::UserAccounts,
) -> FormCard {
    use crate::users::{Field, Notice};
    use crate::yubikeys::{switch_ids, Step, PASSWORDS_ID, REMOVE_IDS};
    use niwoe_sys::yubikey::{Place, MAX};

    let sticks = &accounts.sticks;
    let mut rows = Vec::new();
    if let Notice::Stick(refusal) = accounts.notice {
        let (title, note) = stick_refusal(refusal);
        rows.push(FormRow::new(title, note, None));
    }
    for (stick, id) in sticks.own.iter().zip(REMOVE_IDS) {
        rows.push(button_row_of(&stick.name, t!("YubiKey"), id, t!("Remove")));
    }
    let adding = ctx.user_edit.is_some_and(|edit| edit.field == Field::Stick);
    match sticks.step {
        Some(Step::Checking) => rows.push(FormRow::new(t!("Checking the password"), "", None)),
        Some(Step::Touch) => rows.push(FormRow::new(
            t!("Touch the YubiKey now"),
            t!("It blinks and waits for half a minute."),
            None,
        )),
        None if adding => rows.push(user_detail_row(ctx, accounts, Field::Stick)),
        None if sticks.own.len() < MAX => rows.push(button_row(
            t!("Add a YubiKey"),
            t!("Then a touch is enough instead of the password."),
            Field::Stick.edit_id(),
            t!("Add"),
        )),
        None => {}
    }
    if !sticks.own.is_empty() {
        for (place, title, note, on) in [
            (
                Place::Sudo,
                t!("In the terminal"),
                t!("For commands with sudo"),
                sticks.sudo,
            ),
            (
                Place::Rights,
                t!("When a program asks for rights"),
                t!("For example to install or remove programs"),
                sticks.rights,
            ),
        ] {
            let [turn_on, turn_off] = switch_ids(place);
            let options = [(turn_on, true, ""), (turn_off, false, "")];
            rows.push(switch_row(title, note, &options, on));
        }
    }
    if sticks.passwords {
        rows.push(button_row(
            t!("Password manager"),
            t!("There you set the YubiKey up for each database."),
            PASSWORDS_ID,
            t!("Open##button"),
        ));
    }
    form_card(ctx, t!("YubiKey"), rows)
}

fn stick_refusal(refusal: niwoe_sys::yubikey::Refusal) -> (&'static str, &'static str) {
    use niwoe_sys::yubikey::Refusal;
    match refusal {
        Refusal::Failed => (
            t!("That did not work"),
            t!("Nothing was changed."),
        ),
        Refusal::WrongPassword => (
            t!("The password was not taken"),
            t!("After three wrong ones it takes ten minutes until it is checked again."),
        ),
        Refusal::NotPluggedIn => (
            t!("The YubiKey is not plugged in"),
            t!("Plug it in and add it again."),
        ),
        Refusal::Several => (
            t!("More than one key is plugged in"),
            t!("Leave only the one that is to be added."),
        ),
        Refusal::NotTouched => (
            t!("The YubiKey was not touched"),
            t!("Nothing was changed."),
        ),
        Refusal::WantsPin => (
            t!("This YubiKey asks for its PIN, that does not work here"),
            t!("Nothing was changed."),
        ),
        Refusal::Known => (
            t!("This YubiKey is in the list already"),
            t!("Nothing was changed."),
        ),
        Refusal::NoPrograms => (
            t!("The package pam-u2f is missing"),
            t!("Nothing was changed."),
        ),
        Refusal::TooMany => (
            t!("There are too many keys"),
            t!("Remove one before you add another."),
        ),
    }
}
