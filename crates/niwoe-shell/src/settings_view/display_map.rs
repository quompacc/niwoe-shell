/// The monitors as they stand, small. A click chooses one for the rows
/// below, dragging moves it.
struct DisplayMap {
    width: i32,
    height: i32,
    tiles: Vec<Box<dyn Widget>>,
}

struct DisplayTile {
    index: usize,
    rect: Rect,
    title: Box<str>,
    subtitle: Box<str>,
    selected: bool,
    dragged: bool,
}

/// How the map shows logical pixels: scaled by `factor`, then moved.
#[derive(Clone, Copy, Debug)]
pub(crate) struct MapFrame {
    pub(crate) factor: f32,
    x: f32,
    y: f32,
}

/// The outputs that are on, with their index in `outputs`.
pub(crate) fn placed_outputs(
    outputs: &[OutputWorkspaceState],
) -> Vec<(usize, crate::output_layout::Place)> {
    crate::display_settings::places_of(outputs)
        .into_iter()
        .enumerate()
        .take(DISPLAY_OUTPUT_MAX)
        .filter(|(_, place)| place.width > 0 && place.height > 0)
        .collect()
}

/// The picture's own size, inside its card.
fn display_map_size(content_width: u32) -> (i32, i32) {
    let c = SETTINGS_CHROME;
    let width = settings_group_width(content_width) - c.option_gap * 2;
    (width, c.display_map_max_height)
}

pub(crate) fn display_map_frame(
    placed: &[(usize, crate::output_layout::Place)],
    content_width: u32,
) -> MapFrame {
    let (width, height) = display_map_size(content_width);
    let (width, height) = (width as f32, height as f32);
    let pad = SETTINGS_CHROME.option_gap as f32;
    let edge = |f: fn(&crate::output_layout::Place) -> i32, start: i32, max: bool| {
        placed.iter().map(|(_, p)| f(p)).fold(start, |a, b| {
            if max {
                a.max(b)
            } else {
                a.min(b)
            }
        }) as f32
    };
    let (left, right) = (
        edge(|p| p.x, i32::MAX, false),
        edge(|p| p.x + p.width, i32::MIN, true),
    );
    let (top, bottom) = (
        edge(|p| p.y, i32::MAX, false),
        edge(|p| p.y + p.height, i32::MIN, true),
    );
    let factor = ((width - pad * 2.0) / (right - left).max(1.0))
        .min((height - pad * 2.0) / (bottom - top).max(1.0))
        .max(f32::MIN_POSITIVE);
    MapFrame {
        factor,
        x: (width - (right - left) * factor) / 2.0 - left * factor,
        y: (height - (bottom - top) * factor) / 2.0 - top * factor,
    }
}

/// The picture and the height it takes in its card.
fn build_display_map(ctx: &SettingsContentContext<'_>, chosen: usize) -> (Box<dyn Widget>, i32) {
    let placed = placed_outputs(ctx.output_workspaces);
    let frame = display_map_frame(&placed, ctx.content_w);
    let (width, height) = display_map_size(ctx.content_w);
    let gap = niwoe_tokens::Spacing::DEFAULT.xs;
    let mut tiles: Vec<Box<dyn Widget>> = Vec::new();
    let mut dragged = None;
    for (index, place) in placed {
        let output = &ctx.output_workspaces[index];
        let x = (place.x as f32 * frame.factor + frame.x).round() as i32;
        let y = (place.y as f32 * frame.factor + frame.y).round() as i32;
        let mut rect = Rect {
            x: x + gap / 2,
            y: y + gap / 2,
            width: ((place.width as f32 * frame.factor) as i32 - gap).max(1),
            height: ((place.height as f32 * frame.factor) as i32 - gap).max(1),
        };
        let drag = ctx.display_pages.drag.filter(|drag| drag.output == index);
        if let Some(drag) = drag {
            rect.x = (rect.x + drag.dx).clamp(0, (width - rect.width).max(0));
            rect.y = (rect.y + drag.dy).clamp(0, (height - rect.height).max(0));
        }
        let name = output.output_name.as_deref().unwrap_or_default();
        let tile = Box::new(DisplayTile {
            index,
            rect,
            title: t!("Display {number}", number = index + 1).into(),
            subtitle: if output.focused {
                t!("{name} · here", name = name).into()
            } else {
                name.into()
            },
            selected: index == chosen,
            dragged: drag.is_some(),
        });
        if drag.is_some() {
            dragged = Some(tile);
        } else {
            tiles.push(tile);
        }
    }
    // Above the others while it moves over them.
    tiles.extend(dragged.map(|tile| tile as Box<dyn Widget>));
    let map = DisplayMap {
        width,
        height,
        tiles,
    };
    let gap = SETTINGS_CHROME.option_gap;
    let around = Container::new(
        WidgetStyle {
            size: UiSize {
                width: ui_length((width + gap * 2) as f32),
                height: ui_length((height + gap) as f32),
            },
            padding: TaffyRect {
                left: ui_length(gap as f32),
                right: ui_length(gap as f32),
                top: ui_length(gap as f32),
                bottom: ui_length(0.0_f32),
            },
            ..Default::default()
        },
        vec![Box::new(map)],
    );
    (Box::new(around), height + gap)
}

