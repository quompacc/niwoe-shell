use super::super::tend_band::MAX_STEPS;
use super::*;

fn side(name: &str, width: f64) -> Side {
    Side {
        name: name.into(),
        width,
        height: 1440.0,
    }
}

pub(super) fn band() -> Band {
    Band {
        sides: Some(Sides {
            main: side("A", 2560.0),
            next: side("B", 2560.0),
            mirrors: Vec::new(),
        }),
        ..Band::default()
    }
}

/// A small niri: enough of it to carry out the steps.
pub(super) struct Niri {
    pub(super) now: Now,
    next_id: u64,
}

impl Niri {
    pub(super) fn new(named: &[&str]) -> Self {
        let mut niri = Self {
            now: Now {
                workspaces: Vec::new(),
                windows: Vec::new(),
            },
            next_id: 1,
        };
        for name in named {
            niri.workspace("A", Some(name));
        }
        niri.workspace("A", None);
        niri.workspace("B", None);
        niri.now.workspaces[0].is_active = true;
        niri.now.workspaces[0].is_focused = true;
        niri.workspace_mut(|w| w.output.as_deref() == Some("B"))
            .is_active = true;
        niri
    }

    fn workspace(&mut self, output: &str, name: Option<&str>) {
        let id = self.next_id;
        self.next_id += 1;
        self.now.workspaces.push(Workspace {
            id,
            idx: u8::MAX,
            name: name.map(Into::into),
            output: Some(output.into()),
            is_urgent: false,
            is_active: false,
            is_focused: false,
            active_window_id: None,
        });
    }

    fn workspace_mut(&mut self, which: impl Fn(&Workspace) -> bool) -> &mut Workspace {
        self.now.workspaces.iter_mut().find(|w| which(w)).unwrap()
    }

    /// As niri does it: numbers without gaps, an empty workspace at the end
    /// of every monitor, and no other empty one without a name.
    fn tidy_up(&mut self) {
        for output in ["A", "B"] {
            let on = |w: &Workspace| w.output.as_deref() == Some(output);
            if !self.now.workspaces.iter().any(on) {
                continue;
            }
            let mut row: Vec<u64> = self.numbers(output);
            let free = |niri: &Self, id: u64| {
                let w = niri.now.workspaces.iter().find(|w| w.id == id).unwrap();
                w.name.is_none() && niri.now.is_empty(id)
            };
            if row.last().is_none_or(|last| !free(self, *last)) {
                self.workspace(output, None);
                row.push(self.next_id - 1);
            }
            let last = *row.last().unwrap();
            let shown = self.now.shown_on(output).map(|w| w.id);
            row.retain(|id| *id == last || Some(*id) == shown || !free(self, *id));
            self.now
                .workspaces
                .retain(|w| w.output.as_deref() != Some(output) || row.contains(&w.id));
            for (at, id) in row.iter().enumerate() {
                self.workspace_mut(|w| w.id == *id).idx = at as u8 + 1;
            }
        }
    }

    /// The workspaces of a monitor from top to bottom.
    fn numbers(&self, output: &str) -> Vec<u64> {
        let on = |w: &&Workspace| w.output.as_deref() == Some(output);
        let mut row: Vec<_> = self.now.workspaces.iter().filter(on).collect();
        row.sort_by_key(|w| w.idx);
        row.into_iter().map(|w| w.id).collect()
    }

    /// The workspace shown with this number, as niri's keys choose it.
    fn key(&mut self, number: u8) {
        let focused = self.now.workspaces.iter().find(|w| w.is_focused).unwrap();
        let output = focused.output.clone().unwrap();
        let id = self.numbers(&output)[usize::from(number) - 1];
        self.show(id);
    }

    /// The windows from left to right.
    fn row(&self, workspace: u64) -> Vec<u64> {
        let columns = self.now.columns(workspace);
        columns.into_iter().flat_map(|c| c.windows).collect()
    }

    fn arrange(&mut self, workspace: u64, row: &[u64]) {
        for (at, id) in row.iter().enumerate() {
            let window = self.now.windows.iter_mut().find(|w| w.id == *id).unwrap();
            window.workspace_id = Some(workspace);
            window.layout.pos_in_scrolling_layout = Some((at + 1, 1));
        }
    }

    fn put(&mut self, id: u64, workspace: u64) {
        let from = self.now.windows.iter().find(|w| w.id == id);
        let from = from.and_then(|w| w.workspace_id).unwrap();
        let mut left = self.row(from);
        left.retain(|w| *w != id);
        self.arrange(from, &left);
        let mut row = self.row(workspace);
        row.retain(|w| *w != id);
        row.push(id);
        self.arrange(workspace, &row);
    }

