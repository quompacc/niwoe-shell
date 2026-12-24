//! Native functional symbols, independent of UI font glyph coverage.
// guard:allow-file: native icon artwork uses a normalized 24-unit grid; color, raster size and cache bounds are supplied by tokens/callers.
use niwoe_tokens::{Color, Controls};
use std::{cell::RefCell, sync::Arc};
use tiny_skia::{LineCap, LineJoin, Paint, PathBuilder, Pixmap, Stroke, Transform};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Symbol {
    ChevronUp,
    ChevronDown,
    Lock,
    Check,
    /// A cross: close a window (the portal's dialogs).
    Close,
    App,
    Window,
    Workspace,
    Home,
    Folder,
    User,
    System,
    Panel,
    Download,
    History,
    Clock,
    List,
    Grid,
    Search,
    Settings,
    Monitor,
    Network,
    NetworkWired,
    Bluetooth,
    Speaker,
    Microphone,
    Printer,
    /// The Hub's device card and the search hints.
    Processor,
    Graphics,
    Memory,
    Disk,
    Enter,
    /// The lock screen: unlock button, warnings, keyboard layout.
    ArrowRight,
    Warning,
    Keyboard,
    /// The status menu: end the session.
    Logout,
    /// The settings navigation: design, wallpaper, pointer, power,
    /// updates, overview.
    Palette,
    Image,
    Pointer,
    Battery,
    Refresh,
    Info,
    Eye,
    /// "‹ Hub" on the Hub's wide pages.
    ChevronLeft,
    Power,
    /// Sleep (suspend): a crescent moon.
    Sleep,
    /// The settings page "Tastenkürzel": two keys side by side.
    Shortcut,
    Terminal,
    /// The store: its navigation, categories and a signed source.
    Compass,
    CheckCircle,
    Globe,
    Document,
    Play,
    Brush,
    Code,
    Gamepad,
    Sun,
    Package,
    Shield,
    /// The store "Programme": a shopping bag.
    Store,
    /// The file dialog: a step forward, music, videos, a bookmark.
    ChevronRight,
    Music,
    Video,
    Bookmark,
    Pencil,
    FolderPlus,
    Eject,
    /// The settings page "Standard-Apps": e-mail, text editor, archives.
    Mail,
    TextLines,
    Archive,
    /// The image viewer: zoom, a quarter turn, the whole screen.
    Plus,
    Minus,
    Turn,
    Fullscreen,
    /// The music collection: an album, and the player's keys.
    Disc,
    Start,
    Pause,
    Previous,
    Next,
    Shuffle,
    Queue,
}

type Entry = (Symbol, Color, u32, Arc<Pixmap>);

#[path = "symbol_settings.rs"]
mod settings;
use settings::settings_artwork;
#[path = "symbol_store.rs"]
mod store;
use store::store_artwork;
#[path = "symbol_files.rs"]
mod files;
use files::files_artwork;
#[path = "symbol_media.rs"]
mod media;
use media::media_artwork;

/// A closed rectangle on the 24-unit grid.
pub(super) fn rect(path: &mut PathBuilder, x0: f32, y0: f32, x1: f32, y1: f32) {
    path.move_to(x0, y0);
    path.line_to(x1, y0);
    path.line_to(x1, y1);
    path.line_to(x0, y1);
    path.close();
}
thread_local! { static CACHE: RefCell<Vec<Entry>> = const { RefCell::new(Vec::new()) }; }

