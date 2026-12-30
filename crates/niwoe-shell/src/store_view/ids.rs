//! The widget ids of the store and the actions they stand for. Items are
//! numbered by their place in the shown list ([`crate::store::listing`]),
//! so a click finds its program again without the tree.
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// More items than any list shows (with Flathub a few thousand).
const ITEM_IDS: usize = 8192;
const OPEN_PREFIX: &str = "store-open-";
const ACT_PREFIX: &str = "store-act-";
const SIMILAR_PREFIX: &str = "store-similar-";

pub(crate) const INSTALL: &str = "store-install";
/// On the page of a program from Flathub that Arch has too.
pub(crate) const INSTALL_PACKAGE: &str = "store-install-package";
pub(crate) const REMOVE: &str = "store-remove";
pub(crate) const LAUNCH: &str = "store-launch";
pub(crate) const CANCEL: &str = "store-cancel";
pub(crate) const HOMEPAGE: &str = "store-homepage";
pub(crate) const BACK: &str = "store-back";
pub(crate) const FORWARD: &str = "store-forward";
/// The steps in the head: all apps, and the section of a program's page.
pub(crate) const HOME: &str = "store-crumb-home";
pub(crate) const SECTION: &str = "store-crumb-section";
pub(crate) const FLATHUB_ON: &str = "store-flathub-on";
pub(crate) const FLATHUB_OFF: &str = "store-flathub-off";
pub(crate) const PAGE_PREVIOUS: &str = "store-page-previous";
pub(crate) const PAGE_NEXT: &str = "store-page-next";

/// What a click or Enter on a store widget does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StoreAction {
    /// Open the page of the n-th item of the shown list.
    Open(usize),
    /// The n-th item's own action: install it.
    Act(usize),
    /// On a program's page: open the n-th of its similar programs.
    Similar(usize),
    Install,
    InstallPackage,
    Remove,
    Launch,
    Cancel,
    Homepage,
    /// Turn Flathub on or off.
    Flathub {
        on: bool,
    },
    /// To what was shown before, and forward again.
    Step {
        forward: bool,
    },
    /// To the first page.
    Home,
    /// From a program's page to its section.
    Section,
    Page {
        forward: bool,
    },
}

type Ids = Mutex<HashMap<usize, &'static str>>;

/// The id of the n-th item, made when it is first shown. The few bytes
/// stay for the life of the shell, like the other static ids.
fn item(ids: &'static OnceLock<Ids>, prefix: &str, index: usize) -> Option<&'static str> {
    if index >= ITEM_IDS {
        return None;
    }
    let mut ids = ids.get_or_init(Default::default).lock().ok()?;
    let id = ids
        .entry(index)
        .or_insert_with(|| Box::leak(format!("{prefix}{index}").into_boxed_str()));
    Some(*id)
}

pub(crate) fn open_id(index: usize) -> Option<&'static str> {
    static IDS: OnceLock<Ids> = OnceLock::new();
    item(&IDS, OPEN_PREFIX, index)
}

pub(crate) fn act_id(index: usize) -> Option<&'static str> {
    static IDS: OnceLock<Ids> = OnceLock::new();
    item(&IDS, ACT_PREFIX, index)
}

pub(crate) fn similar_id(index: usize) -> Option<&'static str> {
    static IDS: OnceLock<Ids> = OnceLock::new();
    item(&IDS, SIMILAR_PREFIX, index)
}

pub(crate) fn action_for_id(id: &str) -> Option<StoreAction> {
    let indexed = |prefix: &str| id.strip_prefix(prefix)?.parse::<usize>().ok();
    if let Some(i) = indexed(OPEN_PREFIX) {
        return Some(StoreAction::Open(i));
    }
    if let Some(i) = indexed(ACT_PREFIX) {
        return Some(StoreAction::Act(i));
    }
    if let Some(i) = indexed(SIMILAR_PREFIX) {
        return Some(StoreAction::Similar(i));
    }
    Some(match id {
        INSTALL => StoreAction::Install,
        INSTALL_PACKAGE => StoreAction::InstallPackage,
        REMOVE => StoreAction::Remove,
        LAUNCH => StoreAction::Launch,
        CANCEL => StoreAction::Cancel,
        HOMEPAGE => StoreAction::Homepage,
        BACK => StoreAction::Step { forward: false },
        FORWARD => StoreAction::Step { forward: true },
        HOME => StoreAction::Home,
        SECTION => StoreAction::Section,
        FLATHUB_ON => StoreAction::Flathub { on: true },
        FLATHUB_OFF => StoreAction::Flathub { on: false },
        PAGE_PREVIOUS => StoreAction::Page { forward: false },
        PAGE_NEXT => StoreAction::Page { forward: true },
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_and_actions_round_trip() {
        assert_eq!(open_id(7), Some("store-open-7"));
        assert_eq!(act_id(0), Some("store-act-0"));
        assert!(open_id(ITEM_IDS).is_none());
        assert_eq!(
            action_for_id(open_id(12).unwrap()),
            Some(StoreAction::Open(12))
        );
        assert_eq!(action_for_id("store-act-3"), Some(StoreAction::Act(3)));
        assert_eq!(
            action_for_id(similar_id(2).unwrap()),
            Some(StoreAction::Similar(2))
        );
        assert_eq!(
            action_for_id(PAGE_NEXT),
            Some(StoreAction::Page { forward: true })
        );
        assert_eq!(action_for_id("store-open-x"), None);
        assert_eq!(action_for_id("settings-cat-theme"), None);
        // The same text every time: no new leak per call.
        assert!(std::ptr::eq(open_id(1).unwrap(), open_id(1).unwrap()));
    }
}