    fn focused(&self) -> u64 {
        self.now.windows.iter().find(|w| w.is_focused).unwrap().id
    }

    pub(super) fn show(&mut self, id: u64) {
        let all = &mut self.now.workspaces;
        let output = all.iter().find(|w| w.id == id).unwrap().output.clone();
        for w in all {
            if w.output == output {
                w.is_active = w.id == id;
            }
            w.is_focused = w.id == id;
        }
        let first = self.row(id).first().copied();
        for w in &mut self.now.windows {
            w.is_focused = Some(w.id) == first;
        }
    }

    fn focus(&mut self, id: u64) {
        let window = self.now.windows.iter().find(|w| w.id == id).unwrap();
        let on = window.workspace_id.unwrap();
        self.show(on);
        self.workspace_mut(|w| w.id == on).active_window_id = Some(id);
        for w in &mut self.now.windows {
            w.is_focused = w.id == id;
        }
    }

    fn open(&mut self, id: u64, workspace: u64, width: f64, focus: bool) {
        let place = self.row(workspace).len() + 1;
        self.now.windows.push(
            serde_json::from_value(serde_json::json!({
                "id": id, "title": null, "app_id": null, "pid": null,
                "workspace_id": workspace, "is_focused": false,
                "is_floating": false, "is_urgent": false,
                "layout": {"pos_in_scrolling_layout": [place, 1],
                           "tile_size": [width, 1400.0], "window_size": [1, 1],
                           "tile_pos_in_workspace_view": null,
                           "window_offset_in_tile": [0.0, 0.0]},
                "focus_timestamp": null
            }))
            .unwrap(),
        );
        if focus {
            self.focus(id);
        }
    }

    fn close(&mut self, id: u64) {
        let gone = self.now.windows.iter().position(|w| w.id == id).unwrap();
        let from = self.now.windows.remove(gone).workspace_id.unwrap();
        let row = self.row(from);
        self.arrange(from, &row);
        if let Some(first) = row.first() {
            self.focus(*first);
        }
    }

    pub(super) fn run(&mut self, action: Action) {
        let id_of = |reference: To| match reference {
            To::Id(id) => id,
            other => panic!("{other:?}"),
        };
        match action {
            Action::FocusWindow { id } => self.focus(id),
            Action::FocusWorkspace { reference, .. } => self.show(id_of(reference)),
            Action::MoveWindowToWorkspace {
                window_id,
                reference,
                ..
            } => self.put(window_id.unwrap(), id_of(reference)),
            Action::MoveColumnToWorkspace { reference, .. } => {
                let id = self.focused();
                self.put(id, id_of(reference));
            }
            Action::MoveColumnToFirst { .. } => {
                let id = self.focused();
                let on = self.now.windows.iter().find(|w| w.id == id);
                let on = on.unwrap().workspace_id.unwrap();
                let mut row = self.row(on);
                row.retain(|w| *w != id);
                row.insert(0, id);
                self.arrange(on, &row);
            }
            Action::MoveColumnToLast { .. } => {
                let id = self.focused();
                let on = self.now.windows.iter().find(|w| w.id == id);
                self.put(id, on.unwrap().workspace_id.unwrap());
            }
            Action::SetWorkspaceName { name, workspace } => {
                let id = id_of(workspace.unwrap());
                self.workspace_mut(|w| w.id == id).name = Some(name);
            }
            Action::UnsetWorkspaceName { reference } => {
                let id = id_of(reference.unwrap());
                self.workspace_mut(|w| w.id == id).name = None;
            }
            Action::MoveWorkspaceToMonitor { output, reference } => {
                let id = id_of(reference.unwrap());
                // niri drops an empty one on the way.
                let empty = self.now.is_empty(id);
                let w = self.workspace_mut(|w| w.id == id);
                if empty && w.name.is_none() {
                    self.now.workspaces.retain(|w| w.id != id);
                    return;
                }
                w.output = Some(output);
                w.is_active = false;
                w.idx = u8::MAX - 1;
            }
            Action::MoveWorkspaceToIndex { index, reference } => {
                let id = id_of(reference.unwrap());
                let output = self.workspace_mut(|w| w.id == id).output.clone();
                let mut row = self.numbers(&output.unwrap());
                row.retain(|w| *w != id);
                row.insert(index - 1, id);
                for (at, id) in row.iter().enumerate() {
                    self.workspace_mut(|w| w.id == *id).idx = at as u8 + 1;
                }
            }
            Action::MoveWindowToMonitor { id, output } => {
                let to = self.now.shown_on(&output).unwrap().id;
                self.put(id.unwrap(), to);
            }
            Action::FocusMonitor { output } => {
                let to = self.now.shown_on(&output).unwrap().id;
                self.show(to);
            }
            other => panic!("{other:?}"),
        }
    }

