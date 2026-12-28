//! The login's picture (approved draft "NIWOE Boot und Login"): the lock
//! screen's clock, card and footer (`niwoe_scene`), with "Anmelden" in the
//! card, a switch button for several users, the keyboard layout at the
//! bottom left, t!("Restart##login") and t!("Shut down") at the bottom right and the
//! small wordmark at the top. Before it, the boot picture: the dark base
//! colour with the large wordmark in the middle.

use niwoe_i18n::t;
use niwoe_scene::draw::{fill, rounded, symbol, with_alpha};
use niwoe_scene::{wordmark, Card, FooterPill, Layout, PillState, Side, Style};
use niwoe_tokens::{Boot, BrandColors, Interaction, LockScreen, Login};
use niwoe_ui::{effect::Symbol, scale, Scale};
use tiny_skia::{Pixmap, PixmapMut, PixmapPaint, Transform};

use crate::transition::Moment;
use crate::view::{Power, Target};

/// The wordmark in both sizes, drawn once.
pub struct Marks {
    /// Boot size, boot colours.
    pub big: Option<Pixmap>,
    /// Login size, the mode's colours.
    pub small: Option<Pixmap>,
    /// Both in the same colours (the dark mode): the large one alone
    /// carries the move, the small one takes over without a fade.
    same_colour: bool,
}

impl Marks {
    /// For a screen `height` physical pixels high, at the current scale.
    pub fn new(style: &Style, height: u32) -> Marks {
        let boot = Boot::DEFAULT;
        let big = {
            let _scale = scale::enter(boot_scale(height));
            wordmark::render(boot.wordmark_height, boot.wordmark_colors())
        };
        let colors = BrandColors::for_palette(style.palette);
        Marks {
            big,
            small: wordmark::render(Login::DEFAULT.wordmark_height, colors),
            same_colour: boot.wordmark_colors() == colors,
        }
    }

    /// The small wordmark's ink centre on a canvas `width` wide, both in
    /// physical pixels.
    fn small_centre(&self, width: u32) -> (f32, f32) {
        let h = self.small.as_ref().map_or(0.0, |m| m.height() as f32);
        (
            width as f32 / 2.0,
            scale::px(Login::DEFAULT.wordmark_top) as f32 + h / 2.0,
        )
    }
}

/// The scale Plymouth drew the boot picture in (`niwoe.script`): the
/// login takes over its wordmark, whatever scale the compositor uses.
fn boot_scale(height: u32) -> Scale {
    Scale::whole(if height >= 1800 { 2 } else { 1 })
}

/// What changes between two pictures of the screen with the card.
pub struct Content<'a> {
    pub time: &'a str,
    pub date: &'a str,
    pub card: Card<'a>,
    pub can_switch: bool,
    /// The keyboard layout's name, empty while unknown.
    pub layout: &'a str,
    /// The session that starts, where there is a choice.
    pub session: Option<&'a str>,
    pub armed: Option<Power>,
    pub hover: Option<Target>,
}

/// The boot picture: base colour, large wordmark in the middle.
pub fn paint_boot(out: &mut PixmapMut, marks: &Marks) {
    niwoe_scene::card::clear(out, Boot::DEFAULT.background());
    if let Some(big) = &marks.big {
        let (w, h) = (out.width() as f32, out.height() as f32);
        wordmark::place(out, big, w / 2.0, h / 2.0, 1.0, 1.0);
    }
}

/// Clock, card and footer over whatever `out` holds.
pub fn paint_content(out: &mut PixmapMut, style: &Style, content: &Content, cover: u8) {
    let (width, height) = scale::logical_size(out.width(), out.height());
    let layout = Layout::new(width, height);
    niwoe_scene::paint_clock(out, style, &layout, content.time, content.date);
    niwoe_scene::paint_card(out, style, &layout, &content.card, cover);
    if content.can_switch {
        paint_switch(
            out,
            style,
            &layout,
            content.hover == Some(Target::SwitchUser),
        );
    }
    let layout = [(Symbol::Keyboard, content.layout)];
    let session = [(Symbol::Monitor, content.session.unwrap_or_default())];
    let pills = left_pills(&layout, &session, content.hover);
    for pill in pills.iter().filter(|pill| !pill.parts[0].1.is_empty()) {
        niwoe_scene::paint_footer_pill(out, style, pill, cover);
    }
    let parts = power_parts(content.armed);
    for pill in power_pills(&parts, content.armed, content.hover) {
        niwoe_scene::paint_footer_pill(out, style, &pill, cover);
    }
}

