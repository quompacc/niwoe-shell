//! Office files in the window: a text is set as a page of Markdown is, a
//! table has a view of its own (`book.rs`). Both are only looked at.

use std::path::PathBuf;

use crate::app::{App, Kind, State};
use crate::office::{Opened, What};

/// A picture of the document, and the size it has there.
pub struct Wanted {
    pub path: PathBuf,
    pub name: String,
    pub size: Option<(f32, f32)>,
}

impl App {
    pub fn opened_office(&mut self, opened: Result<Opened, String>) {
        let opened = match opened {
            Ok(opened) => opened,
            Err(e) if self.ready() => {
                self.told = Some(e);
                return;
            }
            Err(e) => {
                self.state = State::Failed(e);
                return;
            }
        };
        let (down, old) = (self.page_scroll, self.book.take());
        self.forget();
        self.page = None;
        self.pictures.clear();
        self.stamp = opened.stamp;
        self.kind = Kind::Office;
        self.state = State::Ready;
        match opened.what {
            What::Paper(paper) => {
                self.paper = Some(paper);
                self.shown = true;
            }
            What::Book(mut book) => {
                if book.cut {
                    self.told = Some(niwoe_i18n::t!("Only the beginning is shown.").into());
                }
                // Read again: the same sheet and place stay in sight.
                if let Some(old) = old {
                    book.at = old.at.min(book.sheets.len().saturating_sub(1));
                    let place = old.sheet().map(|s| s.scroll);
                    if let (Some(sheet), Some(place)) = (book.sheet_mut(), place) {
                        sheet.scroll = place;
                    }
                }
                self.book = Some(book);
                self.shown = false;
            }
        }
        self.sync();
        self.page_scroll = down.min(self.depth());
        self.look_up();
    }

    /// The document's own picture of this name.
    pub fn wanted_picture(&self, name: &str) -> Option<Wanted> {
        let paper = self.paper.as_ref()?;
        Some(Wanted {
            path: self.path.clone()?,
            name: name.to_owned(),
            size: paper.sizes.get(name).copied(),
        })
    }
}