    pub(super) fn settle(&mut self, band: &mut Band) {
        self.tidy_up();
        for _ in 0..MAX_STEPS {
            let Some(step) = band.step(&self.now) else {
                return;
            };
            for action in step {
                let named = matches!(action, Action::SetWorkspaceName { .. });
                self.run(action);
                // niri adds no empty workspace then.
                if !named {
                    self.tidy_up();
                }
            }
        }
        panic!("the rules undo each other");
    }

    /// What the two monitors show, from left to right.
    fn seen(&self) -> [Vec<u64>; 2] {
        ["A", "B"].map(|output| self.row(self.now.shown_on(output).unwrap().id))
    }
}

#[test]
fn the_strip_goes_on_on_the_next_monitor_and_comes_back() {
    let (mut niri, mut band) = (Niri::new(&["Web"]), band());
    for id in [11, 12] {
        niri.open(id, 1, 1274.0, true);
        niri.settle(&mut band);
    }
    assert_eq!(niri.seen(), [vec![11, 12], vec![]]);
    niri.open(13, 1, 1274.0, true);
    niri.settle(&mut band);
    assert_eq!(niri.seen(), [vec![11, 12], vec![13]]);
    assert_eq!(niri.focused(), 13, "the new window keeps the focus");
    niri.focus(12);
    niri.open(14, 1, 1274.0, true);
    niri.settle(&mut band);
    assert_eq!(niri.seen(), [vec![11, 12], vec![14, 13]]);
    niri.close(11);
    niri.settle(&mut band);
    assert_eq!(niri.seen(), [vec![12, 14], vec![13]]);
    niri.close(12);
    niri.settle(&mut band);
    assert_eq!(niri.seen(), [vec![14, 13], vec![]]);
}

#[test]
fn a_window_opened_without_the_focus_gets_it_in_its_place() {
    let (mut niri, mut band) = (Niri::new(&["Web"]), band());
    niri.open(11, 1, 1274.0, true);
    niri.settle(&mut band);
    for id in [12, 13] {
        niri.open(id, 1, 1274.0, false);
        niri.settle(&mut band);
        assert_eq!(niri.focused(), id);
    }
    assert_eq!(niri.seen(), [vec![11, 12], vec![13]]);
}

#[test]
fn a_window_put_on_the_next_monitor_by_hand_stays() {
    let (mut niri, mut band) = (Niri::new(&["Web"]), band());
    niri.open(11, 1, 1274.0, true);
    niri.open(12, 1, 1274.0, true);
    niri.settle(&mut band);
    let free = niri.now.shown_on("B").unwrap().id;
    niri.put(12, free);
    niri.focus(12);
    niri.settle(&mut band);
    assert_eq!(niri.seen(), [vec![11], vec![12]]);
    // The others still fill the main monitor first.
    for id in [13, 14] {
        niri.focus(11);
        niri.open(id, 1, 1274.0, true);
        niri.settle(&mut band);
    }
    assert_eq!(niri.seen(), [vec![11, 13], vec![14, 12]]);
    niri.close(11);
    niri.close(13);
    niri.settle(&mut band);
    assert_eq!(niri.seen(), [vec![14], vec![12]]);
}

#[test]
fn a_window_brought_back_by_hand_sends_the_last_one_over() {
    let (mut niri, mut band) = (Niri::new(&["Web"]), band());
    for id in [11, 12, 13] {
        niri.open(id, 1, 1274.0, true);
        niri.settle(&mut band);
    }
    niri.put(13, 1);
    niri.focus(13);
    niri.settle(&mut band);
    assert_eq!(niri.seen(), [vec![11, 13], vec![12]]);
    assert_eq!(niri.focused(), 13);
}

