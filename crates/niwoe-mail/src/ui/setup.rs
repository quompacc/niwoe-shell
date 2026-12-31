//! Setting up an account: the address first, then its servers and the
//! password. The password is only asked for once the servers are in sight.

use niwoe_i18n::t;
use niwoe_mail::accounts::Account;
use niwoe_mail::address::Address;
use niwoe_mail::net::Trouble;
use niwoe_mail::providers::{hurdle, Hurdle};
use niwoe_mail::server::{Kind, Login, Security, Server, Setup, Wrong};
use niwoe_scene::field::{Edit, Field};
use niwoe_scene::keys::{Key, Mods};
use niwoe_sys::password;
use zeroize::Zeroizing;

/// A part of the card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Address,
    Host(Kind),
    Port(Kind),
    Security(Kind),
    User(Kind),
    Password,
    ByHand,
    Back,
    Go,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Address,
    /// Looking for the servers.
    Searching,
    Servers,
    /// Logging in, at this one.
    Trying(Kind),
}

/// A server as it is written.
#[derive(Default)]
pub struct Written {
    pub host: Field,
    pub port: Field,
    pub user: Field,
    pub start_tls: bool,
}

pub struct Draft {
    pub stage: Stage,
    pub address: Field,
    /// What was found, or nothing: then every value is written.
    pub found: Option<Setup>,
    pub by_hand: bool,
    pub written: [Written; 2],
    pub password: Zeroizing<String>,
    pub focus: Part,
    pub error: Option<String>,
}

/// What a press or a key wants.
#[derive(Debug, PartialEq, Eq)]
pub enum Wish {
    None,
    Redraw,
    Find(Address),
    Try(Box<Setup>, Address),
    /// Away from the card.
    Leave,
}

pub const KINDS: [Kind; 2] = [Kind::Imap, Kind::Smtp];

fn at(kind: Kind) -> usize {
    usize::from(kind == Kind::Smtp)
}

impl Written {
    fn of(server: &Server) -> Written {
        Written {
            host: Field::new(&server.host),
            port: Field::new(&server.port.to_string()),
            user: Field::new(&server.user),
            start_tls: server.security == Security::StartTls,
        }
    }

    pub fn security(&self) -> Security {
        match self.start_tls {
            true => Security::StartTls,
            false => Security::Tls,
        }
    }
}

impl Draft {
    pub fn new() -> Draft {
        Draft {
            stage: Stage::Address,
            address: Field::default(),
            found: None,
            by_hand: false,
            written: Default::default(),
            password: password::new(),
            focus: Part::Address,
            error: None,
        }
    }

    pub fn busy(&self) -> bool {
        matches!(self.stage, Stage::Searching | Stage::Trying(_))
    }

    /// Whether the card asks for the address only.
    pub fn is_first(&self) -> bool {
        matches!(self.stage, Stage::Address | Stage::Searching)
    }

    /// Whether the provider wants its own page in the browser.
    pub fn browser(&self) -> bool {
        let found = self.found.as_ref().filter(|_| !self.by_hand);
        found.is_some_and(|f| f.login == Login::Browser)
    }

    pub fn written(&self, kind: Kind) -> &Written {
        &self.written[at(kind)]
    }

    /// The fields in their order.
    fn fields(&self) -> Vec<Part> {
        if self.is_first() {
            return vec![Part::Address];
        }
        let mut all = Vec::new();
        if self.by_hand {
            for kind in KINDS {
                all.extend([Part::Host(kind), Part::Port(kind), Part::User(kind)]);
            }
        }
        if !self.browser() {
            all.push(Part::Password);
        }
        all
    }

    pub fn field(&mut self, part: Part) -> Option<&mut Field> {
        match part {
            Part::Address => Some(&mut self.address),
            Part::Host(kind) => Some(&mut self.written[at(kind)].host),
            Part::Port(kind) => Some(&mut self.written[at(kind)].port),
            Part::User(kind) => Some(&mut self.written[at(kind)].user),
            _ => None,
        }
    }

    /// What to know before the password is typed, or that there is none.
    pub fn note(&self) -> String {
        let Some(found) = self.found.as_ref().filter(|_| !self.by_hand) else {
            return t!("Your provider names these values, often under “IMAP”.").into();
        };
        let name = &found.name;
        if self.browser() {
            return t!(
                "{name} lets mail programs in only through its page in the browser. NIWOE cannot do that yet.",
                name = name
            );
        }
        match hurdle(found) {
            Some(Hurdle::AppPassword) => t!(
                "{name} wants an app password here, not your usual one. You make it in your account there.",
                name = name
            ),
            Some(Hurdle::SwitchOn) => t!(
                "IMAP must be switched on once in the settings of {name}, in the browser.",
                name = name
            ),
            Some(Hurdle::OwnPassword) => t!(
                "{name} has a password of its own for mail. You set it in your account there.",
                name = name
            ),
            None => t!("The password goes to these two servers only, encrypted.").into(),
        }
    }

