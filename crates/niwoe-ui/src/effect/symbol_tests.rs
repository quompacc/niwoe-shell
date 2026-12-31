use super::*;

#[test]
fn native_symbols_render_without_font_glyphs_and_reuse_matching_rasters() {
    for symbol in [
        Symbol::ArrowRight,
        Symbol::Warning,
        Symbol::Cloud,
        Symbol::SunCloud,
        Symbol::Fog,
        Symbol::Rain,
        Symbol::Snow,
        Symbol::Thunder,
        Symbol::Keyboard,
        Symbol::Logout,
        Symbol::Palette,
        Symbol::Image,
        Symbol::Pointer,
        Symbol::Battery,
        Symbol::Refresh,
        Symbol::Info,
        Symbol::Eye,
        Symbol::ChevronLeft,
        Symbol::Power,
        Symbol::Sleep,
        Symbol::Shortcut,
        Symbol::Terminal,
        Symbol::ChevronUp,
        Symbol::ChevronDown,
        Symbol::Lock,
        Symbol::Check,
        Symbol::Close,
        Symbol::App,
        Symbol::Window,
        Symbol::Workspace,
        Symbol::Home,
        Symbol::Folder,
        Symbol::User,
        Symbol::System,
        Symbol::Panel,
        Symbol::Halves,
        Symbol::Download,
        Symbol::History,
        Symbol::Clock,
        Symbol::Calendar,
        Symbol::List,
        Symbol::Settings,
        Symbol::Network,
        Symbol::NetworkWired,
        Symbol::Bluetooth,
        Symbol::Speaker,
        Symbol::Microphone,
        Symbol::Printer,
        Symbol::Processor,
        Symbol::Graphics,
        Symbol::Memory,
        Symbol::Disk,
        Symbol::Enter,
        Symbol::Compass,
        Symbol::CheckCircle,
        Symbol::Globe,
        Symbol::Document,
        Symbol::Play,
        Symbol::Brush,
        Symbol::Code,
        Symbol::Gamepad,
        Symbol::Sun,
        Symbol::Package,
        Symbol::LineWrap,
        Symbol::Shield,
        Symbol::Store,
        Symbol::Disc,
        Symbol::Start,
        Symbol::Pause,
        Symbol::Previous,
        Symbol::Next,
        Symbol::Shuffle,
        Symbol::Queue,
        Symbol::Menu,
        Symbol::ChevronRight,
        Symbol::Music,
        Symbol::Video,
        Symbol::Bookmark,
        Symbol::Pencil,
        Symbol::FolderPlus,
        Symbol::Eject,
        Symbol::Mail,
        Symbol::Reply,
        Symbol::ReplyAll,
        Symbol::Forward,
        Symbol::Send,
        Symbol::Paperclip,
        Symbol::TextLines,
        Symbol::Archive,
        Symbol::Trash,
        Symbol::Copy,
        Symbol::Cut,
        Symbol::Paste,
        Symbol::Undo,
        Symbol::Phone,
        Symbol::Usb,
        Symbol::Key,
    ] {
        for size in [Controls::SYMBOL_SIZE, 24, 32] {
            let icon = symbol_icon(symbol, niwoe_tokens::Palette::DARK.text, size).unwrap();
            assert!(icon.data().as_chunks::<4>().0.iter().any(|p| p[3] > 0));
            let repeated = symbol_icon(symbol, niwoe_tokens::Palette::DARK.text, size).unwrap();
            assert!(Arc::ptr_eq(&icon, &repeated));
        }
    }
}

#[test]
fn color_size_and_cache_bounds_prevent_stale_or_unbounded_rasters() {
    CACHE.with(|c| c.borrow_mut().clear());
    let first = symbol_icon(
        Symbol::Lock,
        niwoe_tokens::Palette::DARK.text,
        Controls::SYMBOL_SIZE,
    )
    .unwrap();
    let changed = symbol_icon(
        Symbol::Lock,
        niwoe_tokens::Palette::DARK.accent,
        Controls::SYMBOL_SIZE,
    )
    .unwrap();
    assert!(!Arc::ptr_eq(&first, &changed));
    assert_ne!(first.data(), changed.data());
    for size in 1..=Controls::SYMBOL_MAX_SIZE {
        symbol_icon(Symbol::Lock, niwoe_tokens::Palette::DARK.text, size).unwrap();
    }
    CACHE.with(|c| assert!(c.borrow().len() <= Controls::SYMBOL_CACHE_ENTRIES));
    assert!(symbol_icon(Symbol::Lock, niwoe_tokens::Palette::DARK.text, 0).is_none());
    assert!(symbol_icon(
        Symbol::Lock,
        niwoe_tokens::Palette::DARK.text,
        Controls::SYMBOL_MAX_SIZE + 1
    )
    .is_none());
}