#[test]
fn both_monitors_are_switched_together() {
    let (mut niri, mut band) = (Niri::new(&["Web", "Code"]), band());
    for id in [11, 12, 13] {
        niri.open(id, 1, 1274.0, true);
        niri.settle(&mut band);
    }
    niri.show(2);
    niri.settle(&mut band);
    assert!(niri.seen().iter().all(Vec::is_empty));
    niri.show(1);
    niri.settle(&mut band);
    assert_eq!(niri.seen(), [vec![11, 12], vec![13]]);
    assert_eq!(niri.focused(), 11, "the focus stays on the main monitor");
    niri.show(2);
    niri.settle(&mut band);
    // The taskbar picks a window that lies on the next monitor.
    niri.focus(13);
    niri.settle(&mut band);
    assert_eq!(niri.seen(), [vec![11, 12], vec![13]]);
    assert_eq!(niri.focused(), 13);
}

#[test]
fn every_workspace_has_its_part_in_the_same_order() {
    let (mut niri, mut band) = (Niri::new(&["Web", "Code", "Music"]), band());
    let paired = |niri: &Niri| {
        let parts = niri.numbers("B");
        let parts = parts.iter().filter_map(|id| {
            let w = niri.now.workspaces.iter().find(|w| w.id == *id).unwrap();
            continues(w)
        });
        assert_eq!(parts.collect::<Vec<_>>(), niri.numbers("A"));
    };
    niri.settle(&mut band);
    paired(&niri);
    // The page "Workspaces" sorts them anew.
    niri.run(Action::MoveWorkspaceToIndex {
        index: 1,
        reference: Some(To::Id(3)),
    });
    niri.settle(&mut band);
    paired(&niri);
    assert_eq!(niri.numbers("A")[..3], [3, 1, 2]);
}

#[test]
fn the_keys_for_workspaces_mean_the_same_on_both_monitors() {
    let (mut niri, mut band) = (Niri::new(&["Web", "Code"]), band());
    for id in [11, 12, 13] {
        niri.open(id, 1, 1274.0, true);
        niri.settle(&mut band);
    }
    assert_eq!(niri.focused(), 13);
    niri.key(2);
    niri.settle(&mut band);
    assert_eq!(niri.now.shown_on("A").unwrap().id, 2);
    let focused = niri.now.workspaces.iter().find(|w| w.is_focused).unwrap();
    assert_eq!(
        focused.output.as_deref(),
        Some("B"),
        "the focus stays there"
    );
    niri.key(1);
    niri.settle(&mut band);
    assert_eq!(niri.seen(), [vec![11, 12], vec![13]]);
}

#[test]
fn a_new_window_does_not_take_the_focus_from_a_film() {
    let (mut niri, mut band) = (Niri::new(&["Web"]), band());
    niri.open(11, 1, 1274.0, true);
    niri.settle(&mut band);
    niri.now.windows[0].layout.tile_size = (2560.0, 1440.0);
    niri.open(12, 1, 1274.0, false);
    niri.settle(&mut band);
    assert_eq!(niri.focused(), 11);
}

#[test]
fn mirrored_monitors_hold_only_the_picture() {
    let (mut niri, mut band) = (Niri::new(&["Web"]), band());
    for id in [11, 12, 13] {
        niri.open(id, 1, 1274.0, true);
        niri.settle(&mut band);
    }
    band.sides.as_mut().unwrap().mirrors = vec!["B".into()];
    // Its window opened on the wrong monitor.
    niri.open(20, 1, 2560.0, true);
    let picture = niri.now.windows.last_mut().unwrap();
    picture.app_id = Some(crate::mirror::APP_ID.into());
    picture.title = Some(crate::mirror::title("B"));
    niri.settle(&mut band);
    assert_eq!(niri.seen(), [vec![11, 12, 13], vec![20]]);
    let focused = niri.now.workspaces.iter().find(|w| w.is_focused).unwrap();
    assert_eq!(focused.output.as_deref(), Some("A"));
    // Extended again, the strip goes on over there.
    band.sides.as_mut().unwrap().mirrors.clear();
    niri.close(20);
    niri.settle(&mut band);
    assert_eq!(niri.seen()[0], [11, 12]);
    assert_eq!(niri.seen()[1], [13]);
}

#[test]
fn a_program_started_over_there_opens_there() {
    let (mut niri, mut band) = (Niri::new(&["Web"]), band());
    for id in [11, 12, 13] {
        niri.open(id, 1, 1274.0, true);
        niri.settle(&mut band);
    }
    // niri's rule for the program puts it on the named workspace.
    niri.open(14, 1, 1274.0, false);
    niri.settle(&mut band);
    assert_eq!(niri.seen(), [vec![11, 12], vec![13, 14]]);
    assert_eq!(niri.focused(), 14);
    // Nobody put it there by hand: it fills a gap like the others.
    niri.close(13);
    niri.close(12);
    niri.settle(&mut band);
    assert_eq!(niri.seen(), [vec![11, 14], vec![]]);
}