/// The still login picture: background, small wordmark, and on the screen
/// with the card (`content`) everything else.
pub fn paint_login(
    out: &mut PixmapMut,
    bg: &Pixmap,
    style: &Style,
    marks: &Marks,
    content: Option<&Content>,
    cover: u8,
) {
    out.data_mut().copy_from_slice(bg.data());
    if let Some(small) = &marks.small {
        let (cx, cy) = marks.small_centre(out.width());
        wordmark::place(out, small, cx, cy, 1.0, 1.0);
    }
    if let Some(content) = content {
        paint_content(out, style, content, cover);
    }
}

/// One frame of the move: the background fades in over the boot colour,
/// the wordmark moves up and shrinks, `layer` (clock, card and footer
/// drawn once on transparent) fades in.
pub fn paint_moment(
    out: &mut PixmapMut,
    bg: &Pixmap,
    layer: Option<&Pixmap>,
    marks: &Marks,
    moment: Moment,
) {
    niwoe_scene::card::clear(out, Boot::DEFAULT.background());
    let over = |out: &mut PixmapMut, picture: &Pixmap, opacity: f32| {
        if opacity > 0.0 {
            let paint = PixmapPaint {
                opacity: opacity.min(1.0),
                ..PixmapPaint::default()
            };
            out.draw_pixmap(0, 0, picture.as_ref(), &paint, Transform::identity(), None);
        }
    };
    over(out, bg, moment.travel);
    if let Some(layer) = layer {
        over(out, layer, moment.content);
    }
    let (Some(big), Some(small)) = (&marks.big, &marks.small) else {
        return;
    };
    let (w, h) = (out.width() as f32, out.height() as f32);
    let (sx, sy) = marks.small_centre(out.width());
    let e = moment.travel;
    let (cx, cy) = (w / 2.0 + (sx - w / 2.0) * e, h / 2.0 + (sy - h / 2.0) * e);
    // The ink height goes from the large to the small mark's.
    let ink = big.height() as f32 + (small.height() as f32 - big.height() as f32) * e;
    if marks.same_colour {
        wordmark::place(out, big, cx, cy, ink / big.height() as f32, 1.0);
    } else {
        // Into the mode's colour: the large mark fades out, the small one
        // in (on top, so no light rim stays around dark letters).
        wordmark::place(out, big, cx, cy, ink / big.height() as f32, 1.0 - e);
        wordmark::place(out, small, cx, cy, ink / small.height() as f32, e);
    }
}

/// The round button at the end of the user row that switches users.
fn switch_rect(layout: &Layout) -> (f32, f32, f32) {
    let t = LockScreen::DEFAULT;
    let size = Login::DEFAULT.switch_size as f32;
    let (cx, _, cw, _) = layout.card;
    let (_, ay, avatar) = layout.avatar();
    (
        (cx + cw - t.card_padding) as f32 - size,
        ay + (avatar - size) / 2.0,
        size,
    )
}

fn paint_switch(out: &mut PixmapMut, style: &Style, layout: &Layout, hover: bool) {
    let p = &style.palette;
    let login = Login::DEFAULT;
    let (x, y, size) = switch_rect(layout);
    let alpha = LockScreen::DEFAULT.fill_alpha
        + if hover {
            Interaction::GLASS_HOVER_ALPHA
        } else {
            0
        };
    if let Some(circle) = rounded(x, y, size, size, size / 2.0) {
        fill(out, &circle, with_alpha(p.text, alpha));
    }
    let icon = login.switch_icon_size;
    symbol(
        out,
        Symbol::ChevronDown,
        p.text,
        icon,
        x + (size - icon as f32) / 2.0,
        y + size / 2.0,
    );
}

