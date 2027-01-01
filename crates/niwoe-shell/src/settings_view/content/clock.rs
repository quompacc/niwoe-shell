// ─── Page "Time and weather" ──────────────────────────────────────────────────

use crate::clock_settings::{self as clock, ClockState, Edit as ClockEdit, Search, SystemClock};

fn build_clock_content(ctx: &SettingsContentContext<'_>) -> Box<dyn Widget> {
    let mut cards = Vec::new();
    match ctx.clock_state {
        ClockState::Loading => {
            let row = FormRow::new(t!("Reading the clock"), "", None);
            cards.push(form_card(ctx, "", [row]));
        }
        ClockState::Ready(system) => {
            if system.failed {
                let row = FormRow::new(
                    t!("The clock was not changed"),
                    t!("The system did not take the change."),
                    None,
                );
                cards.push(form_card(ctx, "", [row]));
            }
            cards.push(form_card(ctx, t!("This computer"), system_clock_rows(ctx, system)));
        }
    }
    let style = ctx.clock_style;
    let hours = clock::HOURS.map(|(id, action, label)| {
        let chosen = action == clock::Action::TwelveHours(style.twelve_hours);
        (id, niwoe_i18n::tr(label), chosen)
    });
    let dates = clock::PANEL_DATE.map(|(id, action, label)| {
        let chosen = action == clock::Action::PanelDate(style.panel_date);
        (id, niwoe_i18n::tr(label), chosen)
    });
    cards.push(form_card(
        ctx,
        t!("How it is shown"),
        [
            segment_row(t!("Time"), t!("For NIWOE and the lock screen."), hours),
            segment_row(t!("Date in the panel"), "", dates),
        ],
    ));
    cards.push(form_card(ctx, t!("Weather"), weather_rows(ctx)));
    build_form_page(ctx, cards)
}

fn clock_button(id: &'static str, label: &'static str) -> Option<Box<dyn Widget>> {
    Some(Box::new(FormButton {
        id: Some(id),
        label: label.into(),
        primary: false,
    }))
}

fn system_clock_rows(ctx: &SettingsContentContext<'_>, system: &SystemClock) -> Vec<FormRow> {
    use clock::Network;
    let mut rows = Vec::new();
    let switch = clock::NETWORK.map(|(id, action, label)| (id, action == clock::Action::Network(true), label));
    let title = t!("Set the time from the network");
    rows.push(match system.network {
        Network::Missing => FormRow::new(title, t!("The program chrony is not installed."), None),
        Network::Off => switch_row(title, "", &switch, false),
        Network::On { agreed: true } => switch_row(title, t!("The clock is exact."), &switch, true),
        Network::On { agreed: false } => {
            let note = t!("Not compared yet; this needs a connection.");
            switch_row(title, note, &switch, true)
        }
    });

    rows.push(match ctx.clock_edit {
        Some(ClockEdit::Time { typed, refused }) => {
            let note = if *refused {
                t!("This is no date and time that can be set.")
            } else {
                t!("Date and time")
            };
            let buttons = two_buttons([
                ("clock-cancel", t!("Cancel"), false),
                ("clock-save", t!("Save"), true),
            ]);
            FormRow::new(format!("{typed}|"), note, Some(buttons))
        }
        _ => FormRow::new(
            t!("Date and time"),
            clock::now_in_words(),
            clock_button("clock-edit-time", t!("Change")).filter(|_| system.by_hand()),
        ),
    });

    match ctx.clock_edit {
        Some(ClockEdit::Zone { typed, found }) => rows.extend(zone_rows(system, typed, found)),
        _ => {
            let zone = system.zone_name().unwrap_or_else(|| t!("Unknown").into());
            let note = if system.fixed_zone {
                t!("{zone} · set in /etc/rc.conf at every start", zone = zone)
            } else {
                zone
            };
            let button = clock_button("clock-edit-zone", t!("Change"));
            rows.push(FormRow::new(
                t!("Time zone"),
                note,
                button.filter(|_| !system.fixed_zone),
            ));
        }
    }
    rows
}

/// The search for a zone and what it found.
fn zone_rows(system: &SystemClock, typed: &str, found: &[usize]) -> Vec<FormRow> {
    let note = match (typed.trim(), found) {
        ("", _) => t!("City or country"),
        (_, []) => t!("Nothing found"),
        _ => "",
    };
    let title = t!("Time zone: {typed}|", typed = typed);
    let mut rows = vec![FormRow::new(title, note, clock_button("clock-cancel", t!("Cancel")))];
    let zones = clock::FOUND_IDS.iter().zip(found);
    rows.extend(zones.filter_map(|(id, at)| {
        let zone = system.zones.get(*at)?;
        let use_it = (t!("Use it"), t!("In use"));
        let id = (system.zone.as_ref() != Some(&zone.id)).then_some(*id);
        Some(choice_row(&zone.label(), zone.id.clone(), id, use_it))
    }));
    rows
}

fn weather_rows(ctx: &SettingsContentContext<'_>) -> Vec<FormRow> {
    let on = ctx.weather.on;
    let switch = clock::WEATHER.map(|(id, action, label)| (id, action == clock::Action::Weather(true), label));
    let note = t!("Asks Open-Meteo.com, which sees the place and your internet address.");
    let mut rows = vec![switch_row(t!("Weather in the panel"), note, &switch, on)];
    if let Some(ClockEdit::Place { typed, search }) = ctx.clock_edit {
        rows.extend(place_rows(ctx, typed, search));
    } else if on {
        let name: &str = match &ctx.weather.place {
            Some(place) => &place.name,
            None => t!("None chosen"),
        };
        let button = clock_button("clock-edit-place", t!("Change"));
        rows.push(FormRow::new(t!("Place##weather"), name.to_owned(), button));
    }
    rows
}

/// The search for a place and what it found.
fn place_rows(ctx: &SettingsContentContext<'_>, typed: &str, search: &Search) -> Vec<FormRow> {
    let note = match search {
        Search::Typing => t!("City or village"),
        Search::Asking => t!("Searching"),
        Search::Failed => t!("The service was not reached."),
        Search::Found(found) if found.is_empty() => t!("Nothing found"),
        Search::Found(_) => "",
    };
    let buttons = two_buttons([
        ("clock-cancel", t!("Cancel"), false),
        ("clock-save", t!("Search##button: look for the selected text"), true),
    ]);
    let title = t!("Place: {typed}|", typed = typed);
    let mut rows = vec![FormRow::new(title, note, Some(buttons))];
    if let Search::Found(found) = search {
        rows.extend(clock::FOUND_IDS.iter().zip(found).map(|(id, found)| {
            let used = ctx.weather.place.as_ref() == Some(&found.place);
            let use_it = (t!("Use it"), t!("In use"));
            choice_row(&found.place.name, found.region.clone(), (!used).then_some(*id), use_it)
        }));
    }
    rows
}
