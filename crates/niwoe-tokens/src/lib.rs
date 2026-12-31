#![deny(unsafe_code)]
//! NIWOE design tokens — the single source of truth for the visual
//! language. Pure, `Copy`, dependency-light primitives that both the theme
//! deserialization layer (`niwoe-config`) and the render layer
//! (`niwoe-ui`) build on, so a value is defined once and never hand-synced.
//!
//! Phase 1 hosts the colour primitive and the canonical palette; phase 2 the
//! corner-radius scale; phase 3 interaction-state tokens; phase 4 the
//! per-surface elevation (drop-shadow) scale; phase 6 the shared embedded UI
//! font. Later phases move typography sizing here too (refactor plan).

pub mod artwork;
pub mod auth_dialog;
pub mod brand;
pub mod chrome;
pub mod color;
pub mod control;
pub mod control_center;
pub mod corners;
pub mod elevation;
pub mod file_dialog;
pub mod font;
pub mod form;
pub mod glass;
pub mod hub;
pub mod ink;
mod input;
pub mod interaction;
pub mod keycap;
pub mod lock;
pub mod login;
mod mail;
pub mod menu;
pub mod music;
pub mod notifications;
pub mod osd;
pub mod passwords;
pub mod popup;
pub mod preview;
pub mod radius;
pub mod screenshot;
pub mod settings;
pub mod side;
pub mod side_panel;
pub mod spacing;
pub mod start_menu;
pub mod store;
pub mod taskbar;
pub mod terminal;
pub mod toolkit;
pub mod typography;
pub mod viewer;
pub mod welcome;
pub mod window_bar;
pub mod window_picker;
pub mod world;

pub use artwork::Artwork;
pub use auth_dialog::AuthDialog;
pub use brand::{Brand, BrandColors, Mark};
pub use chrome::{
    Calendar, Launcher, Mask, Panel, QuickSettings, Scrollbar, Settings, WindowChrome,
    WorkspaceSwitcher,
};
pub use color::{contrast_ratio, contrast_text, relative_luminance, Color, Palette};
pub use control::Control;
pub use control_center::ControlCenter;
pub use elevation::Elevation;
pub use file_dialog::FileDialog;
pub use form::Form;
pub use glass::{glass_alpha, glass_alpha_from, Backdrop, Blur};
pub use hub::Hub;
pub use ink::Ink;
pub use input::Input;
pub use interaction::Interaction;
pub use keycap::Keycap;
pub use lock::LockScreen;
pub use login::{Boot, Easing, Login};
pub use mail::Mail;
pub use menu::Menu;
pub use music::Music;
pub use notifications::Notifications;
pub use osd::Osd;
pub use passwords::Passwords;
pub use popup::{Popup, WifiQuestion};
pub use preview::Preview;
pub use radius::Radius;
pub use screenshot::Screenshot;
pub use side::{Scrolling, Side};
pub use side_panel::SidePanel;
pub use spacing::{Controls, Spacing};
pub use start_menu::StartMenu;
pub use store::Store;
pub use taskbar::Taskbar;
pub use terminal::TerminalGlass;
pub use toolkit::Toolkit;
pub use typography::Typography;
pub use viewer::Viewer;
pub use welcome::Welcome;
pub use window_bar::WindowBar;
pub use world::{Look, World};
