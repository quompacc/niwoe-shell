//! The widget ids of the store and the actions they stand for. Items are
//! numbered by their place in the shown list ([`crate::store::listing`]),
//! so a click finds its program again without the tree.
use std::sync::OnceLock;

/// More items than any list shows (the catalogue has about 115).
const ITEM_IDS: usize = 384;
const OPEN_PREFIX: &str = "store-open-";
const ACT_PREFIX: &str = "store-act-";
const SIMILAR_PREFIX: &str = "store-similar-";

pub(crate) const INSTALL: &str = "store-install";
pub(crate) const REMOVE: &str = "store-remove";
pub(crate) const LAUNCH: &str = "store-launch";
pub(crate) const CANCEL: &str = "store-cancel";
pub(crate) const HOMEPAGE: &str = "store-homepage";
pub(crate) const BACK: &str = "store-back";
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
    Remove,
    Launch,
    Cancel,
    Homepage,
    /// From a program's page back to the list.
    Back,
    Page {
        forward: bool,
    },
}

fn table(cell: &'static OnceLock<Vec<&'static str>>, prefix: &str) -> &'static [&'static str] {
    // Built once; the few kilobytes stay for the life of the shell, like
    // the other static ids.
    cell.get_or_init(|| {
        (0..ITEM_IDS)
            .map(|i| &*Box::leak(format!("{prefix}{i}").into_boxed_str()))
            .collect()
    })
}

pub(crate) fn open_id(index: usize) -> Option<&'static str> {
    static IDS: OnceLock<Vec<&'static str>> = OnceLock::new();
    table(&IDS, OPEN_PREFIX).get(index).copied()
}

pub(crate) fn act_id(index: usize) -> Option<&'static str> {
    static IDS: OnceLock<Vec<&'static str>> = OnceLock::new();
    table(&IDS, ACT_PREFIX).get(index).copied()
}

pub(crate) fn similar_id(index: usize) -> Option<&'static str> {
    static IDS: OnceLock<Vec<&'static str>> = OnceLock::new();
    table(&IDS, SIMILAR_PREFIX).get(index).copied()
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
        REMOVE => StoreAction::Remove,
        LAUNCH => StoreAction::Launch,
        CANCEL => StoreAction::Cancel,
        HOMEPAGE => StoreAction::Homepage,
        BACK => StoreAction::Back,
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
        // The same table every time: no new leak per call.
        assert!(std::ptr::eq(open_id(1).unwrap(), open_id(1).unwrap()));
    }
}
