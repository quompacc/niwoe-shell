//! Blur behind the shell's glass (`ext-background-effect-v1`).
//!
//! niri offers the protocol with the `blur` capability. Each glass surface
//! names the rounded shapes to blur; the region is double-buffered and
//! takes effect with the surface's next commit, so a draw sets it just
//! before committing. A region is rebuilt only when the shapes change.
//! Corners are approximated by one-pixel rows (tested in the VM: clean at
//! radius 24 even when magnified).
//!
//! niri's default xray applies: behind the blur lies the wallpaper, never a
//! window, which is what lets the glass cover follow the wallpaper alone
//! (`niwoe_tokens::glass_alpha`).

use smithay_client_toolkit::compositor::{CompositorState, Region};
use wayland_client::{
    globals::GlobalList, protocol::wl_surface::WlSurface, Connection, Dispatch, QueueHandle,
};
use wayland_protocols::ext::background_effect::v1::client::{
    ext_background_effect_manager_v1::{self, Capability, ExtBackgroundEffectManagerV1},
    ext_background_effect_surface_v1::{self, ExtBackgroundEffectSurfaceV1},
};

use super::{layers::Popup, NiwoeShell};

/// A rounded rectangle to blur, in surface-local logical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct GlassShape {
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) w: i32,
    pub(crate) h: i32,
    pub(crate) r: i32,
}

/// The protocol manager and what the compositor can do.
pub(crate) struct Glass {
    manager: Option<ExtBackgroundEffectManagerV1>,
    compositor: CompositorState,
    blur: bool,
}

/// Blur state of the shell's glass windows; each bar has its own
/// (`screens.rs`).
#[derive(Default)]
pub(crate) struct GlassSurfaces {
    pub(crate) launcher: GlassSurface,
    pub(crate) calendar: GlassSurface,
    pub(crate) workspace: GlassSurface,
    pub(crate) network: GlassSurface,
    pub(crate) notification: GlassSurface,
    pub(crate) desktop_menu: GlassSurface,
    pub(crate) wifi_modal: GlassSurface,
}

impl GlassSurfaces {
    pub(crate) fn of(&mut self, popup: Popup) -> &mut GlassSurface {
        match popup {
            Popup::Launcher => &mut self.launcher,
            Popup::Calendar => &mut self.calendar,
            Popup::Workspace => &mut self.workspace,
            Popup::Shared => &mut self.network,
            Popup::Notification => &mut self.notification,
            Popup::DesktopMenu => &mut self.desktop_menu,
            Popup::WifiModal => &mut self.wifi_modal,
        }
    }

    /// See [`GlassSurface::forget`].
    pub(crate) fn forget(&mut self) {
        for surface in [
            &mut self.launcher,
            &mut self.calendar,
            &mut self.workspace,
            &mut self.network,
            &mut self.notification,
            &mut self.desktop_menu,
            &mut self.wifi_modal,
        ] {
            surface.forget();
        }
    }
}

/// One surface's blur state.
#[derive(Default)]
pub(crate) struct GlassSurface {
    effect: Option<ExtBackgroundEffectSurfaceV1>,
    shapes: Vec<GlassShape>,
    /// Set when the surface takes pointer input on its glass only.
    input: Option<WlSurface>,
}

impl Drop for GlassSurface {
    fn drop(&mut self) {
        if let Some(effect) = self.effect.take() {
            effect.destroy();
        }
    }
}

/// Where a glass surface takes pointer input.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Input {
    /// Everywhere (the Hub: a click beside the card closes it).
    Everywhere,
    /// On its glass only; its shadow margin lets clicks through.
    GlassOnly,
}

impl Glass {
    pub(crate) fn bind(
        globals: &GlobalList,
        qh: &QueueHandle<NiwoeShell>,
        compositor: CompositorState,
    ) -> Self {
        let manager = globals.bind(qh, 1..=1, ()).ok();
        if manager.is_none() {
            tracing::info!("compositor offers no background blur; glass stays nearly opaque");
        }
        Self {
            manager,
            compositor,
            blur: false,
        }
    }

    /// The compositor, to create surfaces again after they were lost.
    pub(crate) fn compositor(&self) -> &CompositorState {
        &self.compositor
    }

    /// Whether the compositor blurs (announced after binding).
    pub(crate) fn blur(&self) -> bool {
        self.blur
    }

    pub(crate) fn surface(
        &self,
        surface: &WlSurface,
        qh: &QueueHandle<NiwoeShell>,
        input: Input,
    ) -> GlassSurface {
        GlassSurface {
            effect: self
                .manager
                .as_ref()
                .map(|manager| manager.get_background_effect(surface, qh, ())),
            shapes: Vec::new(),
            input: (input == Input::GlassOnly).then(|| surface.clone()),
        }
    }

    /// Blur `shapes` behind `target` from its next commit on. Does nothing
    /// when they are the ones already set; allocates only when they grow.
    pub(crate) fn set(
        &self,
        target: &mut GlassSurface,
        shapes: impl Iterator<Item = GlassShape> + Clone,
    ) {
        if target.shapes.iter().copied().eq(shapes.clone()) {
            return;
        }
        target.shapes.clear();
        target.shapes.extend(shapes);
        if let Some(surface) = target.input.as_ref() {
            // The shadow margin around the glass is see-through: clicks there
            // go to what lies below (the bar, a window).
            if let Ok(region) = Region::new(&self.compositor) {
                for shape in &target.shapes {
                    for rect in shape_rects(shape) {
                        add_zoomed(&region, rect);
                    }
                }
                surface.set_input_region(Some(region.wl_region()));
            }
        }
        let Some(effect) = target.effect.as_ref() else {
            return;
        };
        if target.shapes.is_empty() {
            effect.set_blur_region(None);
            return;
        }
        let Ok(region) = Region::new(&self.compositor) else {
            return;
        };
        for shape in &target.shapes {
            for rect in shape_rects(shape) {
                add_zoomed(&region, rect);
            }
        }
        effect.set_blur_region(Some(region.wl_region()));
    }
}