    /// The search is over.
    pub fn searched(&mut self, found: Option<Setup>) {
        if self.stage != Stage::Searching {
            return;
        }
        self.stage = Stage::Servers;
        self.by_hand = found.is_none();
        self.focus = Part::Password;
        match &found {
            Some(found) => self.write(&found.clone()),
            None => {
                let user = self.address.text.trim().to_owned();
                self.written = Default::default();
                for kind in KINDS {
                    let written = &mut self.written[at(kind)];
                    written.user = Field::new(&user);
                    written.port = Field::new(&kind.port(Security::Tls).to_string());
                }
                self.error = Some(t!("Nothing found. Please write the servers down.").into());
                self.focus = Part::Host(Kind::Imap);
            }
        }
        self.found = found;
    }

    fn write(&mut self, setup: &Setup) {
        self.written = [Written::of(&setup.imap), Written::of(&setup.smtp)];
    }

    pub fn failed(&mut self, kind: Kind, trouble: Trouble) {
        self.stage = Stage::Servers;
        self.error = Some(said(kind, trouble, self.found.as_ref()));
    }

    /// Kept, not kept: the keyring did not take the password.
    pub fn not_kept(&mut self) {
        self.stage = Stage::Servers;
        self.error = Some(t!("The keyring did not take the password. Nothing was saved.").into());
    }

    pub fn press(&mut self, part: Part, known: impl Fn(&str) -> bool) -> Wish {
        if self.busy() && part != Part::Back {
            return Wish::None;
        }
        match part {
            Part::Go => return self.go(known),
            Part::Back => return self.back(),
            Part::ByHand => {
                self.by_hand = !self.by_hand;
                self.error = None;
                if let (false, Some(found)) = (self.by_hand, self.found.clone()) {
                    self.write(&found);
                }
                self.focus = match self.by_hand {
                    true => Part::Host(Kind::Imap),
                    false => Part::Password,
                };
            }
            Part::Security(kind) => {
                let written = &mut self.written[at(kind)];
                let usual = kind.port(written.security()).to_string();
                written.start_tls = !written.start_tls;
                // The port follows, unless it is one of its own.
                if [usual.as_str(), ""].contains(&written.port.text.trim()) {
                    let port = kind.port(written.security()).to_string();
                    written.port.set(&port);
                }
            }
            field => self.focus = field,
        }
        Wish::Redraw
    }

    /// One step back; what goes on is not waited for.
    fn back(&mut self) -> Wish {
        self.error = None;
        match self.stage {
            Stage::Address => return Wish::Leave,
            Stage::Trying(_) => self.stage = Stage::Servers,
            Stage::Searching | Stage::Servers => {
                self.stage = Stage::Address;
                self.focus = Part::Address;
                password::clear(&mut self.password);
            }
        }
        Wish::Redraw
    }

    fn go(&mut self, known: impl Fn(&str) -> bool) -> Wish {
        self.error = None;
        let Some(address) = Address::parse(&self.address.text) else {
            self.error = Some(t!("This is no mail address").into());
            return Wish::Redraw;
        };
        if self.is_first() {
            if known(&address.whole()) {
                self.error = Some(t!("This account is there already").into());
                return Wish::Redraw;
            }
            self.stage = Stage::Searching;
            return Wish::Find(address);
        }
        if self.browser() {
            return Wish::None;
        }
        let setup = match self.setup(&address) {
            Ok(setup) => setup,
            Err((part, said)) => {
                self.focus = part;
                self.error = Some(said.into());
                return Wish::Redraw;
            }
        };
        if self.password.is_empty() {
            self.focus = Part::Password;
            self.error = Some(t!("The password is missing").into());
            return Wish::Redraw;
        }
        self.stage = Stage::Trying(Kind::Imap);
        Wish::Try(Box::new(setup), address)
    }

