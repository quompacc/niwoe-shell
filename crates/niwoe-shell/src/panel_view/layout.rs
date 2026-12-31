// ── build_panel_widget_tree ─────────────────────────────────────────────────

/// Recolour a premultiplied-RGBA pixmap to `color`, keeping its alpha (shape).
/// Used to tint the symbolic battery icon to the active power-profile colour.
fn tint_pixmap_premul(pm: &mut Pixmap, color: Color) {
    for px in pm.data_mut().as_chunks_mut::<4>().0.iter_mut() {
        let a = px[3] as u16;
        px[0] = ((color.r as u16 * a) / 255) as u8;
        px[1] = ((color.g as u16 * a) / 255) as u8;
        px[2] = ((color.b as u16 * a) / 255) as u8;
    }
}

pub(crate) fn build_panel_widget_tree(input: PanelInputs<'_>, theme: &Theme) -> Box<dyn Widget> {
    if crate::bar_place::compact() {
        return taskbar_tree(input, theme);
    }
    let PanelInputs {
        width,
        window_entries,
        network_state,
        audio_snapshot,
        status_notifier_items,
        battery,
        active_workspace,
        workspaces,
        window_counts,
        clock,
        weather,
        icon_cache,
        modules,
        unread,
        dnd,
        restart_pending,
        updates,
        open,
        tasks,
    } = input;

    // Equal side tracks pin the clock island to the output's midpoint.
    let clock = PanelClockChip {
        value: clock.into(),
        open: open.clock,
    };
    let clock_w = clock.width();
    let side_width = ((width as i32 - 2 * SIDE_MARGIN - clock_w - 2 * ISLAND_GAP).max(0)) / 2;

    let left = left_island(
        side_width,
        window_entries,
        active_workspace,
        workspaces,
        window_counts,
        open.hub,
        (tasks, icon_cache),
    );
    let (right, _) = right_island(
        side_width,
        WeatherChip::new(weather, open.weather),
        network_state,
        audio_snapshot,
        status_notifier_items,
        open,
        battery,
        icon_cache,
        modules,
        Bell { unread, dnd },
        restart_pending,
        updates,
        theme,
    );

    Box::new(Container::new(
        WidgetStyle {
            flex_direction: FlexDirection::Row,
            justify_content: Some(JustifyContent::SpaceBetween),
            align_items: Some(AlignItems::FlexStart),
            size: UiSize {
                width: ui_length(width as f32),
                height: ui_length(SURFACE_H as f32),
            },
            padding: TaffyRect {
                left: ui_length(SIDE_MARGIN as f32),
                right: ui_length(SIDE_MARGIN as f32),
                top: ui_length(ISLAND_TOP as f32),
                bottom: ui_length(BOTTOM_GAP as f32),
            },
            ..Default::default()
        },
        vec![
            Box::new(island_track(side_width as f32, JustifyContent::FlexStart, left)),
            Box::new(island_track(
                clock_w as f32,
                JustifyContent::Center,
                island(0, 0, 0, vec![Box::new(clock)]),
            )),
            Box::new(island_track(side_width as f32, JustifyContent::FlexEnd, right)),
        ],
    ))
}

/// Hub button, workspace pills, the programs with minimised windows and the
/// title of the active window.
fn left_island(
    side_width: i32,
    window_entries: &[PanelWindowEntry],
    active_workspace: u8,
    workspaces: &[crate::wayland::WorkspaceEntry],
    window_counts: &[u16; niwoe_config::MAX_WORKSPACES],
    hub_open: bool,
    (tasks, icons): (&[crate::tasks::Task], &IconCache),
) -> Container {
    let tokens = PanelTokens::DEFAULT;
    let chrome = tokens.island_padding_start + HUB_BUTTON + ISLAND_ITEM_GAP + tokens.island_padding;
    let mut children: Vec<Box<dyn Widget>> = vec![Box::new(HubButton { open: hub_open, dot: false })];
    let tabs = workspace_tabs(
        side_width - chrome,
        active_workspace,
        workspaces,
        window_counts,
    );
    let mut used = chrome + tabs.width;
    children.extend(tabs.children);

    let room = side_width - used - DIVIDER_W - ISLAND_ITEM_GAP;
    let shown = fitting_tasks(tasks, (room / (T.task_width + ISLAND_ITEM_GAP)).max(0) as usize);
    if !shown.is_empty() {
        children.push(Box::new(PanelDivider));
        used += DIVIDER_W + ISLAND_ITEM_GAP;
    }
    for index in shown {
        children.push(Box::new(TaskButton::new(tasks, index, icons)));
        used += T.task_width + ISLAND_ITEM_GAP;
    }

    // The title takes what is left, up to its maximum; hidden when too narrow.
    let title = window_entries
        .iter()
        .find(|entry| entry.focused)
        .map(|entry| entry.title.trim())
        .filter(|title| !title.is_empty());
    let room = (side_width - used - DIVIDER_W - 2 * ISLAND_ITEM_GAP).min(tokens.title_max_width);
    if let Some(title) = title.filter(|_| room >= MIN_TITLE_W) {
        let text = niwoe_ui::effect::truncate_to_fit(title, room, TITLE_SIZE);
        let width = measure_text(&text, TITLE_SIZE).0.min(room);
        children.push(Box::new(PanelDivider));
        children.push(Box::new(PanelTitle {
            text: text.into_boxed_str(),
            width,
        }));
    }
    island(
        tokens.island_padding_start,
        tokens.island_padding,
        ISLAND_ITEM_GAP,
        children,
    )
}

