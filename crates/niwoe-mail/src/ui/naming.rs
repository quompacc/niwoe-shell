//! The name others see in the mails of an account, on its page.

use niwoe_scene::field::{Edit, Field};
use niwoe_scene::input::inner;
use niwoe_scene::keys::{Key, Mods};
use niwoe_scene::kit::Rect;
use niwoe_tokens::Input;

use super::app::{Action, App, M};
use super::mails::Want;

const I: Input = Input::DEFAULT;

impl App {
    /// Under the servers; its caption stands over it.
    pub fn name_place(&self) -> Rect {
        let r = self.servers();
        let y = r.bottom() + (M.gap + I.caption) as f32;
        Rect::new(r.x, y, r.w, I.field as f32)
    }

    pub fn press_name(&mut self, x: f64, extend: bool) {
        let place = inner(self.name_place());
        let Some(account) = self.account() else {
            return;
        };
        if self.naming.as_ref().is_none_or(|n| n.0 != account.id) {
            self.naming = Some((account.id, Field::new(&account.name)));
        }
        if let Some((_, field)) = &mut self.naming {
            field.click(x as f32 - place.x, I.text, extend);
        }
    }

    /// The field is left: what stands in it counts.
    pub fn named(&mut self) {
        let Some((id, field)) = self.naming.take() else {
            return;
        };
        let name = field.text.trim();
        let account = self.accounts.all.iter_mut().find(|a| a.id == id);
        if let Some(account) = account.filter(|a| a.name != name) {
            name.clone_into(&mut account.name);
            self.mails.wants.push(Want::Accounts);
        }
    }

    pub fn name_key(&mut self, key: Key, mods: Mods, text: &str) -> Action {
        if mods.ctrl && key == Key::Char('v') {
            return Action::Paste;
        }
        if matches!(key, Key::Enter | Key::Escape | Key::Tab) {
            self.named();
            return Action::Redraw;
        }
        let edit = self.naming.as_mut().map(|(_, f)| f.key(key, mods, text));
        match edit {
            Some(Edit::Changed | Edit::Moved) => Action::Redraw,
            _ => Action::None,
        }
    }
}
