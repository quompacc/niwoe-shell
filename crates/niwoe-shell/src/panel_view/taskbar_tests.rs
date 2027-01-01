//! The bar at the bottom of the screen: its places, its marks and how it
//! copes with too many programs.

use super::tests::DEFAULT_MODULES;
use super::*;
use crate::tasks::{Task, TaskWindow};
use niwoe_config::DesktopLayout;

fn task(name: &str, icon: &str, here: usize, elsewhere: usize, active: Option<usize>) -> Task {
    let windows = |count: usize, from: usize| {
        (from..from + count)
            .map(|n| TaskWindow {
                id: format!("{name}-{n}"),
                title: name.into(),
            })
            .collect()
    };
    Task {
        name: name.into(),
        icon: Some(icon.into()),
        pin: None,
        launch: None,
        here: windows(here, 0),
        elsewhere: windows(elsewhere, here),
        away: Vec::new(),
        active,
        waiting: None,
    }
}

fn programs() -> Vec<Task> {
    vec![
        task("Terminal", "kitty", 0, 0, None),
        task("Browser", "firefox", 1, 0, Some(0)),
        task("Files", "org.xfce.thunar", 1, 0, None),
        task("Editor", "featherpad", 2, 0, None),
        task("Mail", "thunderbird", 0, 1, None),
    ]
}

/// The drawn bar in ARGB bytes, its click zones and its ground.
fn draw(
    width: u32,
    tasks: &[Task],
    theme: &niwoe_config::ThemeConfig,
) -> (Vec<u8>, Vec<ClickZone>, PanelIslands) {
    draw_with(width, tasks, theme, false)
}

fn draw_with(
    width: u32,
    tasks: &[Task],
    theme: &niwoe_config::ThemeConfig,
    restart_pending: bool,
) -> (Vec<u8>, Vec<ClickZone>, PanelIslands) {
    crate::bar_place::with_layout(DesktopLayout::Compact, || {
        draw_here(width, tasks, theme, restart_pending)
    })
}

