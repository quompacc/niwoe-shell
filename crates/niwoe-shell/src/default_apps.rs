//! Default application management — the data layer behind the Settings
//! "Standard-Apps" page.
//!
//! What opens what lives in the XDG `mimeapps.list` files: the user's
//! `~/.config/mimeapps.list` before the session's presets
//! (`/etc/xdg/niwoe-mimeapps.list`, `system/xdg/`) and the system's. They
//! are read and written by `niwoe-mime`.
//!
//! We wrap that with categories (web browser, email, etc.) so the
//! settings page doesn't have to think about individual MIME strings.

/// The most programs offered for one category or type.
pub(crate) const MAX_APPS_PER_CATEGORY: usize = 24;

/// One of the user-facing default-app categories the settings page exposes.
/// Each category is a cluster of related MIME types plus a single
/// "representative" MIME used to query the current default; setting a default
/// stamps the chosen app across every MIME in the cluster so e.g. picking an
/// image viewer applies to `.png`, `.jpg`, `.webp` etc. in one go.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DefaultAppCategory {
    WebBrowser,
    Email,
    FileManager,
    TextEditor,
    ImageViewer,
    VideoPlayer,
    AudioPlayer,
    Archive,
    Pdf,
}

impl DefaultAppCategory {
    pub const ALL: &'static [DefaultAppCategory] = &[
        Self::WebBrowser,
        Self::Email,
        Self::FileManager,
        Self::TextEditor,
        Self::ImageViewer,
        Self::VideoPlayer,
        Self::AudioPlayer,
        Self::Archive,
        Self::Pdf,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::WebBrowser => t!("Web browser"),
            Self::Email => t!("Email"),
            Self::FileManager => t!("File manager"),
            Self::TextEditor => t!("Text editor"),
            Self::ImageViewer => t!("Image viewer"),
            Self::VideoPlayer => t!("Video player"),
            Self::AudioPlayer => t!("Audio player"),
            Self::Pdf => "PDF",
            Self::Archive => t!("Archives"),
        }
    }

    /// The symbol of the category's row.
    pub fn symbol(self) -> niwoe_ui::effect::Symbol {
        use niwoe_ui::effect::Symbol;
        match self {
            Self::WebBrowser => Symbol::Globe,
            Self::Email => Symbol::Mail,
            Self::FileManager => Symbol::Folder,
            Self::TextEditor => Symbol::TextLines,
            Self::ImageViewer => Symbol::Image,
            Self::VideoPlayer => Symbol::Video,
            Self::AudioPlayer => Symbol::Music,
            Self::Pdf => Symbol::Document,
            Self::Archive => Symbol::Archive,
        }
    }

    /// What the store is searched for when a program is missing.
    pub fn store_query(self) -> &'static str {
        match self {
            Self::WebBrowser => t!("browser##search"),
            Self::Email => t!("email##search"),
            Self::FileManager => t!("file manager##search"),
            Self::TextEditor => t!("text editor##search"),
            Self::ImageViewer => t!("image viewer##search"),
            Self::VideoPlayer => t!("video##search"),
            Self::AudioPlayer => t!("music##search"),
            Self::Pdf => "PDF",
            Self::Archive => t!("archive##search"),
        }
    }

    /// The link to the store below the open category.
    pub fn store_link(self) -> &'static str {
        match self {
            Self::WebBrowser => t!("Search the store for browsers ›"),
            Self::Email => t!("Search the store for email apps ›"),
            Self::FileManager => t!("Search the store for file managers ›"),
            Self::TextEditor => t!("Search the store for text editors ›"),
            Self::ImageViewer => t!("Search the store for image viewers ›"),
            Self::VideoPlayer => t!("Search the store for video apps ›"),
            Self::AudioPlayer => t!("Search the store for music apps ›"),
            Self::Pdf => t!("Search the store for PDF apps ›"),
            Self::Archive => t!("Search the store for archive apps ›"),
        }
    }

    /// The single MIME used to query the current default for this category.
    /// (Setting writes to every MIME in `all_mimes`.)
    pub fn representative_mime(self) -> &'static str {
        match self {
            Self::WebBrowser => "x-scheme-handler/https",
            Self::Email => "x-scheme-handler/mailto",
            Self::FileManager => "inode/directory",
            Self::TextEditor => "text/plain",
            Self::ImageViewer => "image/jpeg",
            Self::VideoPlayer => "video/mp4",
            Self::AudioPlayer => "audio/mpeg",
            Self::Pdf => "application/pdf",
            Self::Archive => "application/zip",
        }
    }

    /// Every MIME type stamped when the user picks an app for this category.
    /// Picking an image viewer should cover png/jpeg/gif/webp/etc. in one go;
    /// the user shouldn't have to set each one separately.
    pub fn all_mimes(self) -> &'static [&'static str] {
        match self {
            Self::WebBrowser => &[
                "x-scheme-handler/http",
                "x-scheme-handler/https",
                "x-scheme-handler/about",
                "x-scheme-handler/unknown",
                "text/html",
                "application/xhtml+xml",
            ],
            Self::Email => &["x-scheme-handler/mailto"],
            Self::FileManager => &["inode/directory"],
            Self::TextEditor => &[
                "text/plain",
                "text/markdown",
                "text/x-readme",
                "text/x-log",
                "text/css",
                "text/csv",
                "text/javascript",
                "text/rust",
                "text/x-c++hdr",
                "text/x-c++src",
                "text/x-chdr",
                "text/x-cmake",
                "text/x-csharp",
                "text/x-csrc",
                "text/x-go",
                "text/x-java",
                "text/x-lua",
                "text/x-makefile",
                "text/x-patch",
                "text/x-python",
                "text/x-python3",
                "text/x.gcode",
                "application/json",
                "application/sql",
                "application/toml",
                "application/xml",
                "application/yaml",
                "application/x-perl",
                "application/x-php",
                "application/x-ruby",
                "application/x-shellscript",
                // An empty file, and the names `file` gives, which xdg-open asks.
                "application/x-zerosize",
                "inode/x-empty",
                "application/javascript",
                "text/x-c",
                "text/x-c++",
                "text/x-diff",
                "text/x-perl",
                "text/x-php",
                "text/x-ruby",
                "text/x-script.python",
                "text/x-shellscript",
                "text/xml",
            ],
            Self::ImageViewer => &[
                "image/jpeg",
                "image/png",
                "image/gif",
                "image/webp",
                "image/svg+xml",
                "image/bmp",
                "image/tiff",
                "image/heif",
                "image/heic",
                "image/avif",
                "image/jxl",
            ],
            Self::VideoPlayer => &[
                "video/mp4",
                "video/x-matroska",
                "video/webm",
                "video/quicktime",
                "video/x-msvideo",
                "video/mpeg",
                "video/ogg",
                "video/vnd.avi",
                "video/x-ms-wmv",
                "video/x-flv",
                "video/mp2t",
                "video/3gpp",
                "video/x-theora+ogg",
            ],
            Self::AudioPlayer => &[
                "audio/mpeg",
                "audio/flac",
                "audio/ogg",
                "audio/wav",
                "audio/x-wav",
                "audio/aac",
                "audio/mp4",
                "audio/x-vorbis+ogg",
                "audio/opus",
                "audio/vnd.wave",
                "audio/x-ms-wma",
                "audio/x-aiff",
                "audio/x-ape",
                "audio/x-wavpack",
                "audio/x-matroska",
                "audio/ac3",
            ],
            Self::Pdf => &["application/pdf"],
            Self::Archive => &[
                "application/zip",
                "application/x-tar",
                "application/x-rar",
                "application/vnd.rar",
                "application/x-7z-compressed",
                "application/gzip",
                "application/x-bzip2",
                "application/x-xz",
            ],
        }
    }

    /// Heuristic ranking of known-good apps per category, by preference.
    /// First installed match wins when sensible-defaults runs.
    pub fn preferred_desktop_ids(self) -> &'static [&'static str] {
        match self {
            Self::WebBrowser => &[
                "firefox.desktop",
                "org.mozilla.firefox.desktop",
                "firefox-esr.desktop",
                "chromium.desktop",
                "google-chrome.desktop",
                "brave-browser.desktop",
                "vivaldi-stable.desktop",
                "org.gnome.Epiphany.desktop",
                "org.kde.falkon.desktop",
            ],
            Self::Email => &[
                "org.niwoe.Mail.desktop",
                "thunderbird.desktop",
                "org.mozilla.Thunderbird.desktop",
                "org.kde.kmail2.desktop",
                "org.gnome.Geary.desktop",
                "evolution.desktop",
            ],
            Self::FileManager => &[
                "org.niwoe.Files.desktop",
                "org.gnome.Nautilus.desktop",
                "org.kde.dolphin.desktop",
                "thunar.desktop",
                "pcmanfm.desktop",
                "nemo.desktop",
            ],
            Self::TextEditor => &[
                "org.niwoe.Preview.desktop",
                "featherpad.desktop",
                "org.gnome.TextEditor.desktop",
                "org.gnome.gedit.desktop",
                "code.desktop",
                "code-oss.desktop",
                "org.kde.kate.desktop",
                "org.kde.kwrite.desktop",
                "mousepad.desktop",
                "xed.desktop",
            ],
            Self::ImageViewer => &[
                "org.niwoe.Preview.desktop",
                "org.gnome.Loupe.desktop",
                "org.gnome.eog.desktop",
                "org.kde.gwenview.desktop",
                "feh.desktop",
                "qimgv.desktop",
            ],
            Self::VideoPlayer => &[
                "org.niwoe.Player.desktop",
                "mpv.desktop",
                "io.mpv.Mpv.desktop",
                "org.videolan.VLC.desktop",
                "vlc.desktop",
                "org.gnome.Totem.desktop",
                "org.kde.haruna.desktop",
                "org.kde.dragonplayer.desktop",
            ],
            Self::AudioPlayer => &[
                "io.bassi.Amberol.desktop",
                "org.gnome.Rhythmbox3.desktop",
                "rhythmbox.desktop",
                "org.kde.elisa.desktop",
                "audacious.desktop",
                "org.videolan.VLC.desktop",
                "vlc.desktop",
                "org.niwoe.Player.desktop",
                "mpv.desktop",
            ],
            Self::Pdf => &[
                "org.niwoe.Preview.desktop",
                "org.gnome.Papers.desktop",
                "org.gnome.Evince.desktop",
                "org.kde.okular.desktop",
                "xreader.desktop",
                "qpdfview.desktop",
                "atril.desktop",
            ],
            Self::Archive => &[
                "org.gnome.FileRoller.desktop",
                "file-roller.desktop",
                "org.kde.ark.desktop",
                "xarchiver.desktop",
            ],
        }
    }
}

