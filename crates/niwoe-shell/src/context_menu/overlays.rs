/// Draw the menu of the desktop, and its flyout when open, onto a BGRA canvas.
pub(crate) fn draw_desktop_overlay(
    canvas: &mut [u8],
    width: u32,
    height: u32,
    state: &DesktopContextMenuState,
    theme: &ThemeConfig,
) {
    let size = (width as i32, height as i32);
    // While the flyout is open its row stays lit.
    let hover = match state.submenu_open {
        true => Some(SETTINGS_ITEM_IDX),
        false => state.hover_idx,
    };
    let lit = hover.map(line_of);
    if let Some(menu) = desktop_plan().paint(&desktop_lines(), lit, theme, Ground::Glass) {
        blit_over(canvas, size, &menu, (state.x, state.y));
    }
    if !state.submenu_open {
        return;
    }
    let lit = state.submenu_hover_idx;
    if let Some(menu) = submenu_plan().paint(&submenu_lines(), lit, theme, Ground::Glass) {
        let x = state.x + MENU_WIDTH + SUBMENU_GAP;
        blit_over(canvas, size, &menu, (x, state.y));
    }
}

/// Alpha-composite a tiny_skia Pixmap (premultiplied RGBA) over a Wayland BGRA canvas.
/// The size and the place are logical.
pub(crate) fn blit_over(
    canvas: &mut [u8],
    (cw, ch): (i32, i32),
    pm: &Pixmap,
    (dx, dy): (i32, i32),
) {
    let scale = niwoe_ui::scale::current();
    let (cw, ch) = (scale.len(cw as u32) as i32, scale.len(ch as u32) as i32);
    let (dx, dy) = (scale.px(dx), scale.px(dy));
    let pw = pm.width() as i32;
    let ph = pm.height() as i32;
    let src = pm.pixels();
    for my in 0..ph {
        let cy = dy + my;
        if cy < 0 || cy >= ch {
            continue;
        }
        for mx in 0..pw {
            let cx = dx + mx;
            if cx < 0 || cx >= cw {
                continue;
            }
            let pi = (my * pw + mx) as usize;
            if pi >= src.len() {
                continue;
            }
            let px = src[pi];
            let a = px.alpha();
            if a == 0 {
                continue;
            }
            let ci = ((cy * cw + cx) * 4) as usize;
            if ci + 3 >= canvas.len() {
                continue;
            }
            // premultiplied src over straight-ish dst (BGRA). Preserve
            // alpha via SRC_OVER instead of forcing 255 — hardcoding 255
            // blew out the AA ring on every rounded corner, making them
            // look angular.
            let rp = px.red() as u32;
            let gp = px.green() as u32;
            let bp = px.blue() as u32;
            let inv = 255 - a as u32;
            let db = canvas[ci] as u32;
            let dg = canvas[ci + 1] as u32;
            let dr = canvas[ci + 2] as u32;
            let da = canvas[ci + 3] as u32;
            canvas[ci] = (bp + db * inv / 255).min(255) as u8;
            canvas[ci + 1] = (gp + dg * inv / 255).min(255) as u8;
            canvas[ci + 2] = (rp + dr * inv / 255).min(255) as u8;
            canvas[ci + 3] = (a as u32 + da * inv / 255).min(255) as u8;
        }
    }
}
