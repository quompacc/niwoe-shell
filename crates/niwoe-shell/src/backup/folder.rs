//! Choosing a folder in the desktop's own dialog (the portal's file
//! chooser). It runs on a thread; the page comes back when it is done.

use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Purpose {
    Place { existing: bool },
    LeaveOut,
}

static OPEN: AtomicBool = AtomicBool::new(false);

pub(crate) fn pick(purpose: Purpose, title: &'static str) {
    if OPEN.swap(true, Ordering::AcqRel) {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("backup-folder".into())
        .spawn(move || {
            match niwoe_client::dialog::folder(title, None, None) {
                Ok(Some(folder)) => match purpose {
                    Purpose::Place { existing } => super::action::chosen(&folder, existing),
                    Purpose::LeaveOut => super::action::leave_out(&folder),
                },
                Ok(None) => {}
                Err(error) => {
                    tracing::warn!("folder dialog: {error}");
                    super::update(|v| {
                        v.note = Some(super::Note::Failed(niwoe_backup::Failure::Other));
                    });
                }
            }
            OPEN.store(false, Ordering::Release);
            super::REOPEN.store(true, Ordering::Release);
            crate::wake::wake();
        });
    if spawned.is_err() {
        OPEN.store(false, Ordering::Release);
    }
}
