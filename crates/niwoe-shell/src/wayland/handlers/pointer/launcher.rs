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
            $shell.hub_pointer($qh, &$event.kind, local_pos, content_width, content_height);
            continue;
        }
    }};
}
