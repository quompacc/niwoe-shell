// The store "Programme" in its window: open and leave it, its
// sidebar, search and pages, and its actions through the package service.
// Included into `state.rs`.

impl NiwoeShell {
    /// Opens the store at `section` (from the Hub, its search or the
    /// sidebar); reads the packages unless a recent read is fresh.
    pub(crate) fn open_store(&mut self, qh: &QueueHandle<Self>, section: crate::store::Section) {
        self.page.store.reset_focus();
        self.store.go(section, String::new(), None);
        if !self.page.store.is_open() {
            self.store.way.begin();
        }
        crate::store::scan::request(false, crate::store::SCAN_MAX_AGE);
        // The first visit asks the package service for updates; later ones
        // show what it reported (the bar's dot keeps it current).
        crate::updates::open();
        self.settings.updates = crate::updates::view();
        self.refresh_store();
        self.show_page(qh, Area::Store);
    }

    /// Opens the store with a search (the Hub's search, the settings page
    /// "Standard-Apps" for a missing program).
    pub(crate) fn open_store_search(&mut self, qh: &QueueHandle<Self>, query: String) {
        self.open_store(qh, crate::store::Section::Discover);
        self.store.go(crate::store::Section::Discover, query, None);
        self.draw_store(qh, RepaintReason::Pointer);
    }

    /// Opens a program's page in the store.
    pub(crate) fn open_store_program(&mut self, qh: &QueueHandle<Self>, package: &str) {
        if !self.page.store.is_open() {
            self.open_store(qh, crate::store::Section::Discover);
        }
        self.ask_store_detail(package);
        let (section, query) = (self.store.section, self.store.query.clone());
        self.store.go(section, query, Some(package.to_string()));
        self.page.store.reset_focus();
        self.refresh_store();
        self.draw_store(qh, RepaintReason::Pointer);
    }

    /// Takes over what the store's workers found and joins the programs
    /// again when needed.
    fn refresh_store(&mut self) {
        self.store.take_news();
        self.follow_to_package();
    }

    /// The worker news for the store: a new read of the packages, a
    /// program's details, the end of a job. Redraws when the store shows.
    pub(crate) fn poll_store(&mut self, qh: &QueueHandle<Self>) {
        if self.store.take_news() {
            self.follow_to_package();
            self.request_store_detail();
            if self.page.store.is_open() {
                self.draw_store(qh, RepaintReason::Ipc);
            }
            if self.hub_visible() && self.hub_listing() {
                self.draw_launcher(qh, RepaintReason::Ipc);
            }
        }
    }

    /// The open program's details, once per read of the packages.
    fn request_store_detail(&self) {
        let Some(package) = self.store.detail.as_deref() else {
            return;
        };
        if self.store.details.contains_key(package)
            || self.store.scan_state == crate::store::scan::ScanState::Loading
        {
            return;
        }
        self.ask_store_detail(package);
    }

    fn ask_store_detail(&self, package: &str) {
        let program = crate::store::programs::find(&self.store.programs, package);
        let installed = program.is_some_and(crate::store::Program::is_installed);
        let flathub = program.is_some_and(|p| p.flathub);
        crate::store::scan::request_detail(package, installed, flathub);
    }

    /// Arch's package of the same program as Flathub's `id`.
    fn package_of(&self, id: &str) -> Option<String> {
        match self.store.details.get(id)? {
            crate::store::scan::DetailState::Ready(d) => d.flathub.as_ref()?.package.clone(),
            _ => None,
        }
    }

    /// Joins the programs again. Once Arch's package is installed from the
    /// page of Flathub's, that one is gone: its page becomes Arch's.
    fn follow_to_package(&mut self) {
        self.store.rebuild(&self.launcher.state.apps);
        let Some(id) = self.store.detail.clone() else {
            return;
        };
        let found = |p: &str| crate::store::programs::find(&self.store.programs, p).is_some();
        if found(&id) {
            if let Some(package) = self.package_of(&id) {
                self.store.package_twin = Some((id, package));
            }
        } else if let Some((_, package)) = self
            .store
            .package_twin
            .as_ref()
            .filter(|(flathub, package)| *flathub == id && found(package))
        {
            self.store.detail = Some(package.clone());
        }
    }

    /// Installs or removes the program of the open page. One from Flathub
    /// is only installed once its page says what it may access.
    fn change_program(&self, package: &str, install: bool) {
        use crate::flathub::Task;
        let flathub = crate::store::programs::find(&self.store.programs, package)
            .is_some_and(|p| p.flathub);
        let said = matches!(self.store.details.get(package),
            Some(crate::store::scan::DetailState::Ready(d))
                if d.flathub.as_ref().is_some_and(|f| f.permissions.is_some()));
        match (flathub, install) {
            (true, true) if said => {
                crate::updates::run_flathub(Task::Install(package.to_string()));
            }
            (true, true) => {}
            (true, false) => {
                crate::updates::run_flathub(Task::Remove(package.to_string()));
            }
            (false, true) => {
                crate::updates::install_package(package);
            }
            (false, false) => {
                crate::updates::remove_package(package);
            }
        }
    }

    /// The package service finished a run: what is installed changed.
    pub(crate) fn store_job_ended(&mut self) {
        crate::store::scan::request(true, crate::store::SCAN_MAX_AGE);
        // A new program brings its desktop entry, a removed one takes it.
        self.request_launcher_apps_refresh();
    }

