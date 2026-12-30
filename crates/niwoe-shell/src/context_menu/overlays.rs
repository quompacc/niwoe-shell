/// The rows of a menu, and what its icon column holds (empty: none).
pub(crate) struct MenuRows<'a> {
    pub(crate) items: &'a [&'a str],
    pub(crate) icons: &'a [Symbol],
    /// The row that opens a flyout: an arrow at its end.
    pub(crate) flyout: Option<usize>,
    /// The last row stands apart, under a line.
    pub(crate) separated: bool,
}

/// What a menu lies on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ground {
    /// The blurred picture: glass like every card of the shell.
    Glass,
    /// Another card, which must not show through.
    Card,
}

/// Render the menu of a program over the Hub onto the BGRA `canvas`.
pub(crate) fn draw_overlay(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    state: &ContextMenuState,
    rows: MenuRows<'_>,
    theme_config: &ThemeConfig,
) {
    let size = (MENU_WIDTH, menu_height(rows.items.len()));
    let place = (state.x, state.y);
    let menu = paint_menu(size, &rows, state.hover_idx, theme_config, Ground::Card);
    if let Some(menu) = menu {
        blit_over(canvas, canvas_w as i32, canvas_h as i32, &menu, place.0, place.1);
    }
}

/// One menu with its rows, `size` large.
fn paint_menu(
    size: (i32, i32),
    rows: &MenuRows<'_>,
    hover: Option<usize>,
    theme_config: &ThemeConfig,
    ground: Ground,
) -> Option<Pixmap> {
    let area = Rect {
        x: 0,
        y: 0,
        width: size.0,
        height: size.1,
    };
    let len = |v: i32| niwoe_ui::scale::len(v as u32);
    let mut pixmap = Pixmap::new(len(size.0), len(size.1))?;
    let pm = &mut pixmap.as_mut();
    let p = palette_from_config(theme_config);
    let line = niwoe_tokens::FileDialog::selected(p);
    let surface = niwoe_config::ThemeSurface::Popup;
    let radius = crate::ui::tokens::surface_radius_from_config(theme_config, surface);
    match ground {
        Ground::Glass => crate::glass_card::paint_glass(pm, area, radius, theme_config, surface),
        Ground::Card => niwoe_ui::effect::paint_button_ground(pm, area, radius, p.surface_alt, line),
    }

    let apart = rows.separated.then(|| rows.items.len().saturating_sub(1));
    for (i, label) in rows.items.iter().enumerate() {
        let below = apart.is_some_and(|last| i >= last);
        let row = Rect {
            x: ROW_INSET,
            y: VPAD + i as i32 * ITEM_H + if below { RULE } else { 0 },
            width: size.0 - 2 * ROW_INSET,
            height: ITEM_H,
        };
        if apart == Some(i) {
            let rule = Rect {
                x: PADDING_X,
                y: row.y - RULE / 2 - 1,
                width: size.0 - 2 * PADDING_X,
                height: 1,
            };
            crate::glass_kit::fill(pm, rule, line, 0);
        }
        if let Some(fill) = p.state_fill(false, hover == Some(i), false) {
            crate::glass_kit::fill(pm, row, fill, niwoe_tokens::Radius::DEFAULT.md);
        }
        let mut x = PADDING_X;
        if let Some(icon) = rows.icons.get(i).copied() {
            let y = row.y + (ITEM_H - ICON) / 2;
            crate::glass_kit::draw_symbol(pm, icon, x, y, ICON, p.text_dim);
            x += ICON + ICON_GAP;
        }
        crate::glass_kit::text_at(pm, label, x, row, FONT_SIZE, p.text);
        if rows.flyout == Some(i) {
            let (x, y) = (size.0 - PADDING_X - ICON, row.y + (ITEM_H - ICON) / 2);
            let sign = Symbol::ChevronRight;
            crate::glass_kit::draw_symbol(pm, sign, x, y, ICON, p.text_dim);
        }
    }
    Some(pixmap)
}

/// Render the desktop context menu (main + optional settings flyout) onto BGRA `canvas`.
pub(crate) fn draw_desktop_overlay(
    canvas: &mut [u8],
    canvas_w: u32,
    canvas_h: u32,
    state: &DesktopContextMenuState,
    items: &[(&str, DesktopContextMenuAction)],
    theme_config: &ThemeConfig,
) {
    let (width, height) = (canvas_w as i32, canvas_h as i32);
    let icons: Vec<Symbol> = items.iter().map(|(_, a)| icon_for_desktop(*a)).collect();
    let labels: Vec<&str> = items.iter().map(|(label, _)| *label).collect();
    // While the flyout is open its row stays lit.
    let hover = match state.submenu_open {
        true => Some(SETTINGS_ITEM_IDX),
        false => state.hover_idx,
    };
    let rows = MenuRows {
        items: &labels,
        icons: &icons,
        flyout: Some(SETTINGS_ITEM_IDX),
        separated: true,
    };
    let size = (MENU_WIDTH, menu_height(items.len()));
    if let Some(menu) = paint_menu(size, &rows, hover, theme_config, Ground::Glass) {
        blit_over(canvas, width, height, &menu, state.x, state.y);
    }
    if !state.submenu_open {
        return;
    }
    let labels: Vec<&str> = submenu_items().iter().map(|(label, _)| *label).collect();
    let rows = MenuRows {
        items: &labels,
        icons: &[],
        flyout: None,
        separated: false,
    };
    let size = (SUBMENU_WIDTH, submenu_height());
    let hover = state.submenu_hover_idx;
    if let Some(menu) = paint_menu(size, &rows, hover, theme_config, Ground::Glass) {
        let x = state.x + MENU_WIDTH + SUBMENU_GAP;
        blit_over(canvas, width, height, &menu, x, state.y);
    }
}

/// Alpha-composite a tiny_skia Pixmap (premultiplied RGBA) over a Wayland BGRA canvas.
/// `cw`×`ch` and the place are logical.
fn blit_over(canvas: &mut [u8], cw: i32, ch: i32, pm: &Pixmap, dx: i32, dy: i32) {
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
