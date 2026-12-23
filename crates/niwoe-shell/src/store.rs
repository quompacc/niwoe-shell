//! The store "Programme" in the wide Hub card: discover, installed,
//! updates and the categories, a page per program, install and remove
//! through the package service. See `docs/STAND.md`, "Store".
//!
//! Data: [`scan`] reads xbps on workers; [`programs`] joins it with the
//! catalogue and the Hub's desktop entries when either changes. Jobs run
//! through `crate::updates` (the one client of `niwoe-pkgd`).

#[path = "store/art.rs"]
pub(crate) mod art;
#[path = "store/programs.rs"]
pub(crate) mod programs;
#[path = "store/scan.rs"]
pub(crate) mod scan;

use niwoe_catalog::Category;
use niwoe_i18n::t;
pub(crate) use programs::Program;

/// How long a read of the packages counts as fresh when the store opens
/// again; jobs and update checks read again at once.
pub(crate) const SCAN_MAX_AGE: std::time::Duration = std::time::Duration::from_secs(300);

/// The entries of the store's sidebar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum Section {
    #[default]
    Discover,
    Installed,
    Updates,
    /// Turning Flathub on and off, and what is installed from it.
    Flathub,
    Category(Category),
}

impl Section {
    /// The id of its sidebar entry.
    pub(crate) fn id(self) -> &'static str {
        match self {
            Section::Discover => "store-nav-discover",
            Section::Installed => "store-nav-installed",
            Section::Updates => "store-nav-updates",
            Section::Flathub => "store-nav-flathub",
            Section::Category(c) => match c {
                Category::Internet => "store-nav-internet",
                Category::Office => "store-nav-office",
                Category::Multimedia => "store-nav-multimedia",
                Category::Graphics => "store-nav-graphics",
                Category::Development => "store-nav-development",
                Category::Games => "store-nav-games",
                Category::System => "store-nav-system",
                Category::Accessories => "store-nav-accessories",
            },
        }
    }

    pub(crate) fn symbol(self) -> niwoe_ui::effect::Symbol {
        use niwoe_ui::effect::Symbol;
        match self {
            Section::Discover => Symbol::Compass,
            Section::Installed => Symbol::CheckCircle,
            Section::Updates => Symbol::Refresh,
            Section::Flathub => Symbol::Store,
            Section::Category(c) => match c {
                Category::Internet => Symbol::Globe,
                Category::Office => Symbol::Document,
                Category::Multimedia => Symbol::Play,
                Category::Graphics => Symbol::Brush,
                Category::Development => Symbol::Code,
                Category::Games => Symbol::Gamepad,
                Category::System => Symbol::Sun,
                Category::Accessories => Symbol::Package,
            },
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Section::Discover => t!("Discover"),
            Section::Installed => t!("Installed"),
            Section::Updates => t!("Updates"),
            Section::Flathub => "Flathub",
            Section::Category(c) => c.label(),
        }
    }
}

/// The store's state on the shell.
#[derive(Default)]
pub(crate) struct StoreUi {
    pub(crate) open: bool,
    pub(crate) section: Section,
    /// What is typed into the store's search.
    pub(crate) query: String,
    /// The program whose page is open, by package.
    pub(crate) detail: Option<String>,
    /// The page of a long list.
    pub(crate) page: usize,
    pub(crate) programs: Vec<Program>,
    pub(crate) scan: Option<std::sync::Arc<scan::Scan>>,
    pub(crate) scan_state: scan::ScanState,
    /// The program of Flathub whose page was open and Void's package of it;
    /// kept because a new read of the packages forgets the details.
    pub(crate) void_twin: Option<(String, String)>,
    pub(crate) details: std::collections::HashMap<String, scan::DetailState>,
    /// The programs must be joined again (new scan or new desktop entries).
    pub(crate) stale: bool,
}

impl StoreUi {
    /// Join again if the scan or the Hub's programs changed.
    pub(crate) fn rebuild(&mut self, apps: &[crate::launcher::DesktopApp]) {
        if !std::mem::take(&mut self.stale) {
            return;
        }
        self.programs = self
            .scan
            .as_deref()
            .map(|scan| programs::build(scan, apps))
            .unwrap_or_default();
    }