    pub(crate) fn store_state(&self) -> crate::store_view::StoreState<'_> {
        crate::store_view::StoreState {
            window: self.page.store.buttons(),
            ui: &self.store,
            updates: &self.settings.updates,
            icons: &self.icon_cache,
            glass_border: crate::ui::tokens::glass_border_from_config(&self.theme),
        }
    }

    /// The program the n-th item of the shown list stands for.
    fn store_item(&self, index: usize) -> Option<String> {
        crate::store::listing(&self.store)
            .items
            .get(index)
            .map(|program| program.package.clone())
    }

    pub(crate) fn dispatch_store_action(
        &mut self,
        qh: &QueueHandle<Self>,
        action: crate::store_view::ids::StoreAction,
    ) {
        use crate::store_view::ids::StoreAction;
        let detail = self.store.detail.clone();
        match action {
            StoreAction::Open(index) => {
                if let Some(package) = self.store_item(index) {
                    self.open_store_program(qh, &package);
                }
                return;
            }
            StoreAction::Similar(index) => {
                let package = detail.and_then(|d| {
                    let programs = &self.store.programs;
                    let program = crate::store::programs::find(programs, &d)?;
                    crate::store::programs::similar(programs, program)
                        .get(index)
                        .map(|p| p.package.clone())
                });
                if let Some(package) = package {
                    self.open_store_program(qh, &package);
                }
                return;
            }
            StoreAction::Act(index) => {
                if let Some(package) = self.store_item(index) {
                    let flathub = crate::store::programs::find(&self.store.programs, &package)
                        .is_some_and(|p| p.flathub);
                    if flathub {
                        self.open_store_program(qh, &package);
                        return;
                    }
                    self.change_program(&package, true);
                }
            }
            StoreAction::Install => {
                if let Some(package) = detail {
                    self.change_program(&package, true);
                }
            }
            StoreAction::InstallPackage => {
                if let Some(package) = detail.and_then(|id| self.package_of(&id)) {
                    crate::updates::install_package(&package);
                }
            }
            StoreAction::Remove => {
                if let Some(package) = detail {
                    self.change_program(&package, false);
                }
            }
            StoreAction::Flathub { on } => {
                use crate::flathub::Task;
                crate::updates::run_flathub(if on { Task::TurnOn } else { Task::TurnOff });
            }
            StoreAction::Cancel => crate::updates::cancel(),
            StoreAction::Launch => {
                let app = detail
                    .and_then(|p| crate::store::programs::find(&self.store.programs, &p)?.app.clone())
                    .and_then(|id| {
                        self.launcher
                            .state
                            .apps
                            .iter()
                            .find(|app| crate::hub_state::app_identity(app) == id)
                            .cloned()
                    });
                if let Some(app) = app {
                    crate::launcher::LauncherState::launch_desktop_app(app);
                }
                return;
            }
            StoreAction::Homepage => {
                let homepage = detail.and_then(|package| {
                    let program = crate::store::programs::find(&self.store.programs, &package)?;
                    let known = match self.store.details.get(&package) {
                        Some(crate::store::scan::DetailState::Ready(d)) => Some(d),
                        _ => None,
                    };
                    crate::store_view::homepage(program, known).map(str::to_string)
                });
                if let Some(url) = homepage {
                    let mut cmd = std::process::Command::new("xdg-open");
                    cmd.arg(url);
                    crate::spawn::detached_logged(cmd, "xdg-open");
                }
                return;
            }
            StoreAction::Step { forward } => return self.step_store(qh, forward),
            StoreAction::Home => return self.open_store(qh, crate::store::Section::Discover),
            StoreAction::Section => {
                let section = self.store_state().section();
                return self.open_store(qh, section);
            }
            StoreAction::Page { forward } => {
                let page = &mut self.store.page;
                *page = if forward { *page + 1 } else { page.saturating_sub(1) };
            }
        }
        // A job just started shows "Warte auf Freigabe" at once.
        self.settings.updates = crate::updates::view();
        self.draw_store(qh, RepaintReason::Pointer);
    }

    /// Back to what the store showed before, or forward again.
    pub(crate) fn step_store(&mut self, qh: &QueueHandle<Self>, forward: bool) {
        if !self.store.step(forward) {
            return;
        }
        self.page.store.reset_focus();
        self.refresh_store();
        self.request_store_detail();
        self.draw_store(qh, RepaintReason::Pointer);
    }

    /// Keys of the store's search and Esc: a program's page first, then
    /// the query.
    pub(crate) fn store_search_key(&mut self, qh: &QueueHandle<Self>, keysym: smithay_client_toolkit::seat::keyboard::Keysym) {
        use smithay_client_toolkit::seat::keyboard::Keysym;
        let store = &mut self.store;
        if keysym == Keysym::Escape {
            if store.detail.is_some() {
                // To the list it was opened from.
                if !store.step(false) {
                    store.detail = None;
                }
            } else if store.query.is_empty() {
                return;
            } else {
                store.query.clear();
                store.page = 0;
            }
        } else if keysym == Keysym::BackSpace {
            if store.query.pop().is_none() {
                return;
            }
            store.detail = None;
            store.page = 0;
        } else if let Some(ch) = keysym.key_char().filter(|c| !c.is_control()) {
            let query = format!("{}{ch}", store.query);
            // One step back for a whole search, not one for each letter.
            if store.query.is_empty() || store.detail.is_some() {
                store.go(store.section, query, None);
            } else {
                (store.query, store.page) = (query, 0);
            }
        } else {
            return;
        }
        self.page.store.nav = Default::default();
        self.draw_store(qh, RepaintReason::Keyboard);
    }
}
