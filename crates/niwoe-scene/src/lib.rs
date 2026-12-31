//! What the lock screen and the login draw alike (approved draft "NIWOE
//! Boot und Login"): the blurred, veiled wallpaper, the clock with the
//! date, the glass card with the password pill, the footer pills and the
//! keyboard layout's name. Both programs build their picture from these
//! parts, so the two screens cannot drift apart.

pub mod area;
pub mod backdrop;
pub mod boot_images;
pub mod card;
pub mod clock;
pub mod draw;
pub mod field;
pub mod fonts;
pub mod format;
pub mod input;
pub mod keymap;
pub mod keys;
pub mod kit;
pub mod layout_name;
pub mod menu;
pub mod picture;
pub mod scroll;
pub mod segments;
pub mod side;
mod style;
pub mod touch;
pub mod window;
pub mod wordmark;

pub use card::{
    bake_shadow, on_button, paint_card, paint_clock, paint_footer_pill, paint_line, paint_pill,
    pill_button, Card, FieldText, FooterPill, Layout, PillState, Side, Tone,
};
pub use style::Style;
