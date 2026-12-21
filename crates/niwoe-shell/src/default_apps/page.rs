//! The state of the page "Standard-Apps" in the shell: the snapshot, what
//! is open, the sub page and the pages of its lists.
use super::{refresh::UiState, Assignment, DefaultAppCategory, Snapshot};

/// What can be opened to choose a program: a category of the overview or
/// a single type of the sub page (an index into [`Snapshot::types`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Subject {
    Group(DefaultAppCategory),
    Type(usize),
}

impl Subject {
    /// The types a choice for this subject is written for.
    pub(crate) fn mimes(self) -> &'static [&'static str] {
        match self {
            Self::Group(category) => category.all_mimes(),
            Self::Type(index) => super::snapshot::all_types()
                .nth(index)
                .map(|(category, mime)| {
                    let all = category.all_mimes();
                    let at = all.iter().position(|m| *m == mime).unwrap_or(0);
                    &all[at..=at]
                })
                .unwrap_or(&[]),
        }
    }

    /// The category it belongs to (for the store link).
    pub(crate) fn category(self) -> Option<DefaultAppCategory> {
        match self {
            Self::Group(category) => Some(category),
            Self::Type(index) => super::snapshot::all_types()
                .nth(index)
                .map(|(category, _)| category),
        }
    }
}

#[derive(Default)]
pub(crate) struct PageState {
    pub(crate) snapshot: Option<Snapshot>,
    /// The category or type whose programs are shown.
    pub(crate) open: Option<Subject>,
    /// The sub page "Alle Dateitypen einzeln".
    pub(crate) types: bool,
    /// Page of the sub page's list.
    pub(crate) page: usize,
    /// Page of the open subject's programs.
    pub(crate) choice_page: usize,
    pub(crate) status: UiState,
}

impl PageState {
    pub(crate) fn assignment(&self, subject: Subject) -> Option<&Assignment> {
        let snapshot = self.snapshot.as_ref()?;
        match subject {
            Subject::Group(category) => snapshot.group(category),
            Subject::Type(index) => snapshot.types.get(index).map(|t| &t.assignment),
        }
    }

    /// Opens `subject`, or closes it when it is open.
    pub(crate) fn toggle(&mut self, subject: Subject) {
        self.open = (self.open != Some(subject)).then_some(subject);
        self.choice_page = 0;
    }

    /// Esc and "Zurück": first the open subject, then the sub page. False
    /// when nothing was open.
    pub(crate) fn close_one(&mut self) -> bool {
        self.choice_page = 0;
        if self.open.take().is_some() {
            return true;
        }
        if self.types {
            self.types = false;
            self.page = 0;
            return true;
        }
        false
    }

    /// Back to the overview at rest (another page was chosen).
    pub(crate) fn reset_view(&mut self) {
        self.open = None;
        self.types = false;
        self.page = 0;
        self.choice_page = 0;
    }

    /// Whether Esc has something to close on the page.
    pub(crate) fn has_open(&self) -> bool {
        self.open.is_some() || self.types
    }
}