/// Pick a file-manager command line for `inode/directory`. Probes a
/// curated list of known managers in `/usr/bin`; falls back to `gio open`
/// (which honours mimeapps.list via GIO). Returns `(program, args)` ready
/// for `ShellCommand::LaunchApp`; the path argument is the user's home
/// directory.
pub fn pick_file_manager() -> (String, Vec<String>) {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/".to_string());
    pick_file_manager_at(home)
}

/// Like [`pick_file_manager`], opening `dir`.
pub fn pick_file_manager_at(dir: String) -> (String, Vec<String>) {
    let home = dir;
    // Distribution packages live in /usr/bin; /usr/local/bin covers local builds.
    let bindirs = ["/usr/local/bin", "/usr/bin"];
    // Ours leads. No KDE/Dolphin — that pulls the whole KIO stack.
    for fm in [
        "niwoe-files",
        "nemo",
        "nautilus",
        "thunar",
        "pcmanfm",
        "caja",
    ] {
        if bindirs
            .iter()
            .any(|dir| std::path::Path::new(dir).join(fm).exists())
        {
            return (fm.to_string(), vec![home]);
        }
    }
    ("gio".to_string(), vec!["open".to_string(), home])
}

/// The installed program for `category`: the user's default from
/// `mimeapps.list` when it is in `apps`, else the first installed one of
/// [`DefaultAppCategory::preferred_desktop_ids`].
pub(crate) fn installed_default(
    category: DefaultAppCategory,
    apps: &[niwoe_app_catalog::DesktopApp],
) -> Option<&niwoe_app_catalog::DesktopApp> {
    pick_installed(
        query_default(category.representative_mime()).as_deref(),
        category,
        apps,
    )
}

