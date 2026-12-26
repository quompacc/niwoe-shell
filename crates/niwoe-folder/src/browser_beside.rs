//! What a folder takes over from another that is open beside it.

use std::path::PathBuf;

use super::{Browser, Sort};

impl Browser {
    /// The order chosen elsewhere. Lists with one of their own keep it and
    /// go back to this.
    pub fn set_order(&mut self, sort: Sort, descending: bool) {
        if let Some(before) = self.sort_before.as_mut() {
            *before = (sort, descending);
            return;
        }
        if (self.sort, self.descending) != (sort, descending) {
            (self.sort, self.descending) = (sort, !descending);
            self.set_sort(sort);
        }
    }

    /// Read the folder again after something was put or taken there; what is
    /// new in it gets chosen.
    pub fn show_made(&mut self, made: &[PathBuf]) {
        let here = made.iter().filter(|p| p.parent() == Some(&self.dir));
        let names = here.filter_map(|p| p.file_name());
        let made: Vec<Box<str>> = names.map(|n| n.to_string_lossy().into()).collect();
        match made.is_empty() {
            true => self.reload(),
            false => self.reload_to(made),
        };
    }
}
