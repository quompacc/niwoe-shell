macro_rules! handle_overlays_and_desktop_pointer {
    ($shell:ident, $qh:ident, $event:ident) => {{
        if $shell.is_catcher(&$event.surface) {
            if matches!($event.kind, PointerEventKind::Press { .. }) {
                $shell.close_bar_menus($qh);
            }
            continue;
        }
        $shell.seat.pointer_surface = if &$event.surface == $shell.surfaces.desktop_menu.layer.wl_surface() {
            SurfaceKind::DesktopMenu
        } else if $shell.screens.iter().any(|s| s.has_desktop(&$event.surface)) {
            SurfaceKind::Desktop
        } else if $shell.screens.iter().any(|s| s.has_bar(&$event.surface)) {
            SurfaceKind::Panel
        } else if &$event.surface == $shell.surfaces.launcher.layer.wl_surface() {
            SurfaceKind::Launcher
        } else if &$event.surface == $shell.surfaces.calendar.layer.wl_surface() {
            SurfaceKind::Calendar
        } else if &$event.surface == $shell.surfaces.workspace.layer.wl_surface() {
            SurfaceKind::WorkspacePopup
        } else if &$event.surface == $shell.surfaces.network.layer.wl_surface() {
            SurfaceKind::NetworkPopup
        } else if $shell
            .page
            .window()
            .is_some_and(|page| page.window.wl_surface() == &$event.surface)
        {
            SurfaceKind::Page
        } else {
            SurfaceKind::None
        };
        $shell.seat.pointer_position = $event.position;
        $shell.seat.pointer_output = $shell.output_of(&$event.surface);
        if matches!($event.kind, PointerEventKind::Press { .. })
            && matches!(
                $shell.seat.pointer_surface,
                SurfaceKind::Panel | SurfaceKind::Desktop
            )
        {
            $shell.enter_clicked_screen($qh);
        }

        // A press anywhere but on the desktop menu closes it; the press
        // still does what it does there (a right click on the desktop
        // opens the menu again at the new place).
        if $shell.desktop_menu.open
            && $shell.seat.pointer_surface != SurfaceKind::DesktopMenu
            && matches!($event.kind, PointerEventKind::Press { .. })
        {
            $shell.close_desktop_menu();
        }

        // A press on the desktop or the hub also ends the calendar and the
        // workspace popup (the bar does so in its own click handling).
        if matches!($event.kind, PointerEventKind::Press { .. })
            && matches!(
                $shell.seat.pointer_surface,
                SurfaceKind::Desktop | SurfaceKind::Launcher | SurfaceKind::Page
            )
            && ($shell.calendar.open || $shell.workspace_popup.open)
        {
            $shell.close_calendar_popup(crate::wayland::CommitReason::Input);
            $shell.close_workspace_popup(crate::wayland::CommitReason::Input);
            $shell.draw_panel($qh, RepaintReason::Pointer);
        }

        if $shell.seat.pointer_surface == SurfaceKind::Page {
            $shell.page_pointer($qh, $event);
            continue;
        }

        // Toasts and the history take clicks only on their cards (input
        // region); they act in place and leave the other popups alone.
        if &$event.surface == $shell.surfaces.notification.layer.wl_surface() {
            if let PointerEventKind::Press { button: 0x110, .. } = $event.kind {
                $shell.handle_notification_click($qh, $event.position.0, $event.position.1);
            }
            continue;
        }

        // Wi-Fi password modal grabs the input focus while open; route its
        // pointer events directly and skip the rest of the surface cascade.
        if &$event.surface == $shell.surfaces.wifi_modal.layer.wl_surface() {
            if $shell.wifi_modal.open {
                $shell.handle_wifi_modal_pointer($qh, $event);
            }
            continue;
        }

        if let PointerEventKind::Leave { .. } = $event.kind {
            $shell.seat.pointer_position = (-1.0, -1.0);
            match $shell.seat.pointer_surface {
                SurfaceKind::Panel => {
                    $shell.taskbar_pointer($qh, $event);
                    let mut left = false;
                    for screen in &mut $shell.screens {
                        left |= screen.hover.take().is_some();
                    }
                    if left {
                        $shell.draw_panel($qh, RepaintReason::Pointer);
                    }
                }
                SurfaceKind::Launcher => {
                    if $shell.launcher.hub_hovered.take().is_some() {
                        $shell.draw_launcher($qh, RepaintReason::Pointer)
                    }
                }
                SurfaceKind::WorkspacePopup => {
                    if $shell.workspace_popup.hover_idx.take().is_some() {
                        $shell.draw_workspace_popup($qh, RepaintReason::Pointer)
                    }
                }
                SurfaceKind::NetworkPopup => {}
                SurfaceKind::DesktopMenu => {
                    let hover_changed = $shell
                        .desktop_menu.context
                        .as_mut()
                        .and_then(|menu| menu.hover_idx.take())
                        .is_some();
                    if hover_changed {
                        $shell.draw_desktop_menu($qh, RepaintReason::Pointer);
                    }
                }
                SurfaceKind::Desktop
                | SurfaceKind::Calendar
                | SurfaceKind::Page
                | SurfaceKind::None => {}
            }
            $shell.seat.pointer_surface = SurfaceKind::None;
            continue;
        }

        // A right click on the shell's desktop surface opens its menu.
        if $shell.seat.pointer_surface == SurfaceKind::Desktop {
            if let PointerEventKind::Press {
                button: 0x111, // BTN_RIGHT
                ..
            } = $event.kind
            {
                $shell.open_desktop_context_menu($event.position.0 as i32, $event.position.1 as i32);
                $shell.draw_desktop_menu($qh, RepaintReason::Pointer);
            }
            continue;
        }

        if $shell.seat.pointer_surface == SurfaceKind::DesktopMenu {
            if matches!(
                $event.kind,
                PointerEventKind::Motion { .. } | PointerEventKind::Enter { .. }
            ) {
                let pad = crate::POPUP_SHADOW_PAD as f64;
                let (ox, oy) = $shell.desktop_menu_origin();
                let (px, py) = (
                    $event.position.0 - ox as f64 - pad,
                    $event.position.1 - oy as f64 - pad,
                );
                // Wider hover region (main menu → gap → flyout) keeps
                // submenu_open sticky across the visual gap. Narrow
                // region is still used for the actual flyout click hit.
                let in_hover_region = context_menu::is_in_submenu_hover_region(px);
                let in_submenu = context_menu::is_in_submenu_area(px);
                let new_hover = if in_hover_region {
                    Some(context_menu::SETTINGS_ITEM_IDX)
                } else {
                    context_menu::desktop_hit_item_local(px, py)
                };
                let new_sub_hover = if in_submenu {
                    context_menu::submenu_hit_item_local(px, py)
                } else {
                    None
                };
                let want_submenu = new_hover == Some(context_menu::SETTINGS_ITEM_IDX);

                let (changed, submenu_toggled) =
                    if let Some(ref mut menu) = $shell.desktop_menu.context {
                        let mut ch = false;
                        let toggled = want_submenu != menu.submenu_open;
                        if new_hover != menu.hover_idx {
                            menu.hover_idx = new_hover;
                            ch = true;
                        }
                        if new_sub_hover != menu.submenu_hover_idx {
                            menu.submenu_hover_idx = new_sub_hover;
                            ch = true;
                        }
                        if toggled {
                            menu.submenu_open = want_submenu;
                            ch = true;
                        }
                        (ch, toggled)
                    } else {
                        (false, false)
                    };

                if submenu_toggled {
                    let submenu_open = $shell
                        .desktop_menu.context
                        .as_ref()
                        .is_some_and(|m| m.submenu_open);
                    $shell.resize_desktop_menu_surface(submenu_open);
                }
                if changed {
                    $shell.draw_desktop_menu($qh, RepaintReason::Pointer);
                }
                continue;
            }

            if let PointerEventKind::Press { button: 0x110, .. } = $event.kind {
                let pad = crate::POPUP_SHADOW_PAD as f64;
                let (ox, oy) = $shell.desktop_menu_origin();
                let (px, py) = (
                    $event.position.0 - ox as f64 - pad,
                    $event.position.1 - oy as f64 - pad,
                );
                let open = $shell
                    .desktop_menu.context
                    .as_ref()
                    .is_some_and(|m| m.submenu_open);
                let selection = context_menu::desktop_selection(open, px, py);
                if selection == Some(context_menu::DesktopSelection::OpenSettings) {
                    if let Some(menu) = $shell.desktop_menu.context.as_mut() {
                        menu.submenu_open = true;
                        menu.hover_idx = Some(context_menu::SETTINGS_ITEM_IDX);
                        menu.submenu_hover_idx = Some(0);
                    }
                    $shell.resize_desktop_menu_surface(true);
                    $shell.draw_desktop_menu($qh, RepaintReason::Pointer);
                    continue;
                }
                $shell.close_desktop_menu();
                match selection {
                    Some(context_menu::DesktopSelection::Sub(sub)) => {
                        $shell.handle_settings_sub_action($qh, sub)
                    }
                    Some(context_menu::DesktopSelection::Main(action)) => {
                        $shell.handle_desktop_context_menu_action($qh, action)
                    }
                    _ => {}
                }
                continue;
            }

            // A right click beside the menu moves it there (it stays mapped:
            // an unmap would hand the focus back and close it again).
            if let PointerEventKind::Press { button: 0x111, .. } = $event.kind {
                $shell.open_desktop_context_menu($event.position.0 as i32, $event.position.1 as i32);
                $shell.draw_desktop_menu($qh, RepaintReason::Pointer);
                continue;
            }
        }
    }};
}