    /// The servers as found or written.
    fn setup(&self, address: &Address) -> Result<Setup, (Part, &'static str)> {
        if let Some(found) = self.found.as_ref().filter(|_| !self.by_hand) {
            return Ok(found.clone());
        }
        let read = |kind| {
            let w = self.written(kind);
            let texts = (
                w.host.text.as_str(),
                w.port.text.as_str(),
                w.user.text.as_str(),
            );
            let read = Server::by_hand(kind, texts, w.security(), address);
            read.map_err(|wrong| match wrong {
                Wrong::Host => (Part::Host(kind), t!("This is no name of a server")),
                Wrong::Port => (Part::Port(kind), t!("A port is a number up to 65535")),
                Wrong::User => (Part::User(kind), t!("This user name cannot be")),
            })
        };
        Ok(Setup {
            name: match &self.found {
                Some(found) => found.name.clone(),
                None => address.domain.clone(),
            },
            login: Login::Password,
            imap: read(Kind::Imap)?,
            smtp: read(Kind::Smtp)?,
        })
    }

    pub fn key(&mut self, key: Key, mods: Mods, text: &str, known: impl Fn(&str) -> bool) -> Wish {
        match key {
            Key::Escape => return self.back(),
            _ if self.busy() => return Wish::None,
            Key::Enter => return self.go(known),
            Key::Tab => {
                let all = self.fields();
                let now = all.iter().position(|p| *p == self.focus).unwrap_or(0);
                let by = if mods.shift { all.len() - 1 } else { 1 };
                if let Some(next) = all.get((now + by) % all.len().max(1)) {
                    self.focus = *next;
                    if let Some(field) = self.field(*next) {
                        field.select_all();
                    }
                }
                return Wish::Redraw;
            }
            _ => {}
        }
        if self.focus == Part::Password {
            return self.key_password(key, mods, text);
        }
        let edit = self.field(self.focus).map(|f| f.key(key, mods, text));
        match edit {
            Some(Edit::Changed) => self.error = None,
            Some(Edit::Moved) => {}
            _ => return Wish::None,
        }
        Wish::Redraw
    }

    fn key_password(&mut self, key: Key, mods: Mods, text: &str) -> Wish {
        if self.browser() {
            return Wish::None;
        }
        match key {
            Key::BackSpace if mods.ctrl => password::clear(&mut self.password),
            Key::BackSpace => password::backspace(&mut self.password),
            _ if mods.ctrl || mods.alt => return Wish::None,
            _ => self.type_password(text),
        }
        self.error = None;
        Wish::Redraw
    }

    fn type_password(&mut self, text: &str) {
        for ch in text.chars().filter(|c| !c.is_control()) {
            password::push(&mut self.password, ch);
        }
    }

    pub fn pasted(&mut self, text: &str) {
        if self.busy() {
            return;
        }
        self.error = None;
        if self.focus == Part::Password {
            // What is copied often brings its line's end along.
            return self.type_password(text.trim());
        }
        let line: String = text.trim().chars().filter(|c| !c.is_control()).collect();
        if let Some(field) = self.field(self.focus) {
            field.insert(&line);
        }
    }
}

/// The account of what was tried.
pub fn account(id: u32, address: &Address, setup: Setup) -> Account {
    Account {
        id,
        address: address.whole(),
        name: niwoe_mail::accounts::own_name(),
        provider: setup.name,
        imap: setup.imap,
        smtp: setup.smtp,
        calendar: None,
        contacts: None,
    }
}

fn said(kind: Kind, trouble: Trouble, found: Option<&Setup>) -> String {
    let app = found.and_then(hurdle) == Some(Hurdle::AppPassword);
    match (trouble, kind) {
        (Trouble::Rejected, _) if app => t!("Not accepted. Is it an app password?"),
        (Trouble::Rejected, Kind::Imap) => t!("User name or password is wrong"),
        (Trouble::Rejected, Kind::Smtp) => {
            t!("Receiving works, but the server for sending does not accept the password")
        }
        (Trouble::AppPassword, _) => t!("The provider wants an app password here"),
        (Trouble::Off, _) => t!("IMAP is switched off for this account at the provider"),
        (Trouble::Unsafe, Kind::Imap) => t!("No safe connection to the server for receiving"),
        (Trouble::Unsafe, Kind::Smtp) => t!("No safe connection to the server for sending"),
        (Trouble::Network | Trouble::Timeout, Kind::Imap) => {
            t!("The server for receiving cannot be reached")
        }
        (Trouble::Network | Trouble::Timeout, Kind::Smtp) => {
            t!("The server for sending cannot be reached")
        }
        (Trouble::Answer, Kind::Imap) => t!("The server for receiving refused"),
        (Trouble::Answer, Kind::Smtp) => t!("The server for sending refused"),
    }
    .into()
}
