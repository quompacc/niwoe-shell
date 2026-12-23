// Included by quick_settings_popup: keyboard and pointer use the same hit slots.
thread_local! {
    static KEYBOARD_FOCUS: Cell<Option<QuickSettingsHit>> = const { Cell::new(None) };
}

fn focus_targets() -> Vec<(Rect, QuickSettingsHit)> {
    [
        (AUDIO_MUTE.with(Cell::get), QuickSettingsHit::AudioMute),
        (VOLUME.with(Cell::get), QuickSettingsHit::Volume(0)),
        (SETTINGS.with(Cell::get), QuickSettingsHit::Settings),
        (NETWORK.with(Cell::get), QuickSettingsHit::Network),
        (BLUETOOTH.with(Cell::get), QuickSettingsHit::Bluetooth),
        (DISPLAY.with(Cell::get), QuickSettingsHit::Display),
        (
            POWER_PROFILE.with(Cell::get),
            QuickSettingsHit::PowerProfile,
        ),
        (WORKSPACE.with(Cell::get), QuickSettingsHit::Workspace),
        (LOCK.with(Cell::get), QuickSettingsHit::Lock),
        (SLEEP.with(Cell::get), QuickSettingsHit::Sleep),
        (LOGOUT.with(Cell::get), QuickSettingsHit::Logout),
        (RESTART.with(Cell::get), QuickSettingsHit::Restart),
        (POWER_OFF.with(Cell::get), QuickSettingsHit::PowerOff),
    ]
    .into_iter()
    .filter(|(rect, _)| rect.w > 0 && rect.h > 0)
    .collect()
}

pub(crate) fn reset_keyboard_focus() {
    KEYBOARD_FOCUS.with(|s| s.set(None));
}

pub(crate) fn focus_next(reverse: bool) {
    let targets = focus_targets();
    let count = targets.len();
    if count == 0 {
        return;
    }
    KEYBOARD_FOCUS.with(|s| {
        let index = s
            .get()
            .and_then(|current| targets.iter().position(|(_, action)| *action == current));
        let next = match (index, reverse) {
            (None, false) => 0,
            (None, true) => count - 1,
            (Some(i), false) => (i + 1) % count,
            (Some(i), true) => (i + count - 1) % count,
        };
        s.set(Some(targets[next].1));
    });
}

/// Where an arrow key moves the focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Direction {
    Left,
    Right,
    Up,
    Down,
}

/// Move the focus to the control that sits next to the focused one in
/// `direction`, as drawn. At an edge the focus stays; without a focus the
/// first control (Right, Down) or the last (Left, Up) is taken.
pub(crate) fn focus_towards(direction: Direction) {
    let targets = focus_targets();
    let Some(current) = focused_action()
        .and_then(|current| targets.iter().position(|(_, action)| *action == current))
    else {
        focus_next(matches!(direction, Direction::Left | Direction::Up));
        return;
    };
    let rects: Vec<Rect> = targets.iter().map(|(rect, _)| *rect).collect();
    if let Some(next) = neighbour(&rects, current, direction) {
        KEYBOARD_FOCUS.with(|s| s.set(Some(targets[next].1)));
    }
}

/// The rectangle drawn next to `rects[from]` in `direction`: it must lie
/// wholly beyond `from` on that side; overlap across the direction counts
/// first, then the distance, then how far the middles are apart. Returns
/// its index.
fn neighbour(rects: &[Rect], from: usize, direction: Direction) -> Option<usize> {
    // The gap between two spans (0 when they overlap), and how far apart
    // their middles are.
    let gap = |a: i32, a_len: i32, b: i32, b_len: i32| (b - (a + a_len)).max(a - (b + b_len)).max(0);
    let off = |a: i32, a_len: i32, b: i32, b_len: i32| ((a + a_len / 2) - (b + b_len / 2)).abs();
    let (from_index, from) = (from, rects[from]);
    rects
        .iter()
        .enumerate()
        .filter(|&(i, _)| i != from_index)
        .filter_map(|(i, to)| {
            let ahead = match direction {
                Direction::Right => to.x - (from.x + from.w),
                Direction::Left => from.x - (to.x + to.w),
                Direction::Down => to.y - (from.y + from.h),
                Direction::Up => from.y - (to.y + to.h),
            };
            let across = match direction {
                Direction::Right | Direction::Left => (
                    gap(from.y, from.h, to.y, to.h),
                    off(from.y, from.h, to.y, to.h),
                ),
                Direction::Up | Direction::Down => (
                    gap(from.x, from.w, to.x, to.w),
                    off(from.x, from.w, to.x, to.w),
                ),
            };
            (ahead >= 0).then_some((i, (across.0, ahead, across.1)))
        })
        .min_by_key(|(_, score)| *score)
        .map(|(i, _)| i)
}

pub(crate) fn focused_action() -> Option<QuickSettingsHit> {
    let current = KEYBOARD_FOCUS.with(Cell::get)?;
    focus_targets()
        .iter()
        .find(|(_, action)| *action == current)
        .map(|(_, action)| *action)
}

fn draw_keyboard_focus(painter: &mut Painter<'_>, theme: &ThemeConfig) {
    let Some(current) = focused_action() else {
        return;
    };
    let Some((rect, _)) = focus_targets()
        .into_iter()
        .find(|(_, action)| *action == current)
    else {
        return;
    };
    painter.focus(rect, theme.colors.accent, niwoe_tokens::Hub::DEFAULT.tile_radius);
}