fn pick_installed<'a>(
    chosen: Option<&str>,
    category: DefaultAppCategory,
    apps: &'a [niwoe_app_catalog::DesktopApp],
) -> Option<&'a niwoe_app_catalog::DesktopApp> {
    let by_id = |id: &str| apps.iter().find(|app| app.desktop_id == id);
    chosen.and_then(by_id).or_else(|| {
        category
            .preferred_desktop_ids()
            .iter()
            .find_map(|id| by_id(id))
    })
}

/// The default application for `mime`, from the `mimeapps.list` files.
pub fn query_default(mime: &str) -> Option<String> {
    niwoe_mime::Associations::load(&xdg_dirs())
        .listed_default(mime, |_| true)
        .map(|(id, _)| id)
}

/// The XDG folders as programs the shell starts see them
/// (`XDG_CURRENT_DESKTOP=NIWOE:niri`, `session_env`): the session's
/// `niwoe-mimeapps.list` counts here too, also when the shell itself was
/// started before niri had the session's environment (first login).
pub(crate) fn xdg_dirs() -> niwoe_mime::XdgDirs {
    niwoe_mime::XdgDirs::from_env().with_desktop(SESSION_DESKTOP)
}

/// The desktop name programs started by the shell see.
pub(crate) const SESSION_DESKTOP: &str = "niwoe";

mod page;
use niwoe_i18n::t;
pub(crate) use page::{PageState, Subject};
pub(crate) mod refresh;
mod snapshot;
pub(crate) use snapshot::{Assignment, Snapshot};
#[cfg(test)]
pub(crate) use snapshot::{Origin, TypeEntry};
#[cfg(test)]
pub(crate) mod fixture;
#[cfg(test)]
pub(crate) use snapshot::Program;
#[cfg(test)]
mod tests;