/// The workspaces' tabs and, when not all fit, the button for the rest.
struct WorkspaceTabs {
    children: Vec<Box<dyn Widget>>,
    width: i32,
}

fn workspace_tabs(
    room: i32,
    active_workspace: u8,
    workspaces: &[crate::wayland::WorkspaceEntry],
    window_counts: &[u16; niwoe_config::MAX_WORKSPACES],
) -> WorkspaceTabs {
    let windows = |workspace: u8| {
        window_counts
            .get(workspace.saturating_sub(1) as usize)
            .map_or(0, |count| (*count).min(u16::from(u8::MAX)) as u8)
    };

    // Fixed pages in niri order; the active pill always shows, the rest are
    // reachable through the overflow control.
    let widest = WorkspaceTab::slot_width(niwoe_config::MAX_WORKSPACES as u8);
    let total = workspaces
        .len()
        .clamp(MIN_TABS, niwoe_config::MAX_WORKSPACES);
    let room = room.max(0);
    let capacity = if total as i32 * widest <= room {
        total
    } else {
        ((room - WS_W - ISLAND_ITEM_GAP).max(0) / widest).max(1) as usize
    };
    let active_position = workspaces
        .iter()
        .position(|entry| entry.workspace == active_workspace)
        .map_or(active_workspace, |position| position as u8 + 1);
    let pages = visible_workspaces(total as u8, capacity, active_position);
    let shown = pages.clone().count();

    let mut pills: Vec<Box<dyn Widget>> = Vec::with_capacity(shown);
    let mut width = 0;
    for position in pages {
        let entry = workspaces.get(position as usize - 1);
        let workspace = entry.map_or(position, |entry| entry.workspace);
        width += WorkspaceTab::slot_width(workspace);
        pills.push(Box::new(WorkspaceTab {
            workspace,
            windows: windows(workspace),
            active: workspace == active_workspace,
        }));
    }
    let mut children: Vec<Box<dyn Widget>> = vec![Box::new(Container::new(
        WidgetStyle {
            flex_direction: FlexDirection::Row,
            align_items: Some(AlignItems::Center),
            flex_shrink: 0.0,
            ..Default::default()
        },
        pills,
    ))];
    let hidden_count = total.saturating_sub(shown) as u8;
    if hidden_count > 0 {
        width += WS_W + ISLAND_ITEM_GAP;
        children.push(Box::new(PanelWorkspaceChip {
            hidden_count,
            active_hidden: false,
        }));
    }
    WorkspaceTabs { children, width }
}

/// The sign of the store's page "Updates".
fn updates_icon(color: Color) -> Option<Pixmap> {
    use niwoe_ui::effect::{symbol_icon, Symbol};
    symbol_icon(Symbol::Refresh, color, STATUS_ICON_SIZE).map(|icon| (*icon).clone())
}