/// `symbol` rasterized for a logical `size` at the current scale; draw it
/// with `paint_icon`, or with `paint_image_contain` into a square of `size`.
///
/// Key: artwork/color/physical size. Different theme/scale cannot reuse old
/// pixels. FIFO eviction bounds total raster storage to 32 * 96 * 96 * 4 bytes
/// at scale 1 (scale² times that above);
/// the cache dies with its UI thread. Hits clone an Arc, never the pixel buffer.
pub fn symbol_icon(symbol: Symbol, color: Color, size: u32) -> Option<Arc<Pixmap>> {
    if size == 0 || size > Controls::SYMBOL_MAX_SIZE {
        return None;
    }
    let size = crate::scale::len(size);
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some((_, _, _, image)) = cache
            .iter()
            .find(|(s, c, z, _)| *s == symbol && *c == color && *z == size)
        {
            return Some(Arc::clone(image));
        }
        let mut image = Pixmap::new(size, size)?;
        let mut path = PathBuilder::new();
        match symbol {
            Symbol::Speaker => {
                path.move_to(3., 9.);
                path.line_to(7., 9.);
                path.line_to(12., 4.);
                path.line_to(12., 20.);
                path.line_to(7., 15.);
                path.line_to(3., 15.);
                path.close();
                path.move_to(16., 8.);
                path.cubic_to(19., 10., 19., 14., 16., 16.);
                path.move_to(19., 4.);
                path.cubic_to(25., 8., 25., 16., 19., 20.);
            }
            Symbol::Microphone => {
                path.move_to(8., 6.);
                path.cubic_to(8., 0.5, 16., 0.5, 16., 6.);
                path.line_to(16., 12.);
                path.cubic_to(16., 17.5, 8., 17.5, 8., 12.);
                path.close();
                path.move_to(5., 10.);
                path.line_to(5., 12.);
                path.cubic_to(5., 21., 19., 21., 19., 12.);
                path.line_to(19., 10.);
                path.move_to(12., 19.);
                path.line_to(12., 22.);
                path.move_to(8., 22.);
                path.line_to(16., 22.);
            }
            Symbol::Printer => {
                path.move_to(6., 8.);
                path.line_to(6., 2.);
                path.line_to(18., 2.);
                path.line_to(18., 8.);
                path.move_to(6., 18.);
                path.line_to(2., 18.);
                path.line_to(2., 8.);
                path.line_to(22., 8.);
                path.line_to(22., 18.);
                path.line_to(18., 18.);
                path.move_to(6., 14.);
                path.line_to(18., 14.);
                path.line_to(18., 22.);
                path.line_to(6., 22.);
                path.close();
                path.move_to(17., 11.);
                path.line_to(19., 11.);
            }
            Symbol::NetworkWired => {
                path.move_to(7., 2.);
                path.line_to(17., 2.);
                path.line_to(17., 9.);
                path.line_to(7., 9.);
                path.close();
                path.move_to(12., 9.);
                path.line_to(12., 14.);
                path.move_to(5., 18.);
                path.line_to(5., 14.);
                path.line_to(19., 14.);
                path.line_to(19., 18.);
                for x in [2., 16.] {
                    path.move_to(x, 18.);
                    path.line_to(x + 6., 18.);
                    path.line_to(x + 6., 22.);
                    path.line_to(x, 22.);
                    path.close();
                }
            }
            Symbol::Network => {
                path.move_to(3., 8.);
                path.cubic_to(8., 3., 16., 3., 21., 8.);
                path.move_to(6., 12.);
                path.cubic_to(10., 8., 14., 8., 18., 12.);
                path.move_to(9., 16.);
                path.cubic_to(11., 14., 13., 14., 15., 16.);
                path.move_to(12., 20.);
                path.line_to(12., 20.1);
            }
            Symbol::Bluetooth => {
                path.move_to(7., 7.);
                path.line_to(17., 17.);
                path.line_to(12., 22.);
                path.line_to(12., 2.);
                path.line_to(17., 7.);
                path.line_to(7., 17.);
            }
            Symbol::Processor => {
                rect(&mut path, 6.5, 6.5, 17.5, 17.5);
                for v in [9.5, 14.5] {
                    for (a, b) in [(3.5, 6.5), (17.5, 20.5)] {
                        path.move_to(v, a);
                        path.line_to(v, b);
                        path.move_to(a, v);
                        path.line_to(b, v);
                    }
                }
            }
            Symbol::Graphics => {
                rect(&mut path, 3., 7., 21., 17.);
                rect(&mut path, 6.5, 9.5, 11.5, 14.5);
                for y in [10.5, 13.5] {
                    path.move_to(14.5, y);
                    path.line_to(17.5, y);
                }
                path.move_to(6., 17.);
                path.line_to(6., 19.5);
            }
            Symbol::Memory => {
                rect(&mut path, 3., 7.5, 21., 16.5);
                for x in [7., 11., 15.] {
                    path.move_to(x, 10.5);
                    path.line_to(x, 13.);
                    path.move_to(x, 16.5);
                    path.line_to(x, 19.);
                }
            }
            Symbol::Disk => {
                rect(&mut path, 3.5, 6., 20.5, 18.);
                path.move_to(7., 14.5);
                path.line_to(7.1, 14.5);
                path.move_to(10., 14.5);
                path.line_to(14., 14.5);
            }
            Symbol::Enter => {
                path.move_to(19., 5.5);
                path.line_to(19., 11.5);
                path.cubic_to(19., 13.2, 17.7, 14.5, 16., 14.5);
                path.line_to(6., 14.5);
                path.move_to(9.5, 11.);
                path.line_to(6., 14.5);
                path.line_to(9.5, 18.);
            }
            Symbol::Monitor => {
                path.move_to(3., 3.);
                path.line_to(21., 3.);
                path.line_to(21., 16.);
                path.line_to(3., 16.);
                path.close();
                path.move_to(12., 16.);
                path.line_to(12., 21.);
                path.move_to(7., 21.);
                path.line_to(17., 21.);
            }
            Symbol::Grid => {
                for x in [3., 14.] {
                    for y in [3., 14.] {
                        path.move_to(x, y);
                        path.line_to(x + 7., y);
                        path.line_to(x + 7., y + 7.);
                        path.line_to(x, y + 7.);
                        path.close();
                    }
                }
            }
            Symbol::Search => {
                path.move_to(17., 10.);
                path.cubic_to(17., 0.7, 3., 0.7, 3., 10.);
                path.cubic_to(3., 19.3, 17., 19.3, 17., 10.);
                path.close();
                path.move_to(15., 15.);
                path.line_to(22., 22.);
            }
            Symbol::Home => {
                path.move_to(2., 11.);
                path.line_to(12., 3.);
                path.line_to(22., 11.);
                path.move_to(5., 9.);
                path.line_to(5., 21.);
                path.line_to(19., 21.);
                path.line_to(19., 9.);
                path.move_to(9., 21.);
                path.line_to(9., 14.);
                path.line_to(15., 14.);
                path.line_to(15., 21.);
            }
            Symbol::Folder => {
                path.move_to(3., 6.);
                path.line_to(9., 6.);
                path.line_to(12., 9.);
                path.line_to(21., 9.);
                path.line_to(21., 20.);
                path.line_to(3., 20.);
                path.close();
                path.move_to(3., 11.);
                path.line_to(21., 11.);
            }
            Symbol::User => {
                path.move_to(16., 7.);
                path.cubic_to(16., 1., 8., 1., 8., 7.);
                path.cubic_to(8., 13., 16., 13., 16., 7.);
                path.close();
                path.move_to(4., 21.);
                path.cubic_to(4., 11., 20., 11., 20., 21.);
            }
            Symbol::System => {
                path.move_to(12., 2.);
                path.line_to(21., 6.);
                path.line_to(21., 12.);
                path.cubic_to(21., 17., 15., 21., 12., 22.);
                path.cubic_to(9., 21., 3., 17., 3., 12.);
                path.line_to(3., 6.);
                path.close();
                path.move_to(8., 12.);
                path.line_to(11., 15.);
                path.line_to(16., 9.);
            }
            Symbol::Panel => {
                path.move_to(2., 5.);
                path.line_to(22., 5.);
                path.line_to(22., 19.);
                path.line_to(2., 19.);
                path.close();
                path.move_to(2., 10.);
                path.line_to(22., 10.);
                path.move_to(6., 7.5);
                path.line_to(10., 7.5);
            }
            Symbol::Download => {
                path.move_to(12., 2.);
                path.line_to(12., 16.);
                path.move_to(7., 11.);
                path.line_to(12., 16.);
                path.line_to(17., 11.);
                path.move_to(3., 16.);
                path.line_to(3., 21.);
                path.line_to(21., 21.);
                path.line_to(21., 16.);
            }
            Symbol::History => {
                path.move_to(4., 7.);
                path.cubic_to(13., -3., 25., 7., 19., 17.);
                path.cubic_to(15., 24., 4., 22., 3., 15.);
                path.move_to(3., 3.);
                path.line_to(3., 9.);
                path.line_to(9., 9.);
                path.move_to(12., 6.);
                path.line_to(12., 12.);
                path.line_to(16., 15.);
            }
            Symbol::Clock => {
                path.push_circle(12., 12., 9.);
                path.move_to(12., 7.);
                path.line_to(12., 12.);
                path.line_to(15.5, 14.);
            }
            Symbol::List => {
                for y in [6., 12., 18.] {
                    path.move_to(3., y);
                    path.line_to(5., y);
                    path.move_to(9., y);
                    path.line_to(21., y);
                }
            }
            // A cog: eight teeth around a hole. Not a ring with rays, that
            // is the sun beside it.
            Symbol::Settings => {
                const TEETH: usize = 8;
                let step = std::f32::consts::TAU / TEETH as f32;
                for tooth in 0..TEETH {
                    let middle = tooth as f32 * step;
                    for (radius, turn) in [(7., -0.32), (9.8, -0.2), (9.8, 0.2), (7., 0.32)] {
                        let (sin, cos) = (middle + turn * step).sin_cos();
                        let (x, y) = (12. + radius * cos, 12. + radius * sin);
                        if tooth == 0 && turn < -0.3 {
                            path.move_to(x, y);
                        } else {
                            path.line_to(x, y);
                        }
                    }
                }
                path.close();
                path.push_circle(12., 12., 3.);
            }
            Symbol::ChevronDown | Symbol::ChevronUp => {
                let (edge, middle) = if symbol == Symbol::ChevronDown {
                    (9., 15.)
                } else {
                    (15., 9.)
                };
                path.move_to(5., edge);
                path.line_to(12., middle);
                path.line_to(19., edge);
            }
            Symbol::Lock => {
                path.move_to(7., 10.);
                path.line_to(7., 7.);
                path.cubic_to(7., 1., 17., 1., 17., 7.);
                path.line_to(17., 10.);
                path.move_to(5., 10.);
                path.line_to(19., 10.);
                path.line_to(19., 21.);
                path.line_to(5., 21.);
                path.close();
                path.move_to(12., 14.);
                path.line_to(12., 17.);
            }
            Symbol::ArrowRight => {
                path.move_to(5., 12.);
                path.line_to(19., 12.);
                path.move_to(13., 6.);
                path.line_to(19., 12.);
                path.line_to(13., 18.);
            }
            Symbol::Logout => {
                path.move_to(10., 4.);
                path.line_to(5., 4.);
                path.line_to(5., 20.);
                path.line_to(10., 20.);
                path.move_to(10., 12.);
                path.line_to(20., 12.);
                path.move_to(16., 8.);
                path.line_to(20., 12.);
                path.line_to(16., 16.);
            }
            Symbol::Palette
            | Symbol::Image
            | Symbol::Pointer
            | Symbol::Battery
            | Symbol::Refresh
            | Symbol::Info
            | Symbol::Eye
            | Symbol::ChevronLeft
            | Symbol::Power
            | Symbol::Sleep
            | Symbol::Shortcut
            | Symbol::Terminal => settings_artwork(symbol, &mut path),
            Symbol::Compass
            | Symbol::CheckCircle
            | Symbol::Globe
            | Symbol::Document
            | Symbol::Play
            | Symbol::Brush
            | Symbol::Code
            | Symbol::Gamepad
            | Symbol::Sun
            | Symbol::Package
            | Symbol::Shield
            | Symbol::Store => store_artwork(symbol, &mut path),
            Symbol::ChevronRight
            | Symbol::Music
            | Symbol::Video
            | Symbol::Bookmark
            | Symbol::Pencil
            | Symbol::FolderPlus
            | Symbol::Eject
            | Symbol::Mail
            | Symbol::TextLines
            | Symbol::Archive => files_artwork(symbol, &mut path),
            Symbol::Plus
            | Symbol::Minus
            | Symbol::Turn
            | Symbol::Fullscreen
            | Symbol::Disc
            | Symbol::Start
            | Symbol::Pause
            | Symbol::Previous
            | Symbol::Next
            | Symbol::Shuffle
            | Symbol::Queue => media_artwork(symbol, &mut path),
            Symbol::Warning => {
                path.move_to(12., 3.5);
                path.line_to(21.5, 20.);
                path.line_to(2.5, 20.);
                path.close();
                path.move_to(12., 9.5);
                path.line_to(12., 13.5);
                path.move_to(12., 16.5);
                path.line_to(12., 16.6);
            }
            Symbol::Keyboard => {
                rect(&mut path, 2.5, 6., 21.5, 18.);
                for x in [6.5, 10., 13.5, 17.] {
                    path.move_to(x, 10.);
                    path.line_to(x + 0.1, 10.);
                }
                path.move_to(8., 14.);
                path.line_to(16., 14.);
            }
            Symbol::Check => {
                path.move_to(4., 12.);
                path.line_to(9., 17.);
                path.line_to(20., 6.);
            }
            Symbol::Close => {
                path.move_to(6.5, 6.5);
                path.line_to(17.5, 17.5);
                path.move_to(17.5, 6.5);
                path.line_to(6.5, 17.5);
            }
            Symbol::App | Symbol::Window => {
                path.move_to(3., 4.);
                path.line_to(21., 4.);
                path.line_to(21., 20.);
                path.line_to(3., 20.);
                path.close();
                path.move_to(3., 9.);
                path.line_to(21., 9.);
                if symbol == Symbol::App {
                    path.move_to(9., 9.);
                    path.line_to(9., 20.);
                }
            }
            Symbol::Workspace => {
                path.move_to(12., 2.);
                path.line_to(21., 7.);
                path.line_to(21., 17.);
                path.line_to(12., 22.);
                path.line_to(3., 17.);
                path.line_to(3., 7.);
                path.close();
                path.move_to(3., 7.);
                path.line_to(12., 12.);
                path.line_to(21., 7.);
                path.move_to(12., 12.);
                path.line_to(12., 22.);
            }
        }
        let mut paint = Paint {
            anti_alias: true,
            ..Paint::default()
        };
        paint.set_color_rgba8(color.r, color.g, color.b, color.a);
        image.stroke_path(
            &path.finish()?,
            &paint,
            &Stroke {
                width: 1.5,
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                ..Stroke::default()
            },
            Transform::from_scale(size as f32 / 24., size as f32 / 24.),
            None,
        );
        let image = Arc::new(image);
        if cache.len() >= Controls::SYMBOL_CACHE_ENTRIES {
            cache.remove(0);
        }
        cache.push((symbol, color, size, Arc::clone(&image)));
        Some(image)
    })
}

#[cfg(test)]
#[path = "symbol_tests.rs"]
mod tests;
