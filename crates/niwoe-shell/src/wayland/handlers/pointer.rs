use smithay_client_toolkit::{
    seat::pointer::{PointerEvent, PointerEventKind, PointerHandler},
    shell::WaylandSurface,
};
use wayland_client::{protocol::wl_pointer, Connection, QueueHandle};

use crate::{
    audio_popup, context_menu,
    network_popup::popup_hit_test,
    status_notifier_popup,
    wayland::{RepaintReason, SurfaceKind},
    workspaces,
};

use super::{
    pointer_translate::{translate_pointer_event, workspace_click_activation},
    NiwoeShell,
};

include!("pointer/overlays_and_desktop.rs");
include!("pointer/launcher.rs");
include!("pointer/panel_and_popups.rs");

impl PointerHandler for NiwoeShell {
    fn pointer_frame(
        &mut self,
        _conn: &Connection,
        qh: &QueueHandle<Self>,
        _pointer: &wl_pointer::WlPointer,
        events: &[PointerEvent],
    ) {
        for event in events {
            let event = &PointerEvent {
                position: crate::ui_zoom::current().point(event.position),
                ..event.clone()
            };
            // Hit tests lay out as the draw did: at the surface's scale.
            let _scale = niwoe_ui::scale::enter(self.scale_of(&event.surface));
            handle_overlays_and_desktop_pointer!(self, qh, event);
            handle_launcher_pointer!(self, qh, event);
            handle_panel_and_popups_pointer!(self, qh, event);
        }
        self.seat.pointer_output = None;
        self.sync_panel_open_state(qh);
    }
}

impl NiwoeShell {
    /// The entry of an open tray or program menu under the pointer.
    fn hover_bar_menu(&mut self, qh: &QueueHandle<Self>, event: &PointerEvent) {
        let pad = crate::POPUP_SHADOW_PAD;
        let height = self.tray.menu_height.saturating_sub(2 * pad as u32);
        let crate::wayland::shared_popup::SharedPopup::StatusNotifierMenu(menu) =
            &mut self.shared_popup
        else {
            return;
        };
        let (x, y) = (
            event.position.0 - f64::from(pad),
            event.position.1 - f64::from(pad),
        );
        let hovered = status_notifier_popup::hit_item(&menu.entries, height, x, y);
        if menu.hovered != hovered {
            menu.hovered = hovered;
            self.draw_status_notifier_menu(qh, RepaintReason::Pointer);
        }
    }

    /// The bar's control under the pointer takes its hovered or pressed look.
    fn hover_bar(&mut self, qh: &QueueHandle<Self>, event: &PointerEvent) {
        let Some(input) = translate_pointer_event(&event.kind, event.position) else {
            return;
        };
        let Some(index) = self.screens.iter().position(|s| s.has_bar(&event.surface)) else {
            return;
        };
        let screen = &self.screens[index];
        let window_entries = self.panel_window_entries(self.compositor.view(&screen.name));
        // The screenshot icon does not change the layout.
        let tree = crate::panel_view::build_panel_widget_tree(
            self.panel_inputs(screen, &window_entries, None),
            &crate::ui::tokens::theme_from_config(&self.theme),
        );
        let size = niwoe_ui::PixelSize {
            width: screen.panel.width,
            height: crate::bar_place::surface_height(),
        };
        let Ok(layout) = niwoe_ui::compute_layout(&*tree, size) else {
            return;
        };
        let position = niwoe_ui::PointerPosition {
            x: event.position.0 as i32,
            y: event.position.1 as i32,
        };
        let path = niwoe_ui::hit_test(&layout, position);
        let hover = super::pointer_state::apply_pointer_event(screen.hover.clone(), &input, path);
        if hover != screen.hover {
            self.screens[index].hover = hover;
            self.draw_panel(qh, RepaintReason::Pointer);
        }
    }
}