type Part<'a> = [(Symbol, &'a str); 1];

/// The keyboard layout in the corner, the session beside it.
fn left_pills<'a>(
    layout: &'a Part<'a>,
    session: &'a Part<'a>,
    hover: Option<Target>,
) -> [FooterPill<'a>; 2] {
    let pill = |parts, inset, state| FooterPill {
        side: Side::Left,
        inset,
        parts,
        state,
    };
    let state = match hover {
        Some(Target::Session) => PillState::Hover,
        _ => PillState::Rest,
    };
    let first = pill(layout, 0.0, PillState::Rest);
    let inset = match layout[0].1 {
        "" => 0.0,
        _ => first.width() + Login::DEFAULT.footer_gap as f32,
    };
    [first, pill(session, inset, state)]
}

type PowerParts = [[(Symbol, &'static str); 1]; 2];

/// t!("Shut down") in the corner, t!("Restart##login") beside it.
const POWERS: [Power; 2] = [Power::PowerOff, Power::Reboot];

/// The two power pills' symbol and label: t!("Confirm") on the one chosen
/// once.
fn power_parts(armed: Option<Power>) -> PowerParts {
    POWERS.map(|power| {
        let (glyph, label) = match power {
            Power::PowerOff => (Symbol::Power, t!("Shut down")),
            Power::Reboot => (Symbol::Refresh, t!("Restart##login")),
        };
        [(
            glyph,
            if armed == Some(power) {
                t!("Confirm")
            } else {
                label
            },
        )]
    })
}

fn power_pills<'a>(
    parts: &'a PowerParts,
    armed: Option<Power>,
    hover: Option<Target>,
) -> [FooterPill<'a>; 2] {
    let pill = |index: usize, inset: f32| {
        let power = POWERS[index];
        FooterPill {
            side: Side::Right,
            inset,
            parts: &parts[index],
            state: if armed == Some(power) {
                PillState::Armed
            } else if hover == Some(Target::Power(power)) {
                PillState::Hover
            } else {
                PillState::Rest
            },
        }
    };
    let first = pill(0, 0.0);
    let inset = first.width() + Login::DEFAULT.footer_gap as f32;
    [first, pill(1, inset)]
}

/// A clickable area: left, top, width, height.
pub type Area = (f32, f32, f32, f32);

pub type Targets = [Option<(Target, Area)>; 5];

/// What takes a click on a `width`×`height` screen with the card.
pub fn targets(
    width: u32,
    height: u32,
    can_switch: bool,
    armed: Option<Power>,
    keyboard: &str,
    session: Option<&str>,
) -> Targets {
    let layout = Layout::new(width, height);
    let (bx, by, b) = layout.button();
    let (sx, sy, s) = switch_rect(&layout);
    let parts = power_parts(armed);
    let [off, reboot] = power_pills(&parts, armed, None);
    let keyboard = [(Symbol::Keyboard, keyboard)];
    let choice = [(Symbol::Monitor, session.unwrap_or_default())];
    let [_, choice] = left_pills(&keyboard, &choice, None);
    [
        Some((Target::Submit, (bx, by, b, b))),
        can_switch.then_some((Target::SwitchUser, (sx, sy, s, s))),
        session.map(|_| (Target::Session, choice.rect(width, height))),
        Some((Target::Power(Power::PowerOff), off.rect(width, height))),
        Some((Target::Power(Power::Reboot), reboot.rect(width, height))),
    ]
}

/// The target at `(x, y)`, if any.
pub fn target_at(targets: &Targets, x: f64, y: f64) -> Option<Target> {
    let (x, y) = (x as f32, y as f32);
    targets
        .iter()
        .flatten()
        .find_map(|&(target, (ax, ay, w, h))| {
            (x >= ax && x < ax + w && y >= ay && y < ay + h).then_some(target)
        })
}

#[cfg(test)]
#[path = "picture_tests.rs"]
mod tests;
