// The bar at the bottom (DESIGN.md, "Leiste"): one island from side to
// side, one symbol per program. Glass, shadow and all other buttons are
// those of the bar at the top.

const T: niwoe_tokens::Taskbar = niwoe_tokens::Taskbar::DEFAULT;

/// A mark `width` wide at the lower edge of a lit button.
fn paint_mark(canvas: &mut PixmapMut<'_>, area: Rect, width: i32, color: Color) {
    let mark = Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y + area.height - T.task_inset - T.mark_height,
        width,
        height: T.mark_height,
    };
    if let Some(path) = rounded_rect_path(mark, T.mark_height / 2) {
        paint_fill(canvas, &path, color);
    }
}

/// How a program stands, told by the mark under its symbol and not by
/// colour alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TaskState {
    /// Pinned, not running.
    Idle,
    /// Runs on another workspace only.
    Elsewhere,
    Running,
    /// More than one window here.
    Several,
    Active,
    /// A window of it opened while the user was busy elsewhere.
    Waiting,
}

impl TaskState {
    fn of(task: &crate::tasks::Task) -> Self {
        if task.waiting.is_some() {
            return Self::Waiting;
        }
        let hidden = task.elsewhere.len() + task.away.len();
        match (task.active, task.here.len(), hidden) {
            (Some(_), ..) => Self::Active,
            (None, 0, 0) => Self::Idle,
            (None, 0, _) => Self::Elsewhere,
            (None, 1, _) => Self::Running,
            (None, ..) => Self::Several,
        }
    }
}

/// Where a program's button is lit.
fn task_veil(area: Rect) -> Rect {
    Rect {
        x: area.x + T.task_inset / 2,
        y: area.y + T.task_inset,
        width: area.width - 2 * (T.task_inset / 2),
        height: area.height - 2 * T.task_inset,
    }
}

struct TaskButton {
    index: usize,
    icon: Option<Pixmap>,
    state: TaskState,
}

impl TaskButton {
    fn new(tasks: &[crate::tasks::Task], index: usize, icons: &IconCache) -> Self {
        let task = &tasks[index];
        let size = T.task_icon_size as u32;
        let icon = task.icon.as_deref();
        Self {
            index,
            icon: icon.and_then(|name| crate::output_scale::icon(icons, name, size)),
            state: TaskState::of(task),
        }
    }
}

impl Widget for TaskButton {
    fn task_idx(&self) -> Option<usize> {
        Some(self.index)
    }

    fn style(&self) -> WidgetStyle {
        WidgetStyle {
            size: UiSize {
                width: ui_length(T.task_width as f32),
                height: ui_length(PANEL_H as f32),
            },
            flex_shrink: 0.0,
            ..Default::default()
        }
    }

    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, state: WidgetState) {
        let active = self.state == TaskState::Active;
        paint_state(task_veil(area), T.task_radius, canvas, theme, state, active);
        let size = T.task_icon_size;
        match &self.icon {
            Some(icon) => paint_icon(canvas, icon, area, size as u32),
            None => crate::glass_kit::draw_symbol(
                canvas,
                niwoe_ui::effect::Symbol::App,
                area.x + (area.width - size) / 2,
                area.y + (area.height - size) / 2,
                size,
                theme.palette.text,
            ),
        }
        let quiet = theme.palette.text_dim;
        match self.state {
            TaskState::Idle => {}
            TaskState::Active => paint_mark(canvas, area, T.mark_active, theme.palette.accent),
            TaskState::Waiting => paint_mark(canvas, area, T.mark_active, theme.palette.warning),
            TaskState::Elsewhere => paint_mark(canvas, area, T.mark_dot, quiet),
            TaskState::Running => paint_mark(canvas, area, T.mark_width, quiet),
            TaskState::Several => {
                let step = (T.mark_width + T.mark_dot) / 2;
                for x in [-step, step] {
                    let part = Rect {
                        x: area.x + x / 2,
                        ..area
                    };
                    paint_mark(canvas, part, T.mark_width / 2, quiet);
                }
            }
        }
    }
}

/// Opens the Hub, which lists every window, when not all programs fit.
struct MoreTasks {
    hidden: usize,
}

impl Widget for MoreTasks {
    fn id(&self) -> Option<&'static str> {
        Some("panel-more")
    }

    fn style(&self) -> WidgetStyle {
        WidgetStyle {
            size: UiSize {
                width: ui_length(T.task_width as f32),
                height: ui_length(PANEL_H as f32),
            },
            flex_shrink: 0.0,
            ..Default::default()
        }
    }

    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, state: WidgetState) {
        paint_state(task_veil(area), T.task_radius, canvas, theme, state, false);
        let label = format!("+{}", self.hidden);
        let (width, height) = measure_text(&label, FONT_SIZE);
        paint_text(
            canvas,
            &label,
            area.x + (area.width - width) / 2,
            area.y + (area.height + height) / 2,
            FONT_SIZE,
            theme.palette.text,
        );
    }
}

/// The tasks to show in `slots` places, in their order: when they are too
/// many, one place says so and running programs go before idle ones.
fn fitting_tasks(tasks: &[crate::tasks::Task], slots: usize) -> Vec<usize> {
    if tasks.len() <= slots {
        return (0..tasks.len()).collect();
    }
    let idle = |index: &usize| TaskState::of(&tasks[*index]) == TaskState::Idle;
    let mut order: Vec<usize> = (0..tasks.len()).collect();
    order.sort_by_key(idle);
    order.truncate(slots.saturating_sub(1));
    order.sort_unstable();
    order
}

