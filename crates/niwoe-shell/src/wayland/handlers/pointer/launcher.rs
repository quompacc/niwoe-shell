macro_rules! handle_launcher_pointer {
    ($shell:ident, $qh:ident, $event:ident) => {{
        if $shell.seat.pointer_surface == SurfaceKind::Launcher {
            if !$shell.launcher.state.open {
                if let PointerEventKind::Press { button: 0x110, .. } = $event.kind {
                    $shell.press_after_hub($qh, $event.position);
                }
                continue;
            }
            let (content_width, content_height) = $shell.launcher_content_size();
            // Translate to content-buffer coordinates first.
            // In fullscreen mode the launcher surface covers the full screen but
            // draw_overlay / hit tests operate on the fitted content
            // buffer, so we need coords relative to that buffer, not the surface.
            // A click outside the visual area is discarded early.
            let local_pos = if $shell.launcher.is_fullscreen {
                let (px, py) = $event.position;
                let vx = $shell.launcher.visual_x as f64;
                let vy = $shell.launcher.visual_y as f64;
                let (fitted_width, fitted_height) = $shell.launcher_fitted_size();
                let (lw, lh) = (fitted_width as f64, fitted_height as f64);
                if px < vx || px >= vx + lw || py < vy || py >= vy + lh {
                    if matches!($event.kind, PointerEventKind::Release { .. })
                        && ($shell.settings.volume_drag.take().is_some()
                            || $shell.drop_panel_part($qh)
                            || $shell.settings.display_pages.drag.take().is_some())
                    {
                        $shell.draw_launcher($qh, RepaintReason::Pointer);
                    }
                    if let PointerEventKind::Press { button: 0x111, .. } = $event.kind {
                        $shell.close_launcher_after_launch($qh, RepaintReason::Pointer);
                    }
                    if let PointerEventKind::Press { button: 0x110, .. } = $event.kind {
                        // A bar button under the Hub acts on the same press.
                        let below = $shell.bar_action_below_hub(px, py);
                        if !below.as_ref().is_some_and(crate::wayland::state::keeps_the_hub) {
                            $shell.close_launcher_after_launch($qh, RepaintReason::Pointer);
                        }
                        if let Some(action) = below {
                            $shell.handle_panel_click($qh, action);
                        }
                    }
                    continue;
                }
                (
                    (px - vx) * content_width as f64 / lw,
                    (py - vy) * content_height as f64 / lh,
                )
            } else {
                $event.position
            };

            if $shell.control_center_visible()
                && matches!($event.kind, PointerEventKind::Press { .. })
            {
                $shell.settings.control_center_nav = Default::default();
                $shell.launcher.dirty = true;
            }

            if $shell.window_picker_pointer(
                $qh,
                &$event.kind,
                local_pos,
                content_width,
                content_height,
            ) {
                continue;
            }
            if $shell.welcome_pointer($qh, &$event.kind, local_pos) {
                continue;
            }
            if $shell.hub_pointer($qh, &$event.kind, local_pos, content_width, content_height) {
                continue;
            }
            // ── Step 0: Context-menu left-click — before the widget tree so clicking
            //    a menu item does not also fire the underlying tile.
            if let PointerEventKind::Press { button: 0x110, .. } = $event.kind {
                if let Some(cm) = $shell.launcher.context_menu.take() {
                    let items = context_menu::item_list(
                        cm.is_terminal,
                        cm.is_pinned,
                        cm.running_window_id.is_some(),
                    );
                    let n = items.len();
                    if let Some(idx) = context_menu::hit_item(&cm, n, local_pos.0, local_pos.1) {
                        let action = items[idx].1;
                        $shell.handle_context_menu_action($qh, action, &cm);
                        $shell.draw_launcher($qh, RepaintReason::Pointer);
                        continue;
                    }
                    // Click outside menu: dismiss and fall through to widget tree.
                    $shell.draw_launcher($qh, RepaintReason::Pointer);
                }
            }

            // ── Step 2: Context-menu hover tracking.
            if let PointerEventKind::Motion { .. } = $event.kind {
                if let Some(ref mut cm) = $shell.launcher.context_menu {
                    let items = context_menu::item_list(
                        cm.is_terminal,
                        cm.is_pinned,
                        cm.running_window_id.is_some(),
                    );
                    let n = items.len();
                    let new_hover = context_menu::hit_item(cm, n, local_pos.0, local_pos.1);
                    if new_hover != cm.hover_idx {
                        cm.hover_idx = new_hover;
                        $shell.draw_launcher($qh, RepaintReason::Pointer);
                    }
                }
            }

            // ── Step 3: Right-click — open context menu for app under cursor.
            if let PointerEventKind::Press { button: 0x111, .. } = $event.kind {
                $shell.launcher.context_menu = None;
                // Fall through to widget tree for settings right-click
                let tree = if $shell.launcher.settings_open || $shell.store.open {
                    $shell.settings_widget_tree(content_width, content_height)
                } else {
                    return;
                };
                let pixel_size = niwoe_ui::PixelSize {
                    width: content_width,
                    height: content_height,
                };
                if let Ok(layout) = niwoe_ui::compute_layout(&*tree, pixel_size) {
                    let pos = niwoe_ui::PointerPosition {
                        x: local_pos.0 as i32,
                        y: local_pos.1 as i32,
                    };
                    if let Some(path) = niwoe_ui::hit_test(&layout, pos) {
                        if let Some(widget) =
                            crate::widget_traversal::find_widget_at_path(&*tree, &path)
                        {
                            if let Some(exec) = widget.launch_exec() {
                                let app = $shell
                                    .launcher
                                    .state
                                    .apps
                                    .iter()
                                    .find(|a| a.program == exec);
                                let app_name: Box<str> =
                                    app.map(|a| a.name.as_str()).unwrap_or(exec).into();
                                let is_terminal = app.map(|a| a.terminal).unwrap_or(false);
                                let exec_str: Box<str> = exec.into();
                                let is_pinned = $shell
                                    .bar
                                    .pinned_apps
                                    .iter()
                                    .any(|p| p.program == exec_str.as_ref());
                                let running_window_id = $shell
                                    .compositor
                                    .windows
                                    .iter()
                                    .find(|w| {
                                        w.app_id
                                            .as_deref()
                                            .map(|a| {
                                                a.eq_ignore_ascii_case(&exec_str)
                                                    || a.to_lowercase()
                                                        .contains(&exec_str.to_lowercase())
                                            })
                                            .unwrap_or(false)
                                    })
                                    .map(|w| w.id.clone());
                                let is_running = running_window_id.is_some();
                                let items =
                                    context_menu::item_list(is_terminal, is_pinned, is_running);
                                let (mx, my) = context_menu::clamp_position(
                                    local_pos.0 as i32,
                                    local_pos.1 as i32,
                                    items.len(),
                                    content_width as i32,
                                    content_height as i32,
                                );
                                $shell.launcher.context_menu =
                                    Some(context_menu::ContextMenuState {
                                        x: mx,
                                        y: my,
                                        app_name,
                                        exec: exec_str,
                                        is_terminal,
                                        is_pinned,
                                        running_window_id,
                                        hover_idx: None,
                                    });
                                $shell.draw_launcher($qh, RepaintReason::Pointer);
                            }
                        }
                    }
                }
                continue;
            }

            if $shell.launcher.settings_open || $shell.store.open {
                if let PointerEventKind::Axis { vertical, .. } = &$event.kind {
                    $shell.scroll_settings($qh, (vertical.discrete, vertical.absolute));
                    continue;
                }
                if let Some(ev) = translate_pointer_event(&$event.kind, local_pos) {
                    // What is below does not matter while a monitor moves.
                    let moves = matches!(ev, niwoe_ui::Event::PointerMove { .. });
                    if moves
                        && ($shell.drag_output($qh, &ev, None)
                            || $shell.drag_volume($qh, &ev, None)
                            || $shell.drag_panel_part($qh, &ev, None))
                    {
                        continue;
                    }
                    let tree = { $shell.settings_widget_tree(content_width, content_height) };
                    let pixel_size = niwoe_ui::PixelSize {
                        width: content_width,
                        height: content_height,
                    };
                    let layout = niwoe_ui::compute_layout(&*tree, pixel_size);
                    match layout {
                        Ok(layout) => {
                            let pos = niwoe_ui::PointerPosition {
                                x: local_pos.0 as i32,
                                y: local_pos.1 as i32,
                            };
                            let path = niwoe_ui::hit_test(&layout, pos);
                            let over = path
                                .as_ref()
                                .and_then(|path| {
                                    crate::widget_traversal::find_widget_at_path(&*tree, path)
                                })
                                .and_then(|widget| widget.id());
                            if $shell.drag_output($qh, &ev, over) {
                                continue;
                            }
                            let held = over.and_then(|id| {
                                crate::widget_traversal::focus_targets(&*tree, &layout, pixel_size)
                                    .into_iter()
                                    .find(|(other, _)| *other == id)
                            });
                            if $shell.drag_volume($qh, &ev, held)
                                || $shell.drag_panel_part($qh, &ev, held)
                            {
                                continue;
                            }
                            let clicked_path = super::pointer_state::detect_click(
                                $shell.settings.preview_widget_state.as_ref(),
                                &ev,
                                path.as_ref(),
                            );
                            let new_state = super::pointer_state::apply_pointer_event(
                                $shell.settings.preview_widget_state.clone(),
                                &ev,
                                path,
                            );
                            if new_state != $shell.settings.preview_widget_state {
                                $shell.settings.preview_widget_state = new_state;
                                $shell.draw_launcher($qh, RepaintReason::Pointer);
                            }
                            if let Some(clicked_path) = clicked_path {
                                if let Some(widget) = crate::widget_traversal::find_widget_at_path(
                                    &*tree,
                                    &clicked_path,
                                ) {
                                    if let Some(action) =
                                        widget.id().and_then(crate::widget_action::action_for_id)
                                    {
                                        $shell.dispatch_widget_action($qh, action);
                                    } else if let Some(exec) = widget.launch_exec() {
                                        $shell.dispatch_widget_action(
                                            $qh,
                                            crate::widget_action::WidgetAction::LaunchExec(
                                                exec.to_string(),
                                            ),
                                        );
                                    } else if let Some((program, args)) = widget.launch_info() {
                                        $shell.dispatch_widget_action(
                                            $qh,
                                            crate::widget_action::WidgetAction::LaunchApp {
                                                program: program.to_string(),
                                                args: args.to_vec(),
                                            },
                                        );
                                    }
                                }
                            }
                        }
                        Err(e) => {
                            tracing::warn!("launcher layout failed: {:?}", e);
                        }
                    }
                }
            } // end launcher_settings_open
            continue;
        }
    }};
}