#[test]
fn monitors_of_another_size_do_not_send_a_window_to_and_fro() {
    let (mut niri, mut band) = (Niri::new(&["Web"]), band());
    band.sides.as_mut().unwrap().next.width = 1280.0;
    niri.open(11, 1, 1700.0, true);
    niri.open(12, 1, 1274.0, true);
    niri.settle(&mut band);
    // Over there the half is half as wide.
    let over = niri.now.windows.iter_mut().find(|w| w.id == 12).unwrap();
    over.layout.tile_size.0 = 634.0;
    band.room = true;
    niri.settle(&mut band);
    assert_eq!(niri.seen(), [vec![11], vec![12]]);
}

#[test]
fn a_film_on_the_whole_monitor_moves_nothing() {
    let (mut niri, mut band) = (Niri::new(&["Web"]), band());
    niri.open(11, 1, 1274.0, true);
    niri.open(12, 1, 1274.0, true);
    niri.settle(&mut band);
    let film = niri.now.windows.iter_mut().find(|w| w.id == 11).unwrap();
    film.layout.tile_size = (2560.0, 1440.0);
    niri.settle(&mut band);
    assert_eq!(niri.seen(), [vec![11, 12], vec![]]);
}

#[test]
fn without_the_next_monitor_every_window_goes_home() {
    let (mut niri, mut band) = (Niri::new(&["Web"]), band());
    for id in [11, 12, 13] {
        niri.open(id, 1, 1274.0, true);
        niri.settle(&mut band);
    }
    // The shell does not know yet that the monitor is gone.
    for w in &mut niri.now.workspaces {
        if w.output.as_deref() == Some("B") {
            w.output = Some("A".into());
            w.is_active = false;
        }
    }
    niri.settle(&mut band);
    assert_eq!(niri.row(1), [11, 12, 13]);
}

#[test]
fn nothing_moves_until_the_shell_knows_the_monitors_too() {
    let (mut niri, mut band) = (Niri::new(&["Web"]), band());
    for id in [11, 12, 13] {
        niri.open(id, 1, 1274.0, true);
        niri.settle(&mut band);
    }
    let mut started_anew = Band::default();
    assert!(started_anew.step(&niri.now).is_none());
    assert_eq!(niri.seen(), [vec![11, 12], vec![13]]);
}

#[test]
fn closing_the_last_window_over_there_goes_back() {
    let (mut niri, mut band) = (Niri::new(&["Web"]), band());
    for id in [11, 12, 13, 14] {
        niri.open(id, 1, 1274.0, true);
        niri.settle(&mut band);
    }
    assert_eq!(niri.seen()[1].len(), 2);
    niri.focus(12);
    niri.focus(13);
    niri.settle(&mut band);
    niri.close(13);
    niri.settle(&mut band);
    assert_eq!(niri.focused(), 14, "one is left over there");
    niri.close(14);
    niri.settle(&mut band);
    assert_eq!(niri.focused(), 12, "the one in use on the main monitor");
}

#[test]
fn an_empty_monitor_can_have_the_focus() {
    let (mut niri, mut band) = (Niri::new(&["Web"]), band());
    niri.open(11, 1, 1274.0, true);
    niri.settle(&mut band);
    let part = niri.now.shown_on("B").unwrap().id;
    niri.show(part);
    niri.settle(&mut band);
    assert!(niri.now.shown_on("B").unwrap().is_focused);
}

#[test]
fn a_window_held_by_the_mouse_changes_nothing() {
    let (mut niri, mut band) = (Niri::new(&["Web"]), band());
    for id in [11, 12, 13] {
        niri.open(id, 1, 1274.0, true);
        niri.settle(&mut band);
    }
    let next = niri.now.shown_on("B").unwrap().id;
    let held = niri.now.on(next).next().unwrap().id;
    niri.focus(held);
    niri.settle(&mut band);
    let mut hold = |on| {
        let window = niri.now.windows.iter_mut().find(|w| w.id == held);
        window.unwrap().workspace_id = on;
        band.step(&niri.now)
    };
    assert!(hold(None).is_none(), "the focus stays over there");
    assert!(hold(Some(next)).is_none());
}
