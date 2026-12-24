//! What the settings page "Wiederherstellung" knows and does: the snapshots
//! the package service lists, the one asked about, and the return to it.

use super::{client, state, update, Job, Service};
use niwoe_i18n::t;
use std::sync::OnceLock;

/// What the page shows, part of [`super::View`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Restore {
    /// Newest first.
    pub(crate) list: Vec<Snapshot>,
    /// Returned already, the restart is still to come.
    pub(crate) aside: bool,
    /// Whether the list was read; the code when it could not be.
    pub(crate) read: Result<bool, String>,
    /// The snapshot the page asks about: name and shown time.
    pub(crate) chosen: Option<Snapshot>,
}

impl Default for Restore {
    fn default() -> Self {
        Self {
            list: Vec::new(),
            aside: false,
            read: Ok(false),
            chosen: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Snapshot {
    pub(crate) name: String,
    /// "22.12.2026, 13:28", local time.
    pub(crate) time: String,
}

impl Snapshot {
    /// Why it was taken; the last word of its name says so.
    pub(crate) fn reason(&self) -> &'static str {
        let has = |word: &str| self.name.split('-').any(|part| part == word);
        if has("update") {
            t!("Before an update")
        } else if has("install") {
            t!("Before installing an app")
        } else if has("remove") {
            t!("Before removing an app")
        } else {
            t!("Snapshot")
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    /// "Zurückkehren" on the row at this index: ask first.
    Ask(usize),
    /// The question is answered with yes.
    Go,
    Back,
}

impl Restore {
    pub(super) fn take(&mut self, list: Vec<(String, i64)>, aside: bool) {
        self.list = list
            .into_iter()
            .filter_map(|(name, secs)| {
                let time = local_time(secs)?;
                Some(Snapshot { name, time })
            })
            .collect();
        self.aside = aside;
        self.read = Ok(true);
        // The question goes with its snapshot.
        if !self.chosen.as_ref().is_some_and(|c| self.list.contains(c)) {
            self.chosen = None;
        }
    }
}

/// The page exists where there is something to return to: `/` on Btrfs and
/// the package service with its script.
pub(crate) fn available() -> bool {
    static AVAILABLE: OnceLock<bool> = OnceLock::new();
    *AVAILABLE
        .get_or_init(|| std::path::Path::new("/usr/bin/niwoe-rollback").exists() && root_is_btrfs())
}

fn root_is_btrfs() -> bool {
    // SAFETY: statfs writes into a zeroed struct we own; the path is a
    // literal with its end mark.
    unsafe {
        let mut fs = std::mem::zeroed::<libc::statfs>();
        libc::statfs(c"/".as_ptr(), &mut fs) == 0 && fs.f_type == libc::BTRFS_SUPER_MAGIC
    }
}

/// The page opens: read the snapshots, begin with the list.
pub(crate) fn open() {
    update(|v| v.restore.chosen = None);
    client::spawn(client::Task::Snapshots);
}

pub(crate) fn act(action: Action) {
    match action {
        Action::Ask(index) => update(|v| {
            v.restore.chosen = v.restore.list.get(index).cloned();
            v.finished = None;
        }),
        Action::Back => update(|v| v.restore.chosen = None),
        Action::Go => {
            let name = state().lock().ok().and_then(|v| {
                (v.running.is_none() && v.service != Service::Missing && !v.restore.aside)
                    .then(|| v.restore.chosen.as_ref().map(|c| c.name.clone()))?
            });
            if let Some(name) = name {
                update(|v| v.restore.chosen = None);
                super::start(Job::Rollback(name));
            }
        }
    }
}

fn local_time(secs: i64) -> Option<String> {
    let secs: libc::time_t = secs;
    // SAFETY: localtime_r writes into a zeroed tm we own.
    let mut tm = unsafe { std::mem::zeroed::<libc::tm>() };
    if unsafe { libc::localtime_r(&secs, &mut tm) }.is_null() {
        return None;
    }
    Some(format!(
        "{}, {}",
        niwoe_i18n::date(tm.tm_year + 1900, tm.tm_mon as u32 + 1, tm.tm_mday as u32),
        niwoe_sys::local_time::clock(tm.tm_hour as u32, tm.tm_min as u32)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_keeps_order_and_drops_a_question_without_its_snapshot() {
        let mut restore = Restore::default();
        let newer = ("niwoe-20261222-122829-update".to_string(), 1_797_942_509);
        let older = ("niwoe-20261220-100000-remove-1".to_string(), 1_797_760_800);
        restore.take(vec![newer.clone(), older], false);
        assert_eq!(restore.read, Ok(true));
        assert_eq!(restore.list[0].reason(), "Vor einem Update");
        assert_eq!(
            restore.list[1].reason(),
            "Vor dem Entfernen eines Programms"
        );
        restore.chosen = Some(restore.list[1].clone());
        restore.take(vec![newer], true);
        assert_eq!(restore.chosen, None);
        assert!(restore.aside);
    }
}
