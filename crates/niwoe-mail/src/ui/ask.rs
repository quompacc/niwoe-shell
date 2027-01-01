//! What the window's state wants from the services and other programs.

use std::path::PathBuf;
use std::process::Command;

use niwoe_client::clip::copy_text;
use niwoe_client::program::Program;
use niwoe_client::start::in_thread;
use niwoe_i18n::t;
use niwoe_mail::cal::place;
use niwoe_mail::post::Goal;
use niwoe_mime::user_dirs;
use smithay_client_toolkit::reexports::calloop::channel::Sender;

use super::mails::Want;
use super::{Got, Ui};

impl Ui {
    /// Pass on what the lists and the open mail need.
    pub(super) fn ask(&mut self) {
        let wants = self.app.wants();
        for want in wants {
            if let Want::Open(address) = want {
                let mut command = Command::new("xdg-open");
                command.arg(address);
                self.launch(command);
                continue;
            }
            if let Want::Copy(text) = want {
                copy_text(&self.wl, self.serial, &text);
                continue;
            }
            if let Want::Start(path) = want {
                for command in niwoe_client::launch::opening(&[path]) {
                    self.launch(command);
                }
                continue;
            }
            if let Want::Accounts | Want::Staff = want {
                if let Err(e) = self.app.accounts.save() {
                    tracing::warn!("mail.toml: {e}");
                }
                if want == Want::Staff {
                    self.staff();
                }
                continue;
            }
            if let Want::FindPlace(id, kind) = want {
                let all = &self.app.accounts.all;
                if let Some(account) = all.iter().find(|a| a.id == id).cloned() {
                    let got = self.got.clone();
                    in_thread("find a server", move || {
                        let _ = got.send(Got::PlaceOf(id, kind, place::find(&account, kind)));
                    });
                }
                continue;
            }
            let Some(post) = &self.post else { continue };
            match want {
                Want::List(scope, count) => post.list(scope, count),
                Want::Older(scope) => post.older(scope),
                Want::Find(query, also, count) => post.find(query, also, count),
                Want::Further(query) => post.find_further(query),
                Want::Read(id) => post.read(id),
                Want::Pictures(id) => post.read_with_pictures(id),
                Want::Change(id, change) => post.change(id, change),
                Want::Save(letter) => post.save(letter),
                Want::OpenLetter(id) => post.open_letter(id),
                Want::DropLetter(id) => post.drop_letter(id),
                Want::Answer(mail, how, id, own) => post.answer(mail, how, id, own),
                Want::Send(letter, from) => post.send(letter, from),
                Want::Detach(letter, file) => post.detach(letter, file),
                Want::Attach(letter) => {
                    let file = || niwoe_client::choose::file(t!("Attach a file"), None);
                    choose(self.got.clone(), file, move |file| Got::File(letter, file));
                }
                Want::Days(from, to) => post.days(from, to),
                Want::ShowCalendar(id, shown) => post.show_calendar(id, shown),
                Want::People => post.people(),
                Want::DatesAgain => post.dates_again(),
                Want::Write(number, job) => post.write_date(number, job),
                Want::Show(mail, part) => post.take(mail, part, Goal::Show),
                Want::Keep(mail, part, name) => {
                    let got = self.got.clone();
                    let place = move || {
                        let dir = user_dirs::folder("XDG_DOWNLOAD_DIR", "Downloads");
                        niwoe_client::choose::place(t!("Save the attachment"), &dir, &name)
                    };
                    choose(got, place, move |path| Got::Place(mail, part, path));
                }
                Want::Open(_) | Want::Start(_) | Want::Copy(_) => {}
                Want::Accounts | Want::Staff | Want::FindPlace(..) => {}
            }
        }
    }
}

/// The user is asked for a path; the dialog blocks its thread.
fn choose(
    got: Sender<Got>,
    ask: impl FnOnce() -> std::io::Result<Option<PathBuf>> + Send + 'static,
    answer: impl FnOnce(PathBuf) -> Got + Send + 'static,
) {
    in_thread("choose", move || match ask() {
        Ok(Some(path)) => drop(got.send(answer(path))),
        Ok(None) => {}
        Err(e) => {
            tracing::warn!("file dialog: {e}");
            let _ = got.send(Got::NoDialog);
        }
    });
}
