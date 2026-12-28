//! What a folder is for: the user's own folders (Musik, Dokumente …) are
//! told apart by where they lie, as `~/.config/user-dirs.dirs` says, so
//! they are known in every language and wherever they were moved.

use std::path::{Path, PathBuf};

use super::places::user_dir;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Theme {
    Desktop,
    Documents,
    Downloads,
    Music,
    Pictures,
    Videos,
    Templates,
    Public,
    Projects,
}

impl Theme {
    /// The folder's name in the icon theme.
    pub fn icon(self) -> &'static str {
        match self {
            Theme::Desktop => "user-desktop",
            Theme::Documents => "folder-documents",
            Theme::Downloads => "folder-download",
            Theme::Music => "folder-music",
            Theme::Pictures => "folder-pictures",
            Theme::Videos => "folder-videos",
            Theme::Templates => "folder-templates",
            Theme::Public => "folder-publicshare",
            Theme::Projects => "folder-projects",
        }
    }
}

/// The key in `user-dirs.dirs` and the names used without that file.
const ALL: [(Theme, &str, [&str; 2]); 9] = [
    (
        Theme::Desktop,
        "XDG_DESKTOP_DIR",
        ["Schreibtisch", "Desktop"],
    ),
    (
        Theme::Documents,
        "XDG_DOCUMENTS_DIR",
        ["Dokumente", "Documents"],
    ),
    (
        Theme::Downloads,
        "XDG_DOWNLOAD_DIR",
        ["Downloads", "Downloads"],
    ),
    (Theme::Music, "XDG_MUSIC_DIR", ["Musik", "Music"]),
    (Theme::Pictures, "XDG_PICTURES_DIR", ["Bilder", "Pictures"]),
    (Theme::Videos, "XDG_VIDEOS_DIR", ["Videos", "Videos"]),
    (
        Theme::Templates,
        "XDG_TEMPLATES_DIR",
        ["Vorlagen", "Templates"],
    ),
    (
        Theme::Public,
        "XDG_PUBLICSHARE_DIR",
        ["Öffentlich", "Public"],
    ),
    (
        Theme::Projects,
        "XDG_PROJECTS_DIR",
        ["Projekte", "Projects"],
    ),
];

/// Where the folders with a theme lie.
#[derive(Debug, Default)]
pub struct Themes(Vec<(PathBuf, Theme)>);

impl Themes {
    /// From the text of `user-dirs.dirs`.
    pub fn new(home: &Path, dirs: &str) -> Themes {
        let mut out = Vec::with_capacity(ALL.len() * 2);
        for (theme, key, names) in ALL {
            match user_dir(dirs, key, home) {
                // Home itself means "none" (xdg-user-dirs).
                Some(path) if path == home => {}
                Some(path) => out.push((path, theme)),
                None => out.extend(names.map(|name| (home.join(name), theme))),
            }
        }
        Themes(out)
    }

    pub fn of(&self, path: &Path) -> Option<Theme> {
        self.0.iter().find(|(p, _)| p == path).map(|(_, t)| *t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_users_folders_are_known_by_where_they_lie() {
        let home = Path::new("/home/mara");
        let dirs = "XDG_MUSIC_DIR=\"/daten/Klang\"\nXDG_DESKTOP_DIR=\"$HOME/\"\n";
        let themes = Themes::new(home, dirs);
        assert_eq!(themes.of(Path::new("/daten/Klang")), Some(Theme::Music));
        assert_eq!(themes.of(&home.join("Musik")), None, "it was moved");
        assert_eq!(themes.of(home), None);
        assert_eq!(themes.of(&home.join("Dokumente")), Some(Theme::Documents));
        assert_eq!(themes.of(&home.join("Projects")), Some(Theme::Projects));
        assert_eq!(themes.of(&home.join("Dokumente/Musik")), None);
    }
}