thread_local! {
    /// The pointer lies on everything.
    static ALL_LIT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The weather is on.
    static WEATHER: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn lit(_path: &[usize]) -> WidgetState {
    match ALL_LIT.get() {
        true => WidgetState::Hovered,
        false => WidgetState::Idle,
    }
}

/// The bar of the layout chosen.
fn draw_here(
    width: u32,
    tasks: &[Task],
    theme: &niwoe_config::ThemeConfig,
    restart_pending: bool,
) -> (Vec<u8>, Vec<ClickZone>, PanelIslands) {
    let height = crate::bar_place::surface_height();
    let mut icons = IconCache::new();
    let names: Vec<&str> = tasks.iter().filter_map(|t| t.icon.as_deref()).collect();
    crate::output_scale::warm(&mut icons, &names, T.task_icon_size as u32);
    let audio = AudioSnapshot::unavailable();
    let workspaces: Vec<_> = (1..=3)
        .map(|workspace| crate::wayland::WorkspaceEntry {
            workspace,
            name: workspace.to_string(),
        })
        .collect();
    let mut counts = [0; niwoe_config::MAX_WORKSPACES];
    counts[0] = 2;
    let weather = WEATHER
        .get()
        .then(|| (niwoe_ui::effect::Symbol::Rain, "6°".to_string()));
    let mut canvas = vec![0; niwoe_ui::scale::canvas_bytes(width, height)];
    let mut clicks = Vec::new();
    let ground = draw_panel_ui(
        &mut canvas,
        height,
        PanelInputs {
            width,
            window_entries: &[],
            network_state: &NetworkState::Disconnected,
            audio_snapshot: &audio,
            status_notifier_items: &[],
            battery: &niwoe_sysfs::BatterySnapshot::default(),
            active_workspace: 1,
            workspaces: &workspaces,
            window_counts: &counts,
            clock: "18:33  Mi. 23. Dez.",
            weather: weather.as_ref(),
            icon_cache: &icons,
            modules: &DEFAULT_MODULES,
            unread: 3,
            dnd: false,
            restart_pending,
            updates: false,
            open: OpenButtons::default(),
            tasks,
        },
        theme,
        &|path| lit(path),
        &mut clicks,
    );
    (canvas, clicks, ground)
}

fn tasks_in(clicks: &[ClickZone]) -> Vec<usize> {
    let task = |zone: &ClickZone| match zone.action {
        ClickAction::Task(index) => Some(index),
        _ => None,
    };
    clicks.iter().filter_map(task).collect()
}

#[test]
fn the_bar_floats_and_its_buttons_reach_to_the_edge() {
    let theme = niwoe_config::ThemeConfig::default();
    for width in [1280, 1920] {
        let (canvas, clicks, ground) = draw(width, &programs(), &theme);
        let height = T.surface_height();
        let bar = (ground[0].x, ground[0].y, ground[0].w, ground[0].h);
        let gap = T.edge_gap;
        assert_eq!(bar, (gap, T.shadow_room, width as i32 - 2 * gap, PANEL_H));
        assert!(ground[1].w == 0 && ground[2].w == 0);
        let alpha = |x: i32, y: i32| canvas[((y * width as i32 + x) * 4 + 3) as usize];
        assert!(
            alpha(gap, bar.1) < alpha(gap + bar.2 / 2, bar.1 + 1),
            "rounded"
        );
        assert_eq!(tasks_in(&clicks), [0, 1, 2, 3, 4]);
        for zone in &clicks {
            assert!(zone.rect.y >= T.shadow_room, "{:?}", zone.id);
            assert_eq!(zone.rect.y + zone.rect.h, height, "{:?}", zone.id);
        }
        // The corners themselves can be clicked.
        let at = |x: f64| {
            clicks
                .iter()
                .find(|zone| zone.rect.contains(x, f64::from(height) - 1.0))
        };
        assert!(at(0.0).is_none(), "nothing lies in the left corner");
        // Hub and programs in the middle, as the Hub's card above them.
        let first = &clicks[0];
        assert!(matches!(first.action, ClickAction::ToggleLauncher));
        let last = clicks
            .iter()
            .rfind(|z| matches!(z.action, ClickAction::Task(_)));
        let last = last.unwrap().rect;
        let (left, right) = (first.rect.x, width as i32 - last.x - last.w);
        assert!((left - right).abs() <= 1, "{left} left, {right} right");
        let end = at(f64::from(width) - 1.0).map(|zone| &zone.action);
        assert!(matches!(end, Some(ClickAction::Clock)));
        for pair in clicks.windows(2) {
            assert!(pair[0].rect.x + pair[0].rect.w <= pair[1].rect.x);
        }
    }
}

/// The weather takes the left corner, leaves the middle where it is and
/// goes when the programs need the place.
#[test]
fn the_weather_is_at_the_left_end_and_makes_room() {
    let theme = niwoe_config::ThemeConfig::default();
    let hub = |clicks: &[ClickZone]| {
        let mut zones = clicks.iter();
        let hub = zones.find(|zone| matches!(zone.action, ClickAction::ToggleLauncher));
        hub.unwrap().rect.x
    };
    let (_, without, _) = draw(1280, &programs(), &theme);
    WEATHER.set(true);
    let (_, with, _) = draw(1280, &programs(), &theme);
    let many: Vec<Task> = (0..6).flat_map(|_| programs()).collect();
    let (_, full, _) = draw(1280, &many, &theme);
    WEATHER.set(false);
    assert!(matches!(with[0].action, ClickAction::ToggleWeather));
    assert_eq!(with[0].rect.x, 0, "the corner itself");
    assert!(with[0].rect.w < hub(&with));
    assert!((hub(&with) - hub(&without)).abs() <= 1);
    assert!(!full
        .iter()
        .any(|zone| matches!(zone.action, ClickAction::ToggleWeather)));
}

/// The Hub has the session, so this bar has no button for it and the
/// restart's dot sits on the Hub's button.
#[test]
fn the_session_is_in_the_hub_only() {
    let theme = niwoe_config::ThemeConfig::default();
    let (plain, clicks, _) = draw(1280, &programs(), &theme);
    let hub = clicks[0].rect;
    let hub = f64::from(hub.x)..f64::from(hub.x + hub.w);
    let (dotted, ..) = draw_with(1280, &programs(), &theme, true);
    assert!(!clicks
        .iter()
        .any(|zone| matches!(zone.action, ClickAction::ToggleSessionMenu)));
    let changed: Vec<i32> = (0..plain.len() / 4)
        .filter(|i| plain[i * 4..][..4] != dotted[i * 4..][..4])
        .map(|i| (i % 1280) as i32)
        .collect();
    assert!(!changed.is_empty() && changed.iter().all(|x| hub.contains(&f64::from(*x))));
}

#[test]
fn too_many_programs_leave_the_idle_ones_out_first() {
    let theme = niwoe_config::ThemeConfig::default();
    let mut many: Vec<Task> = (0..40).map(|_| task("Idle", "", 0, 0, None)).collect();
    many[37] = task("Runs", "", 1, 0, None);
    let (_, clicks, _) = draw(1280, &many, &theme);
    let shown = tasks_in(&clicks);
    assert!(shown.len() < 40 && shown.contains(&37));
    assert!(shown.is_sorted());
    let more = clicks
        .iter()
        .find(|z| z.id.as_deref() == Some("panel-more"));
    assert!(matches!(more.unwrap().action, ClickAction::ToggleLauncher));
    let end = clicks.last().unwrap().rect;
    assert_eq!(end.x + end.w, 1280);
}

#[test]
fn the_mark_tells_the_state_of_a_program() {
    let states: Vec<TaskState> = programs().iter().map(TaskState::of).collect();
    use TaskState::*;
    assert_eq!(states, [Idle, Active, Running, Several, Elsewhere]);
    // Without a mark its row is only the ground.
    let theme = niwoe_config::ThemeConfig::default();
    let (canvas, clicks, _) = draw(1280, &programs(), &theme);
    let marked = |index: usize| {
        let zone = clicks
            .iter()
            .find(|z| matches!(z.action, ClickAction::Task(i) if i == index))
            .unwrap()
            .rect;
        let row = (T.shadow_room + PANEL_H - T.task_inset - 1 - T.mark_height / 2) as usize * 1280;
        let pixel = |x: i32| canvas[(row + x as usize) * 4..][..4].to_vec();
        // Between the bar's left end and the programs.
        let ground = pixel(300);
        (zone.x..zone.x + zone.w)
            .filter(|x| pixel(*x) != ground)
            .count() as i32
    };
    assert_eq!(marked(0), 0);
    assert_eq!(marked(2), T.mark_width);
    assert!(marked(3) >= T.mark_width);
    assert!((1..T.mark_width).contains(&marked(4)));
}

/// The clock's pill once reached from edge to edge, taller than the others.
#[test]
fn the_clock_is_lit_as_tall_as_the_buttons_beside_it() {
    let theme = niwoe_config::ThemeConfig::default();
    let (rest, clicks, _) = draw(1280, &programs(), &theme);
    ALL_LIT.set(true);
    let (lit, ..) = draw(1280, &programs(), &theme);
    ALL_LIT.set(false);
    let rows = |id: &str| {
        let zone = clicks.iter().find(|z| z.id.as_deref() == Some(id)).unwrap();
        let x = zone.rect.x + zone.rect.w / 2;
        let at = |canvas: &[u8], y: i32| canvas[((y * 1280 + x) * 4) as usize..][..4].to_vec();
        let changed = |y: &i32| at(&rest, *y) != at(&lit, *y);
        let rows: Vec<i32> = (0..T.surface_height()).filter(changed).collect();
        (rows[0], *rows.last().unwrap())
    };
    assert_eq!(rows("panel-clock"), rows("panel-status"));
}

/// `NIWOE_TASKBAR_PREVIEW=<dir>` writes the bar in each mode.
#[test]
fn taskbar_previews() {
    let Ok(dir) = std::env::var("NIWOE_TASKBAR_PREVIEW") else {
        return;
    };
    let mut manager = niwoe_config::ThemeManager::new();
    for mode in ["dark", "light"] {
        manager.set_theme(mode).unwrap();
        let _scale = niwoe_ui::scale::enter(niwoe_ui::scale::Scale::whole(2));
        ALL_LIT.set(mode == "light");
        WEATHER.set(true);
        let (mut canvas, ..) = draw(1000, &programs(), &manager.current().config);
        ALL_LIT.set(false);
        WEATHER.set(false);
        for pixel in canvas.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
        let size = tiny_skia::IntSize::from_wh(2000, 2 * T.surface_height() as u32).unwrap();
        Pixmap::from_vec(canvas, size)
            .unwrap()
            .save_png(format!("{dir}/taskbar-{mode}.png"))
            .unwrap();
    }
}

/// The bar at the top shows what was minimised, as the one at the bottom.
#[test]
fn a_minimised_window_can_be_brought_back_from_the_bar_at_the_top() {
    let theme = niwoe_config::ThemeConfig::default();
    let away = [task("Mail", "thunderbird", 0, 1, None)];
    let shown = |tasks: &[Task]| {
        crate::bar_place::with_layout(DesktopLayout::Floating, || {
            tasks_in(&draw_here(1280, tasks, &theme, false).1)
        })
    };
    assert_eq!(shown(&away), [0]);
    assert!(shown(&[]).is_empty());
}
