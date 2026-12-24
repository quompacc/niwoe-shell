//! The page "Benutzer": what can be clicked, on both sizes and in every
//! language. `NIWOE_SETTINGS_PREVIEW=dir` saves it, dark and light.
use super::*;
use crate::users::{tests::sample, Edit, Field, Notice, UserAccounts, UserState};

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
    let all = Field::ALL.map(Field::edit_id);
    assert_eq!(ids("page", sample(), None), all);
    // Without a readable file only the name can be.
    let unread = UserAccounts {
        profile: None,
        notice: Notice::NameNotChanged,
        ..sample()
    };
    assert_eq!(ids("unread", unread, None), [Field::Name.edit_id()]);
}

#[test]
fn a_typed_line_offers_save_and_cancel() {
    let mut edit = Edit::new(Field::Email, &sample());
    let want = [
        "user-edit-name",
        "user-cancel",
        "user-save",
        "user-edit-phone",
    ];
    assert_eq!(ids("typing", sample(), Some(&edit)), want);
    // The longest line stays inside its row, refused or not.
    (0..300).for_each(|_| edit.push('@'));
    assert!(edit.change().is_none());
    assert_eq!(ids("refused", sample(), Some(&edit)), want);
}
