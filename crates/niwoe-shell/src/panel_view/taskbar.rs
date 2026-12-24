// The taskbar of the compact layout (DESIGN.md, "Kompakt"): flat, edge to
// edge, one symbol per program. Its other buttons are those of the
// floating bar in the taskbar's flat look (`paint_button_state`).

const T: niwoe_tokens::Taskbar = niwoe_tokens::Taskbar::DEFAULT;

/// The compact layout is on: buttons are square and as tall as the bar.
fn flat() -> bool {
    crate::bar_place::compact()
}

/// Height of a button in the bar.
fn button_height() -> i32 {
    if flat() {
        T.height
    } else {
        CHIP_H
    }
}

/// Size of a button that is round in the floating bar.
fn round_button_size(flat_width: i32) -> (i32, i32) {
    if flat() {
        (flat_width, T.height)
    } else {
        (HUB_BUTTON, HUB_BUTTON)
    }
}

/// A mark `width` wide at the lower edge of a button.
fn paint_mark(canvas: &mut PixmapMut<'_>, area: Rect, width: i32, color: Color) {
    let mark = Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y + area.height - T.mark_height,
        width,
        height: T.mark_height,
    };
    if let Some(path) = rounded_rect_path(mark, 0) {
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
}

impl TaskState {
    fn of(task: &crate::tasks::Task) -> Self {
        if let Some(area) = &task.area {
            return match (area.shown, task.windows().count()) {
                (true, _) => Self::Active,
                (false, 0) => Self::Idle,
                (false, 1) => Self::Running,
                (false, _) => Self::Several,
            };
        }
        match (task.active, task.here.len(), task.elsewhere.len()) {
            (Some(_), ..) => Self::Active,
            (None, 0, 0) => Self::Idle,
            (None, 0, _) => Self::Elsewhere,
            (None, 1, _) => Self::Running,
            (None, ..) => Self::Several,
        }
    }
}

struct TaskButton {
    index: usize,
    icon: Option<Pixmap>,
    /// The line symbol of a workspace.
    symbol: Option<niwoe_ui::effect::Symbol>,
    state: TaskState,
}

impl Widget for TaskButton {
    fn task_idx(&self) -> Option<usize> {
        Some(self.index)
    }

    fn style(&self) -> WidgetStyle {
        WidgetStyle {
            size: UiSize {
                width: ui_length(T.task_width as f32),
                height: ui_length(T.height as f32),
            },
            flex_shrink: 0.0,
            ..Default::default()
        }
    }

    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, state: WidgetState) {
        let active = self.state == TaskState::Active;
        paint_button_state(area, canvas, theme, state, active);
        let size = T.task_icon_size;
        match &self.icon {
            Some(icon) => paint_icon(canvas, icon, area, size as u32),
            None => crate::glass_kit::draw_symbol(
                canvas,
                self.symbol.unwrap_or(niwoe_ui::effect::Symbol::App),
                area.x + (area.width - size) / 2,
                area.y + (area.height - size) / 2,
                size,
                if self.symbol.is_some() && self.state == TaskState::Idle {
                    theme.palette.text_dim
                } else {
                    theme.palette.text
                },
            ),
        }
        let quiet = theme.palette.text_dim;
        match self.state {
            TaskState::Idle => {}
            TaskState::Active => paint_mark(canvas, area, area.width, theme.palette.accent),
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
                height: ui_length(T.height as f32),
            },
            flex_shrink: 0.0,
            ..Default::default()
        }
    }

    fn paint(&self, area: Rect, canvas: &mut PixmapMut<'_>, theme: &Theme, state: WidgetState) {
        paint_button_state(area, canvas, theme, state, false);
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

/// A row of buttons at one end of the bar, side by side without gaps.
fn bar_end(children: Vec<Box<dyn Widget>>) -> Container {
    Container::new(
        WidgetStyle {
            flex_direction: FlexDirection::Row,
            align_items: Some(AlignItems::Center),
            flex_shrink: 0.0,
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

/// Room for the line between named and free workspaces.
fn line_width(workspaces: bool) -> i32 {
    if workspaces {
        DIVIDER_W
    } else {
        0
    }
}

/// Start button and programs on the left; workspaces, status and clock on
/// the right.
fn taskbar_tree(input: PanelInputs<'_>, theme: &Theme) -> Box<dyn Widget> {
    let width = input.width as i32;
    let tabs = workspace_tabs(
        width / 4,
        input.active_workspace,
        input.workspaces,
        input.window_counts,
        input.icon_cache,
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
    // Workspaces on the left need no numbers on the right.
    let workspaces = input.tasks.iter().any(|task| task.area.is_some());
    let tabs_w = if workspaces { 0 } else { tabs.width + DIVIDER_W };
    let end_w = tabs_w + status_w + clock_w;
    let mut end = Vec::new();
    if !workspaces {
        end = tabs.children;
        end.push(Box::new(PanelDivider));
    }
    end.push(Box::new(status));
    end.push(Box::new(clock));

    let room = width - T.start_width - end_w - T.card_gap - line_width(workspaces);
    let slots = (room / T.task_width).max(0) as usize;
    let shown = fitting_tasks(input.tasks, slots);
    let hidden = input.tasks.len() - shown.len();
    let mut start: Vec<Box<dyn Widget>> = Vec::with_capacity(shown.len() + 2);
    start.push(Box::new(HubButton {
        open: input.open.hub,
        // Its menu has the session: the dot of the floating bar's power
        // button sits here.
        dot: input.restart_pending && !input.open.hub,
    }));
    let mut named_before = false;
    for index in shown {
        let task = &input.tasks[index];
        let named = task
            .area
            .as_ref()
            .is_some_and(|area| matches!(area.place, crate::workspace_bar::Place::Named(_)));
        if named_before && !named {
            start.push(Box::new(PanelDivider));
        }
        named_before = named;
        let size = T.task_icon_size as u32;
        start.push(Box::new(TaskButton {
            index,
            icon: task
                .icon
                .as_deref()
                .and_then(|name| crate::output_scale::icon(input.icon_cache, name, size)),
            symbol: task.area.as_ref().and_then(|area| area.symbol),
            state: TaskState::of(task),
        }));
    }
    if hidden > 0 && slots > 0 {
        start.push(Box::new(MoreTasks { hidden }));
    }

    Box::new(Container::new(
        WidgetStyle {
            flex_direction: FlexDirection::Row,
            justify_content: Some(JustifyContent::SpaceBetween),
            align_items: Some(AlignItems::Center),
            size: UiSize {
                width: ui_length(width as f32),
                height: ui_length(T.height as f32),
            },
            ..Default::default()
        },
        vec![Box::new(bar_end(start)), Box::new(bar_end(end))],
    ))
}

/// The flat bar's ground: the glass tint and a fine line along its top.
fn paint_taskbar_ground(
    canvas: &mut PixmapMut<'_>,
    area: Rect,
    theme: &niwoe_config::ThemeConfig,
) {
    let tint = theme.glass_tint_color();
    let alpha = theme
        .decorations
        .shell_surface_fill_alpha(ThemeSurface::Panel);
    if let Some(path) = rounded_rect_path(area, 0) {
        let fill = Color::rgba(tint.r, tint.g, tint.b, alpha);
        paint_fill(canvas, &path, fill);
    }
    let line = Rect { height: 1, ..area };
    if let Some(path) = rounded_rect_path(line, 0) {
        let border = crate::ui::tokens::glass_border_from_config(theme);
        paint_fill(canvas, &path, border);
    }
}