/// The modules in their chosen order: status-notifier items and the status
/// button with network, sound, battery and the
/// session symbol. With it the width of its buttons, without padding.
#[allow(clippy::too_many_arguments)]
fn right_island(
    side_width: i32,
    weather: Option<WeatherChip>,
    network_state: &NetworkState,
    audio_snapshot: &AudioSnapshot,
    status_notifier_items: &[StatusNotifierItem],
    open: OpenButtons,
    battery: &niwoe_sysfs::BatterySnapshot,
    icon_cache: &IconCache,
    modules: &[niwoe_config::panel_preferences::PanelModule],
    bell: Bell,
    restart_pending: bool,
    updates: bool,
    theme: &Theme,
) -> (Container, i32) {
    use niwoe_config::panel_preferences::PanelModule;
    use status_symbols::{icon, Symbol};
    let tokens = PanelTokens::DEFAULT;
    let text = theme.palette.text;

    let wifi = matches!(
        network_state,
        NetworkState::Connected {
            kind: crate::network::ConnectionKind::Wifi { .. },
            ..
        }
    );
    let connected = matches!(network_state, NetworkState::Connected { .. });
    let network_icon = icon(
        if wifi {
            Symbol::Wifi(connected)
        } else {
            Symbol::Wired(connected)
        },
        text,
    );
    let muted = audio_snapshot
        .default_output
        .as_ref()
        .is_none_or(|d| d.muted || d.volume_percent == Some(0));
    let mut status = vec![
        PanelStatusIcon {
            show_label: false,
            label: "NET".into(),
            icon: network_icon,
            badge: None,
        },
        PanelStatusIcon {
            show_label: !muted,
            label: audio_snapshot.panel_label().into_boxed_str(),
            icon: icon(Symbol::Audio(muted), text),
            badge: None,
        },
    ];
    // Always in view, so nobody is listened to without knowing.
    if !audio_snapshot.listening.is_empty() {
        let off = audio_snapshot.default_input.as_ref().is_some_and(|d| d.muted);
        let color = if off { text } else { theme.palette.warning };
        status.insert(
            0,
            PanelStatusIcon {
                show_label: false,
                label: "MIC".into(),
                icon: icon(Symbol::Microphone(off), color),
                badge: None,
            },
        );
    }
    if battery.present {
        status.push(PanelStatusIcon {
            show_label: true,
            label: battery.label().into_boxed_str(),
            icon: icon(
                Symbol::Battery(battery.capacity.min(100) / 25, battery.on_ac),
                text,
            ),
            badge: None,
        });
    }
    status.push(PanelStatusIcon {
        show_label: false,
        label: "MSG".into(),
        icon: icon(Symbol::Bell(bell.dnd), text),
        badge: (bell.unread > 0 && !open.status).then(|| badge_text(bell.unread)),
    });
    let mut status = Some(PanelStatusGroup::new(open.status, status));
    // At the bottom the Hub alone has the session.
    let session = !crate::bar_place::compact();
    let round = i32::from(session) + i32::from(updates);
    let status_width = status.as_ref().map_or(0, PanelStatusGroup::width)
        + round * (HUB_BUTTON + ISLAND_ITEM_GAP);

    let mut children: Vec<Box<dyn Widget>> = Vec::new();
    let weather_width = weather.as_ref().map_or(0, WeatherChip::width);
    if let Some(weather) = weather {
        children.push(Box::new(weather));
    }
    let room = side_width
        - weather_width
        - status_width
        - tokens.island_padding_start
        - tokens.island_padding_start;
    let tray_capacity = (room.max(0) / (SNI_W + ISLAND_ITEM_GAP)) as usize;
    // Always shown: others see the screen, or a recording runs.
    if open.sharing {
        children.push(Box::new(RecordingMark::sharing()));
    }
    if let Some(seconds) = open.recording {
        children.push(Box::new(RecordingMark::recording(seconds)));
    }
    for module in modules {
        match module {
            PanelModule::Tray => {
                for (idx, item) in status_notifier_items
                    .iter()
                    .take(tray_capacity.min(SNI_PANEL_IDS.len()))
                    .enumerate()
                {
                    // A themed icon in the bar's ink; else the item's own
                    // raster icon in its colours (a silhouette of a logo
                    // says nothing).
                    let icon = item
                        .icon_name
                        .as_deref()
                        .and_then(|name| crate::output_scale::icon(icon_cache, name, STATUS_ICON_SIZE))
                        .map(|mut icon| {
                            tint_pixmap_premul(&mut icon, text);
                            icon
                        })
                        .or_else(|| item.icon_pixmap.as_ref().and_then(|p| p.to_pixmap()));
                    children.push(Box::new(PanelChip::new(
                        SNI_PANEL_IDS[idx],
                        status_notifier_label(item).into_boxed_str(),
                        icon,
                        SNI_W,
                        false,
                    )));
                }
            }
            PanelModule::Status => {
                // One button for the side panel, then the session
                // (DESIGN.md, "Seitenleiste").
                if let Some(status) = status.take() {
                    // Only while updates wait, beside the tray's symbols.
                    if updates {
                        children.push(Box::new(RoundButton {
                            id: "panel-updates",
                            icon: updates_icon(text),
                            active: false,
                            dot: false,
                        }));
                    }
                    children.push(Box::new(status));
                    if session {
                        children.push(Box::new(RoundButton {
                            id: "panel-session",
                            icon: icon(Symbol::Power, text),
                            active: open.session,
                            dot: restart_pending && !open.session,
                        }));
                    }
                }
            }
        }
    }
    let width = row_width(&children);
    let island = island(
        tokens.island_padding_start,
        tokens.island_padding_start,
        ISLAND_ITEM_GAP,
        children,
    );
    (island, width)
}

// ── collect_click_zones ─────────────────────────────────────────────────────
