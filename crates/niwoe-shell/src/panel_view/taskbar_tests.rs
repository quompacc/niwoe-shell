//! The taskbar of the compact layout: its places, its marks and how it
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
        active,
        area: None,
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
        let height = crate::bar_place::surface_height();
        let mut icons = IconCache::new();
        let names: Vec<&str> = tasks.iter().filter_map(|t| t.icon.as_deref()).collect();
        crate::output_scale::warm(&mut icons, &names, T.task_icon_size as u32);
        let audio = AudioSnapshot::unavailable();
        let workspaces: Vec<_> = (1..=3)
            .map(|workspace| crate::wayland::WorkspaceEntry {
                workspace,
                name: workspace.to_string(),
                icon: None,
            })
            .collect();
        let mut counts = [0; niwoe_config::MAX_WORKSPACES];
        counts[0] = 2;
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
            &|_| WidgetState::Idle,
            &mut clicks,
        );
        (canvas, clicks, ground)
    })
}

fn tasks_in(clicks: &[ClickZone]) -> Vec<usize> {
    let task = |zone: &ClickZone| match zone.action {
        ClickAction::Task(index) => Some(index),
        _ => None,
    };
    clicks.iter().filter_map(task).collect()
}

#[test]
fn the_bar_goes_from_edge_to_edge_and_every_button_fills_its_height() {
    let theme = niwoe_config::ThemeConfig::default();
    for width in [1280, 1920] {
        let (canvas, clicks, ground) = draw(width, &programs(), &theme);
        assert_eq!((ground[0].w, ground[0].h), (width as i32, T.height));
        assert!(ground[1].w == 0 && ground[2].w == 0);
        let last = canvas.len() - 1;
        assert!(canvas[3] > 0 && canvas[last] > 0, "no rounded corners");
        assert_eq!(tasks_in(&clicks), [0, 1, 2, 3, 4]);
        for zone in &clicks {
            assert_eq!((zone.rect.y, zone.rect.h), (0, T.height), "{:?}", zone.id);
        }
        // The corners themselves can be clicked.
        let at = |x: f64| clicks.iter().find(|zone| zone.rect.contains(x, 43.0));
        assert!(matches!(
            at(0.0).map(|zone| &zone.action),
            Some(ClickAction::ToggleLauncher)
        ));
        let end = at(f64::from(width) - 1.0).map(|zone| &zone.action);
        assert!(matches!(end, Some(ClickAction::Clock)));
        for pair in clicks.windows(2) {
            assert!(pair[0].rect.x + pair[0].rect.w <= pair[1].rect.x);
        }
    }
}

/// The start menu has the session, so the bar has no button for it and the
/// restart's dot sits on the start button.
#[test]
fn the_session_is_in_the_start_menu_only() {
    let theme = niwoe_config::ThemeConfig::default();
    let (plain, clicks, _) = draw(1280, &programs(), &theme);
    let (dotted, ..) = draw_with(1280, &programs(), &theme, true);
    assert!(!clicks
        .iter()
        .any(|zone| matches!(zone.action, ClickAction::ToggleSessionMenu)));
    let changed: Vec<i32> = (0..plain.len() / 4)
        .filter(|i| plain[i * 4..][..4] != dotted[i * 4..][..4])
        .map(|i| (i % 1280) as i32)
        .collect();
    assert!(!changed.is_empty() && changed.iter().all(|x| *x < T.start_width));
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
    // Without a mark the lowest row of the button is only the ground.
    let theme = niwoe_config::ThemeConfig::default();
    let (canvas, clicks, _) = draw(1280, &programs(), &theme);
    let marked = |index: usize| {
        let zone = clicks
            .iter()
            .find(|z| matches!(z.action, ClickAction::Task(i) if i == index))
            .unwrap()
            .rect;
        let row = (T.height - 1) as usize * 1280;
        let pixel = |x: i32| canvas[(row + x as usize) * 4..][..4].to_vec();
        // Between the programs and the bar's right end.
        let ground = pixel(700);
        (zone.x..zone.x + zone.w)
            .filter(|x| pixel(*x) != ground)
            .count() as i32
    };
    assert_eq!(marked(0), 0);
    assert_eq!(marked(1), T.task_width);
    assert_eq!(marked(2), T.mark_width);
    assert!(marked(3) >= T.mark_width);
    assert!((1..T.mark_width).contains(&marked(4)));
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
        let (mut canvas, ..) = draw(1000, &programs(), &manager.current().config);
        for pixel in canvas.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
        let size = tiny_skia::IntSize::from_wh(2000, 2 * T.height as u32).unwrap();
        Pixmap::from_vec(canvas, size)
            .unwrap()
            .save_png(format!("{dir}/taskbar-{mode}.png"))
            .unwrap();
    }
}
