//! The window side of "Öffnen mit": asking the worker for the programs,
//! taking them in, the app's new choices, installing, the store, and
//! "Immer verwenden" when the dialog closes.

use super::dialog::Action;
use super::window::Window;
use super::Ui;
use crate::files::choices::Choices;
use crate::files::install::Step;
use crate::files::worker::Job;
use crate::portal::Answer;
use niwoe_i18n::t;

/// A program's icon in `window`, in physical pixels.
fn app_icon_size(window: &Window) -> u32 {
    let size = niwoe_tokens::Hub::DEFAULT.app_icon_size as u32;
    window.dialog.scale.len(size)
}

impl Ui {
    /// Ask the worker for the places and the asking program.
    pub(super) fn ask_setup(&self, window: &Window) {
        if let Some(worker) = self.worker.as_ref() {
            worker.send(Job::Setup {
                window: window.id,
                app_id: window.app_id.clone(),
                theme: self.icons.theme(),
                size: app_icon_size(window),
            });
        }
    }

    /// Window `id` is on an output of another scale.
    pub(super) fn rescaled(&mut self, id: u32) {
        let Some(i) = self.windows.iter().position(|w| w.id == id) else {
            return;
        };
        if self.windows[i].rescale() {
            let w = &self.windows[i];
            self.ask_setup(w);
            if w.dialog.chooser.is_some() {
                self.ask_apps(w);
            } else if let Some(worker) = self.worker.as_ref() {
                let d = niwoe_tokens::FileDialog::DEFAULT;
                for size in [d.pill_icon, d.list_icon, d.grid_icon] {
                    let all = w.dialog.browser.entries.iter().map(|e| e.icon());
                    self.icons.want(worker, all, w.dialog.scale.len(size));
                }
            }
        }
        self.draw_dirty();
    }

    /// Ask the worker what to offer in `window`.
    pub(super) fn ask_apps(&self, window: &Window) {
        let (Some(c), Some(worker)) = (window.dialog.chooser.as_deref(), self.worker.as_ref())
        else {
            return;
        };
        worker.send(Job::Apps {
            window: window.id,
            mime: c.mime.clone(),
            sent: c.sent.clone(),
            theme: self.icons.theme(),
            size: app_icon_size(window),
        });
    }

    pub(super) fn apps_done(&mut self, id: u32, choices: Choices) {
        let Some(w) = self.windows.iter_mut().find(|w| w.id == id) else {
            return;
        };
        let Some(c) = w.dialog.chooser.as_deref_mut() else {
            return;
        };
        let installed = c
            .installing
            .as_ref()
            .filter(|x| x.done)
            .map(|x| x.package.clone());
        tracing::info!(
            id,
            mime = %choices.mime,
            recommended = choices.recommended.len(),
            others = choices.others.len(),
            store = choices.store.len(),
            "programs offered"
        );
        let mime: std::sync::Arc<str> = std::sync::Arc::from(choices.mime.as_str());
        c.set_data(choices);
        if let Some(worker) = self.worker.as_ref() {
            let size = w
                .dialog
                .scale
                .len(niwoe_tokens::FileDialog::DEFAULT.list_icon);
            self.icons.want(worker, std::iter::once(&*mime), size);
        }
        w.dialog.relayout();
        w.dirty = true;
        // "Nach der Installation öffnet die Datei von selbst."
        if let Some(package) = installed {
            let answer = w.dialog.chooser.as_deref().and_then(|c| {
                c.data.as_ref().filter(|d| d.any())?;
                c.answer()
            });
            match answer {
                Some(answer) => {
                    tracing::info!(id, package, "installed program opens the file");
                    self.finish(id, answer);
                    return;
                }
                None => {
                    if let Some(x) = w
                        .dialog
                        .chooser
                        .as_deref_mut()
                        .and_then(|c| c.installing.as_mut())
                    {
                        let error = t!("The app does not open this type.");
                        x.set(1.0, true, Some(error.into()));
                    }
                }
            }
        }
        self.draw_dirty();
    }

    pub(super) fn install_step(&mut self, id: u32, step: Step) {
        let Some(w) = self.windows.iter_mut().find(|w| w.id == id) else {
            return;
        };
        let Some(x) = w
            .dialog
            .chooser
            .as_deref_mut()
            .and_then(|c| c.installing.as_mut())
        else {
            return;
        };
        let again = match step {
            Step::Progress(f) => {
                x.set(f, false, None);
                false
            }
            Step::Done { ok: true, .. } => {
                tracing::info!(id, package = %x.package, "installed");
                x.set(1.0, true, None);
                true
            }
            Step::Done { ok: false, detail } => {
                tracing::info!(id, package = %x.package, %detail, "not installed");
                let error = if detail.is_empty() {
                    t!("Not installed.").into()
                } else {
                    detail
                };
                x.set(x.fraction, false, Some(error));
                false
            }
        };
        w.dirty = true;
        if again {
            let i = self.windows.iter().position(|w| w.id == id);
            if let Some(i) = i {
                self.ask_apps(&self.windows[i]);
            }
        }
        self.draw_dirty();
    }

    /// The app sent other programs (`UpdateChoices`).
    pub(super) fn update_choices(&mut self, handle: &str, choices: Vec<String>) {
        let Some(i) = self.windows.iter().position(|w| w.handle == handle) else {
            return;
        };
        tracing::info!(handle, n = choices.len(), "choices updated");
        if let Some(c) = self.windows[i].dialog.chooser.as_deref_mut() {
            c.sent = choices;
        }
        self.ask_apps(&self.windows[i]);
    }

    pub(super) fn chooser_action(&mut self, id: u32, action: Action) {
        let Some(worker) = self.worker.as_ref() else {
            return;
        };
        match action {
            Action::Install(package) => {
                tracing::info!(id, package, "install from Open with");
                worker.send(Job::Install {
                    window: id,
                    package,
                });
            }
            Action::Store(command) => worker.send(Job::Store(command)),
            _ => return,
        }
        self.with_window(Some(id), |w, _, _| w.dirty = true);
        self.draw_dirty();
    }

    /// "Immer für … verwenden": the user's mimeapps.list (for programs
    /// that open files themselves); the portal's memory is set by the
    /// D-Bus side before it answers.
    pub(super) fn chosen_app(&self, window: &Window, answer: &Answer) {
        let (Answer::App { choice, always }, Some(worker)) = (answer, self.worker.as_ref()) else {
            return;
        };
        tracing::info!(
            id = window.id,
            choice,
            always = always.is_some(),
            "program chosen"
        );
        if let Some(mime) = always {
            worker.send(Job::Always {
                mime: mime.clone(),
                id: choice.clone(),
            });
        }
    }
}