    /// Takes over what the workers found; true when something changed.
    pub(crate) fn take_news(&mut self) -> bool {
        if !scan::take_changed() {
            return false;
        }
        let (scan, state) = scan::current();
        if scan.as_ref().map(std::sync::Arc::as_ptr)
            != self.scan.as_ref().map(std::sync::Arc::as_ptr)
        {
            if let Some(scan) = &scan {
                art::set_files(&scan.icons);
            }
            self.scan = scan;
            self.stale = true;
        }
        self.scan_state = state;
        self.details = scan::details();
        true
    }

    /// Where Flathub stands (missing until the packages were read).
    pub(crate) fn flathub(&self) -> crate::flathub::Source {
        self.scan
            .as_ref()
            .map_or_else(Default::default, |s| s.flathub.source)
    }

    /// Whether a repository is signed (`xbps-query -L`).
    pub(crate) fn signed(&self, repository: &str) -> bool {
        self.scan.as_ref().is_some_and(|s| {
            s.repositories
                .iter()
                .any(|(url, signed)| url == repository && *signed)
        })
    }
}

/// The items a store page shows, in order; widget ids number them.
pub(crate) struct Listing<'a> {
    pub(crate) items: Vec<&'a Program>,
    /// The matched part of each name while searching.
    pub(crate) matched: Vec<Option<(usize, usize)>>,
    /// The first `featured` items are the tiles of "Empfohlen".
    pub(crate) featured: usize,
}

/// What the page in front lists: the hits while searching, else its
/// section's programs.
pub(crate) fn listing(ui: &StoreUi) -> Listing<'_> {
    let programs = &ui.programs;
    if !ui.query.trim().is_empty() {
        let (items, matched) = programs::search(programs, &ui.query).into_iter().unzip();
        return Listing {
            items,
            matched,
            featured: 0,
        };
    }
    let (items, featured) = match ui.section {
        Section::Discover => {
            let mut items = programs::recommended(programs);
            let featured = items.len();
            items.extend(programs::popular(programs));
            (items, featured)
        }
        Section::Installed => (programs::installed(programs), 0),
        Section::Category(c) => (programs::in_category(programs, c), 0),
        Section::Flathub => {
            let mut items = programs::installed(programs);
            items.retain(|p| p.flathub);
            (items, 0)
        }
        Section::Updates => (Vec::new(), 0),
    };
    Listing {
        matched: vec![None; items.len()],
        items,
        featured,
    }
}

/// The second line of the store's card in the Hub: the updates ready
/// (once the package service was asked), else an invitation.
pub(crate) fn hub_note(updates: &crate::updates::View) -> std::borrow::Cow<'static, str> {
    let ready = match updates.check {
        crate::updates::CheckState::Ready => updates.count(),
        _ => 0,
    };
    match ready {
        0 => t!("Discover new apps").into(),
        1 => t!("1 update ready").into(),
        n => t!("{count} updates ready", count = n).into(),
    }
}

/// The sidebar's last line: where the programs come from.
pub(crate) fn sources_line(repositories: &[(String, bool)], flathub: bool) -> &'static str {
    if repositories.is_empty() {
        return "";
    }
    let all_signed = repositories.iter().all(|(_, signed)| *signed);
    let only_void = repositories
        .iter()
        .all(|(url, _)| niwoe_catalog::is_void(url));
    match (only_void && !flathub, all_signed) {
        (false, true) if flathub => t!("Sources: Void and Flathub, signed"),
        (true, true) => t!("Source: Void repositories, signed"),
        (false, true) => t!("Sources: Void and others, signed"),
        (_, false) => t!("Sources: not all signed"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sources_line_says_whether_everything_is_signed() {
        let void = ("https://repo-de.voidlinux.org/current".to_string(), true);
        let own = ("https://example.org/niwoe/current".to_string(), true);
        let unsigned = ("/srv/repo".to_string(), false);
        assert_eq!(sources_line(&[], false), "");
        assert_eq!(
            sources_line(std::slice::from_ref(&void), false),
            "Quelle: Void-Paketquellen, signiert"
        );
        assert_eq!(
            sources_line(&[void.clone(), own], false),
            "Quellen: Void und weitere, signiert"
        );
        assert_eq!(
            sources_line(&[void.clone(), unsigned], true),
            "Quellen: nicht alle signiert"
        );
        assert_eq!(
            sources_line(&[void], true),
            "Quellen: Void und Flathub, signiert"
        );
    }
}