/// A row of buttons, `lead` pixels in.
fn bar_end(children: Vec<Box<dyn Widget>>, lead: i32) -> Container {
    Container::new(
        WidgetStyle {
            flex_direction: FlexDirection::Row,
            align_items: Some(AlignItems::Center),
            flex_shrink: 0.0,
            gap: UiSize {
                width: ui_length(ISLAND_ITEM_GAP as f32),
                height: ui_length(0.0_f32),
            },
            padding: TaffyRect {
                left: ui_length(lead as f32),
                right: ui_length(0.0_f32),
                top: ui_length(0.0_f32),
                bottom: ui_length(0.0_f32),
            },
            ..Default::default()
        },
        children,
    )
}

/// The width of buttons side by side; each has a fixed one.
fn row_width(buttons: &[Box<dyn Widget>]) -> i32 {
    let width = |button: &dyn Widget| match button.style().size.width {
        niwoe_ui::UiDimension::Length(width) => width.ceil() as i32,
        _ => 0,
    };
    buttons.iter().map(|button| width(button.as_ref())).sum()
}

/// Where the Hub's button and the programs begin in a row `room` wide: in
/// the middle of it, or left of that when the right end needs the place.
fn centred(start_w: i32, room: i32, end_w: i32) -> i32 {
    let middle = (room - start_w) / 2;
    middle.min(room - end_w - T.card_gap - start_w).max(0)
}

/// Start button and programs in the middle, under the Hub's card;
/// the weather on the left; workspaces, status and clock on the right.
fn taskbar_tree(input: PanelInputs<'_>, theme: &Theme) -> Box<dyn Widget> {
    let width = input.width as i32 - 2 * T.edge_gap;
    let pad = PanelTokens::DEFAULT.island_padding_start;
    let tabs = workspace_tabs(
        width / 4,
        input.active_workspace,
        input.workspaces,
        input.window_counts,
    );
    let clock = PanelClockChip {
        value: input.clock.into(),
        open: input.open.clock,
    };
    let clock_w = clock.width();
    let bell = Bell {
        unread: input.unread,
        dnd: input.dnd,
    };
    let (status, status_w) = right_island(
        width / 2 - tabs.width - clock_w,
        // At this bar it is at the other end.
        None,
        input.network_state,
        input.audio_snapshot,
        input.status_notifier_items,
        input.open,
        input.battery,
        input.icon_cache,
        input.modules,
        bell,
        input.restart_pending,
        input.updates,
        theme,
    );
    let end_w = tabs.width + DIVIDER_W + status_w + clock_w + 3 * ISLAND_ITEM_GAP;
    let mut end = tabs.children;
    end.push(Box::new(PanelDivider));
    end.push(Box::new(status));
    end.push(Box::new(clock));

    let room = width - 2 * pad - HUB_BUTTON - end_w - T.card_gap;
    let slots = (room / (T.task_width + ISLAND_ITEM_GAP)).max(0) as usize;
    let shown = fitting_tasks(input.tasks, slots);
    let hidden = input.tasks.len() - shown.len();
    let mut start: Vec<Box<dyn Widget>> = Vec::with_capacity(shown.len() + 2);
    start.push(Box::new(HubButton {
        open: input.open.hub,
        // The Hub has the session: the dot of the floating bar's power
        // button sits here.
        dot: input.restart_pending && !input.open.hub,
    }));
    for index in shown {
        start.push(Box::new(TaskButton::new(input.tasks, index, input.icon_cache)));
    }
    if hidden > 0 && slots > 0 {
        start.push(Box::new(MoreTasks { hidden }));
    }
    let start_w = row_width(&start) + (start.len() as i32 - 1) * ISLAND_ITEM_GAP;
    let mut lead = centred(start_w, width - 2 * pad, end_w);
    // The weather takes the free left end; when it is short, it goes.
    let weather = WeatherChip::new(input.weather, input.open.weather);
    let weather = weather.filter(|chip| chip.width() + T.card_gap <= lead);
    let mut left: Vec<Box<dyn Widget>> = Vec::with_capacity(2);
    if let Some(chip) = weather {
        lead -= chip.width() + ISLAND_ITEM_GAP;
        left.push(Box::new(chip));
    }
    left.push(Box::new(bar_end(start, lead)));

    // One island in a track as wide as itself.
    let whole = Container::new(
        WidgetStyle {
            flex_direction: FlexDirection::Row,
            justify_content: Some(JustifyContent::SpaceBetween),
            align_items: Some(AlignItems::Center),
            size: UiSize {
                width: ui_length(width as f32),
                height: ui_length(PANEL_H as f32),
            },
            padding: TaffyRect {
                left: ui_length(pad as f32),
                right: ui_length(pad as f32),
                top: ui_length(0.0_f32),
                bottom: ui_length(0.0_f32),
            },
            ..Default::default()
        },
        vec![Box::new(bar_end(left, 0)), Box::new(bar_end(end, 0))],
    );
    Box::new(Container::new(
        WidgetStyle {
            size: UiSize {
                width: ui_length(input.width as f32),
                height: ui_length(T.surface_height() as f32),
            },
            padding: TaffyRect {
                left: ui_length(T.edge_gap as f32),
                right: ui_length(T.edge_gap as f32),
                top: ui_length(T.shadow_room as f32),
                bottom: ui_length(T.edge_gap as f32),
            },
            ..Default::default()
        },
        vec![Box::new(island_track(width as f32, JustifyContent::FlexStart, whole))],
    ))
}
