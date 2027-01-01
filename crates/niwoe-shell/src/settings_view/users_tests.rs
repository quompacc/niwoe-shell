//! The page "Benutzer": what can be clicked, on both sizes and in every
//! language. `NIWOE_SETTINGS_PREVIEW=dir` saves it, dark and light.
use super::*;
use crate::users::{tests::sample, Edit, Field, Notice, UserAccounts, UserState};
use crate::yubikeys::{switch_ids, Step, Sticks, ADD_ID, PASSWORDS_ID, REMOVE_IDS};
use niwoe_sys::yubikey::{Place, Refusal, Stick, MAX};

fn ids(name: &str, accounts: UserAccounts, edit: Option<&Edit>) -> Vec<&'static str> {
    let dir = std::env::var("NIWOE_SETTINGS_PREVIEW").ok();
    let state = UserState::Ready(Box::new(accounts));
    let mut found: Vec<Vec<&'static str>> = Vec::new();
    for language in niwoe_i18n::Language::ALL {
        niwoe_i18n::with_language(language, || {
            for (mode, config) in [
                ("dark", ThemeConfig::default()),
                ("light", super::shortcut_tests::light()),
            ] {
                for (width, height) in [(1200, 820), (1040, 700)] {
                    let root = super::provider_tests::tree_with_state(
                        (width, height),
                        SettingsCategory::Users,
                        FormView::default(),
                        &super::layout_tests::SHIPPED_SHORTCUTS,
                        &config,
                        (&state, edit),
                        (&Default::default(), None),
                    );
                    let viewport = niwoe_ui::PixelSize { width, height };
                    let layout = niwoe_ui::compute_layout(root.as_ref(), viewport).unwrap();
                    let targets = crate::widget_traversal::reachable_targets(
                        root.as_ref(),
                        &layout,
                        viewport,
                    );
                    let own = targets.iter().map(|(id, _)| *id);
                    found.push(own.filter(|id| id.starts_with("user-")).collect());
                    if let Some(dir) = &dir {
                        let language = language.code();
                        super::about_tests::paint(root.as_ref(), width, height, &config)
                            .save_png(format!("{dir}/users-{name}-{language}-{mode}-{width}.png"))
                            .unwrap();
                    }
                }
            }
        });
    }
    assert!(found.windows(2).all(|pair| pair[0] == pair[1]), "{found:?}");
    found.remove(0)
}

#[test]
fn every_detail_can_be_changed() {
    let mut all = Field::ALL.map(Field::edit_id).to_vec();
    all.push(ADD_ID);
    assert_eq!(ids("page", sample(), None), all);
    // Without a readable file only the name can be.
    let unread = UserAccounts {
        profile: None,
        notice: Notice::NameNotChanged,
        ..sample()
    };
    assert_eq!(ids("unread", unread, None), [Field::Name.edit_id(), ADD_ID]);
}

#[test]
fn a_typed_line_offers_save_and_cancel() {
    let mut edit = Edit::new(Field::Email, &sample());
    let want = [
        "user-edit-name",
        "user-cancel",
        "user-save",
        "user-edit-phone",
        ADD_ID,
    ];
    assert_eq!(ids("typing", sample(), Some(&edit)), want);
    // The longest line stays inside its row, refused or not.
    (0..300).for_each(|_| edit.push('@'));
    assert!(edit.change().is_none());
    assert_eq!(ids("refused", sample(), Some(&edit)), want);
}

/// An account with `count` keys, the switches on and off.
fn with_sticks(count: usize) -> UserAccounts {
    let names = ["Schlüsselbund", "Ersatz im Schreibtisch, ganz hinten"];
    let stick = |at: usize| Stick::new(&format!(":k{at},p,es256,"), names[at % 2]).unwrap();
    UserAccounts {
        sticks: Sticks {
            own: (0..count).map(stick).collect(),
            sudo: true,
            rights: false,
            passwords: true,
            step: None,
        },
        ..sample()
    }
}

#[test]
fn keys_can_be_added_removed_and_switched() {
    // Turning off what is on, and on what is off.
    let switches = [switch_ids(Place::Sudo)[1], switch_ids(Place::Rights)[0]];
    let details = Field::ALL.map(Field::edit_id);
    let want = |own: &[&'static str]| -> Vec<&'static str> {
        let ends = [PASSWORDS_ID];
        [&details, own, &switches, &ends[..]].concat()
    };
    let two = [REMOVE_IDS[0], REMOVE_IDS[1], ADD_ID];
    assert_eq!(ids("sticks", with_sticks(2), None), want(&two));
    // A full list offers no more.
    assert_eq!(ids("full", with_sticks(MAX), None), want(&REMOVE_IDS));

    // While one is enrolled there is no second.
    for (name, step) in [("checking", Step::Checking), ("touch", Step::Touch)] {
        let mut busy = with_sticks(1);
        busy.sticks.step = Some(step);
        assert_eq!(ids(name, busy, None), want(&REMOVE_IDS[..1]));
    }
    let edit = Edit::new(Field::Stick, &with_sticks(1));
    let typing = [REMOVE_IDS[0], "user-cancel", "user-save"];
    assert_eq!(ids("name", with_sticks(1), Some(&edit)), want(&typing));
    let told = UserAccounts {
        notice: Notice::Stick(Refusal::WrongPassword),
        ..with_sticks(1)
    };
    let one = [REMOVE_IDS[0], ADD_ID];
    assert_eq!(ids("refused-key", told, None), want(&one));
}

#[test]
fn a_key_needs_a_name() {
    let mut edit = Edit::new(Field::Stick, &sample());
    assert!(edit.change().is_none() && edit.refused);
    "Büro".chars().for_each(|c| edit.push(c));
    assert_eq!(edit.change().unwrap().value, "Büro");
}