impl GlassSurface {
    /// Send the regions again with the next [`Glass::set`].
    pub(crate) fn forget(&mut self) {
        self.shapes.clear();
    }
}

impl Glass {
    /// Let `surface` take pointer input only inside `rects` from its next
    /// commit on; everywhere else clicks fall through to what lies below.
    pub(crate) fn set_input_region<'a>(
        &self,
        surface: &WlSurface,
        rects: impl Iterator<Item = &'a crate::Rect>,
    ) {
        let Ok(region) = Region::new(&self.compositor) else {
            return;
        };
        for r in rects {
            add_zoomed(&region, (r.x, r.y, r.w, r.h));
        }
        surface.set_input_region(Some(region.wl_region()));
    }
}

/// Add a rectangle in the shell's pixels to a region in the compositor's.
fn add_zoomed(region: &Region, (x, y, w, h): (i32, i32, i32, i32)) {
    let zoom = crate::ui_zoom::current();
    let ((x, w), (y, h)) = (zoom.span(x, w), zoom.span(y, h));
    region.add(x, y, w, h);
}

/// The glass of the panels of a popup card drawn by
/// `popup_card::paint_card_panels_with_shadow` (`panels` are card-local;
/// the card sits inside the shadow margin).
pub(crate) fn popup_shapes<'a>(
    panels: &'a [crate::Rect],
    theme: &niwoe_config::ThemeConfig,
) -> impl Iterator<Item = GlassShape> + Clone + 'a {
    let pad = crate::POPUP_SHADOW_PAD;
    let r = crate::ui::tokens::surface_radius_from_config(theme, niwoe_config::ThemeSurface::Popup);
    panels.iter().map(move |panel| GlassShape {
        x: pad + panel.x,
        y: pad + panel.y,
        w: panel.w,
        h: panel.h,
        r,
    })
}

/// The glass of a whole popup card of `card_w`×`card_h`.
pub(crate) fn popup_card_shape(
    card_w: u32,
    card_h: u32,
    theme: &niwoe_config::ThemeConfig,
) -> std::iter::Once<GlassShape> {
    let pad = crate::POPUP_SHADOW_PAD;
    std::iter::once(GlassShape {
        x: pad,
        y: pad,
        w: card_w as i32,
        h: card_h as i32,
        r: crate::ui::tokens::surface_radius_from_config(theme, niwoe_config::ThemeSurface::Popup),
    })
}

/// The rectangles that make up a rounded shape: the straight middle plus a
/// one-pixel row per corner line.
fn shape_rects(shape: &GlassShape) -> impl Iterator<Item = (i32, i32, i32, i32)> + '_ {
    let GlassShape { x, y, w, h, r } = *shape;
    let r = r.clamp(0, w.min(h) / 2);
    let middle = std::iter::once((x, y + r, w, h - 2 * r));
    let corners = (0..r).flat_map(move |i| {
        let dy = r as f32 - i as f32 - 0.5;
        let inset = r - ((r * r) as f32 - dy * dy).max(0.0).sqrt().round() as i32;
        [
            (x + inset, y + i, w - 2 * inset, 1),
            (x + inset, y + h - 1 - i, w - 2 * inset, 1),
        ]
    });
    middle.chain(corners).filter(|&(_, _, w, h)| w > 0 && h > 0)
}

impl Dispatch<ExtBackgroundEffectManagerV1, ()> for NiwoeShell {
    fn event(
        state: &mut Self,
        _: &ExtBackgroundEffectManagerV1,
        event: ext_background_effect_manager_v1::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let ext_background_effect_manager_v1::Event::Capabilities { flags } = event {
            let blur = flags
                .into_result()
                .is_ok_and(|flags| flags.contains(Capability::Blur));
            tracing::info!("compositor background blur: {blur}");
            state.glass.blur = blur;
            state.update_glass(qh);
        }
    }
}

impl Dispatch<ExtBackgroundEffectSurfaceV1, ()> for NiwoeShell {
    fn event(
        _: &mut Self,
        _: &ExtBackgroundEffectSurfaceV1,
        _: ext_background_effect_surface_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_square_shape_is_one_rect() {
        let rects: Vec<_> = shape_rects(&GlassShape {
            x: 2,
            y: 3,
            w: 10,
            h: 8,
            r: 0,
        })
        .collect();
        assert_eq!(rects, vec![(2, 3, 10, 8)]);
    }

    #[test]
    fn rounded_corners_step_inwards() {
        let rects: Vec<_> = shape_rects(&GlassShape {
            x: 0,
            y: 0,
            w: 40,
            h: 30,
            r: 8,
        })
        .collect();
        assert_eq!(rects[0], (0, 8, 40, 14));
        // The first corner row is inset the most, rows near the middle least.
        assert!(rects[1].0 > rects[rects.len() - 2].0);
        assert_eq!(rects.len(), 1 + 2 * 8);
    }
}