impl Widget for DisplayMap {
    fn style(&self) -> WidgetStyle {
        WidgetStyle {
            size: UiSize {
                width: ui_length(self.width as f32),
                height: ui_length(self.height as f32),
            },
            ..Default::default()
        }
    }

    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, _: WidgetState) {
        if let Some(path) = rounded_rect_path(area, theme.radius.sm) {
            paint_fill(canvas, &path, theme.palette.surface);
            paint_border(
                canvas,
                &path,
                theme.palette.border_subtle(),
                niwoe_tokens::Controls::BORDER as f32,
            );
        }
    }

    fn children(&self) -> &[Box<dyn Widget>] {
        &self.tiles
    }
}

impl Widget for DisplayTile {
    fn id(&self) -> Option<&'static str> {
        DISPLAY_SELECT_IDS.get(self.index).copied()
    }

    fn style(&self) -> WidgetStyle {
        WidgetStyle {
            position: niwoe_ui::Position::Absolute,
            inset: TaffyRect {
                left: ui_length(self.rect.x as f32),
                top: ui_length(self.rect.y as f32),
                ..WidgetStyle::default().inset
            },
            size: UiSize {
                width: ui_length(self.rect.width as f32),
                height: ui_length(self.rect.height as f32),
            },
            ..Default::default()
        }
    }

    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, state: WidgetState) {
        let p = theme.palette;
        let base = if self.selected {
            Interaction::DEFAULT.selected_tint(p.surface_alt)
        } else {
            p.surface_alt
        };
        let color = match state {
            WidgetState::Idle => base,
            WidgetState::Hovered => Interaction::DEFAULT.hover(base),
            WidgetState::Pressed => Interaction::DEFAULT.pressed(base),
        };
        if let Some(path) = rounded_rect_path(area, theme.radius.sm) {
            if self.dragged {
                // Glass would show the text of the monitor below.
                let ground = crate::glass_kit::with_alpha(p.background, u8::MAX);
                paint_fill(canvas, &path, ground);
            }
            paint_fill(canvas, &path, color);
            let border = if self.selected {
                p.accent
            } else {
                p.border_subtle()
            };
            paint_border(
                canvas,
                &path,
                border,
                niwoe_tokens::Controls::BORDER as f32,
            );
        }
        let pad = niwoe_tokens::Spacing::DEFAULT.sm;
        let text = Rect {
            x: area.x + pad,
            width: (area.width - pad * 2).max(0),
            ..area
        };
        if area.height >= niwoe_tokens::Controls::MIN_HEIGHT {
            niwoe_ui::effect::paint_text_pair(
                canvas,
                text,
                &self.title,
                &self.subtitle,
                p.text,
                p.text_dim,
            );
        }
    }
}
