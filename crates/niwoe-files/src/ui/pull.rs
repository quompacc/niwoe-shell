//! Pulling the columns of the list wider and narrower.

use std::time::{Duration, Instant};

use niwoe_scene::columns::Pull;
use niwoe_tokens::Files;

use super::app::App;
use super::layout::Target;

const M: Files = Files::DEFAULT;

impl App {
    /// The edge being pulled, or else the one under the pointer.
    pub fn hot_edge(&self) -> Option<usize> {
        match (&self.pull, self.hover) {
            (Some(pull), _) => Some(pull.edge),
            (None, Target::Edge(edge)) => Some(edge),
            _ => None,
        }
    }

    /// A press on an edge takes it; the second one in a row gives all
    /// columns their first widths back.
    pub(super) fn press_edge(&mut self, edge: usize, x: f64) {
        let twice = Duration::from_millis(M.double_click);
        let again = self
            .edge_pressed
            .take()
            .is_some_and(|t| t.elapsed() < twice);
        if again {
            self.settings.widths.clear();
            self.keep_settings();
            return;
        }
        self.edge_pressed = Some(Instant::now());
        self.pull = Some(Pull::new(edge, x as f32, self.columns().widths()));
    }

    /// The pointer went to `x` with an edge in hand.
    pub(super) fn pull_to(&mut self, x: f64) -> bool {
        let Some(pull) = &self.pull else {
            return false;
        };
        let widths = pull.at(x as f32, M.name_min as f32);
        if widths == self.columns().widths() {
            return false;
        }
        let shown: Vec<_> = self.columns().shown().map(|(c, _, _)| c).collect();
        for (column, w) in shown.into_iter().zip(&widths[1..]) {
            self.settings.widths.insert(column, *w as u32);
        }
        // No double click after it was moved.
        self.edge_pressed = None;
        true
    }

    /// Let go of the edge; whether there was one.
    pub(super) fn end_pull(&mut self) -> bool {
        let pulled = self.pull.take().is_some();
        if pulled {
            self.keep_settings();
        }
        pulled
    }
}

#[cfg(test)]
mod tests {
    use super::super::app_tests::list_app;
    use super::*;
    use niwoe_scene::keys::Mods;

    #[test]
    fn pulling_an_edge_makes_room_for_the_name_and_is_kept() {
        let mut app = list_app();
        let heads = app.layout.heads;
        let y = f64::from(heads.y + heads.h / 2.0);
        let at = |app: &App, n: usize| f64::from(heads.x + app.columns().edges().nth(n).unwrap());
        let before = app.columns().widths();
        let x = at(&app, 0);
        app.moved(x, y);
        assert_eq!(app.hot_edge(), Some(0));
        app.press(x, y, Mods::default());
        assert!(app.moved(x + 30.0, y));
        app.release(x + 30.0, y, Mods::default());
        let after = app.columns().widths();
        assert_eq!(after[0], before[0] + 30.0);
        assert_eq!(after[1], before[1] - 30.0);
        // It was no click on a head, and the edge is where it was put.
        assert_eq!(app.browser.sort, niwoe_folder::browser::Sort::Name);
        assert!((at(&app, 0) - x - 30.0).abs() < 1.0);
        // Twice in a row: as at first.
        let x = at(&app, 0);
        for _ in 0..2 {
            app.press(x, y, Mods::default());
            app.release(x, y, Mods::default());
        }
        assert_eq!(app.columns().widths(), before);
    }
}
