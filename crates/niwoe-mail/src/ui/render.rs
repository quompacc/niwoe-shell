//! Drawing the window.

use niwoe_i18n::t;
use niwoe_mail::cal::Kind as LinkKind;
use niwoe_mail::net::Trouble;
use niwoe_mail::post::Shut;
use niwoe_mail::server::{Kind, Security, Server};
use niwoe_mail::store::{ListScope, Stage as Way};
use niwoe_mail::sync::Connection;
use niwoe_scene::draw::{line_height, symbol, text, text_centered};
use niwoe_scene::field::Field;
use niwoe_scene::input::{button, ground, inner, password, strong, top_in, typed};
use niwoe_scene::kit::{button_ground, clipped, round_fill, side_ground, text_fit, text_in, Rect};
use niwoe_scene::side::Row;
use niwoe_scene::window;
use niwoe_tokens::{FileDialog, Input, Palette};
use niwoe_ui::effect::Symbol;
use tiny_skia::{Pixmap, PixmapMut};

use super::app::{App, Target, M};
use super::area::{rail, Area};
use super::dates::When;
use super::mails::shelf_word;
use super::people::Who;
use super::place::{back_word, go_word, hand_word};
use super::render_dates::{color, dates};
use super::render_hours::column;
use super::render_mails::{mails, over, Scratch};
use super::render_people::people;
use super::render_writing::writing;
use super::setup::{Draft, Part, Stage, KINDS};

/// What a picture is drawn with.
pub type Frame<'a> = niwoe_scene::window::Frame<'a, Scratch>;

pub fn render(bytes: &mut [u8], width: u32, height: u32, app: &App, frame: &mut Frame) {
    let (style, back, scratch) = (frame.style, frame.ground, &mut *frame.scratch);
    bytes.fill(0);
    let Some(mut out) = niwoe_ui::scale::canvas(bytes, width, height) else {
        return;
    };
    let out = &mut out;
    let p = style.palette;
    let all = Rect::new(0.0, 0.0, width as f32, height as f32);
    round_fill(out, all, 0.0, back);
    match (&app.setup, &app.broken) {
        (Some(draft), _) => setup(out, app, draft, p),
        (None, Some(why)) => broken(out, app, why, p),
        (None, None) => {
            rail(out, app, p);
            side(out, app, p, &mut scratch.side);
            // In a narrow window the page takes the place of the list.
            let beside = app.writing_pane().x > M.side as f32;
            match (&app.desk.writing, app.shows_mails()) {
                _ if app.area == Area::People => people(out, app, p, scratch),
                _ if app.area == Area::Dates => dates(out, app, p, &mut scratch.read),
                (None, false) => account(out, app, p),
                (Some(_), _) if !beside => {}
                _ => mails(out, app, p, scratch),
            }
            if let Some(page) = app.desk.writing.as_ref().filter(|_| app.area == Area::Mail) {
                writing(out, app, page, p, &mut scratch.read);
            }
        }
    }
    for (button, r) in window::places(app.frame, app.width as f32) {
        let touch = app.touch.on(Target::Frame(button));
        window::paint(out, p, (button, r), app.frame.filled, touch);
    }
    over(out, app, style);
    niwoe_scene::kit::swap_channels(bytes);
}

// ---- the left column ----

fn side(out: &mut PixmapMut, app: &App, p: Palette, scratch: &mut Option<Pixmap>) {
    side_ground(
        out,
        p,
        Rect::new(
            M.rail as f32,
            0.0,
            (M.side - M.rail) as f32,
            app.height as f32,
        ),
    );
    let head = Rect::new(app.add_row().x, 0.0, M.side as f32, M.head as f32);
    let pad = M.row_pad as f32;
    text_in(out, app.area.word(), M.small, head, pad, p.text_dim);
    if app.area == Area::Dates {
        column(out, app, p);
    }
    let area = app.side_rows();
    clipped(out, scratch, area, |out| {
        for (i, target) in app.side().into_iter().enumerate() {
            let mut r = app.row(i);
            r.x -= area.x;
            r.y -= area.y;
            if r.bottom() > 0.0 && r.y < area.h {
                row(out, app, target, r, p);
            }
        }
    });
    row(out, app, app.add_target(), app.add_row(), p);
}

fn row(out: &mut PixmapMut, app: &App, target: Target, r: Rect, p: Palette) {
    let mails = &app.mails;
    let writes = app.desk.writing.is_some();
    let (mut sign, mut name, mut count, mut depth) = (Symbol::Plus, t!("Add account"), 0, 0);
    let mut ink = p.text_dim;
    let owned = app
        .side()
        .iter()
        .any(|t| matches!(t, Target::Date(When::Owner(_))));
    let here = match target {
        Target::New if app.area == Area::Dates => {
            (sign, name) = (Symbol::Pencil, t!("New appointment"));
            app.plans() && app.dates.form.as_ref().is_some_and(|f| f.is_new())
        }
        Target::New => {
            (sign, name) = (Symbol::Pencil, t!("Write a mail"));
            app.desk.writing.as_ref().is_some_and(|w| !w.kept)
        }
        Target::Letter(id) => {
            if let Some(letter) = app.desk.letters.iter().find(|l| l.id == id) {
                let said = [&letter.subject, &letter.to].into_iter();
                let said = said.map(|s| s.trim()).find(|s| !s.is_empty());
                (name, depth) = (said.unwrap_or(t!("(no subject)")), 1);
                sign = match letter.stage {
                    Way::Written => Symbol::Document,
                    Way::Waits | Way::Leaves | Way::Sent => Symbol::Send,
                    Way::Failed | Way::Unsure => Symbol::Warning,
                };
                if sign == Symbol::Warning {
                    ink = p.warning;
                }
            }
            app.desk.writing.as_ref().is_some_and(|w| w.id == id)
        }
        Target::All => {
            (sign, name, count) = (Symbol::Mail, t!("All inboxes"), mails.unread());
            !writes && mails.scope == Some(ListScope::Unified)
        }
        Target::Join(_) => {
            name = match app.kind() {
                LinkKind::Dates => t!("Connect calendars"),
                LinkKind::People => t!("Connect contacts"),
            };
            app.links.on
        }
        Target::Who(Who::All) => {
            (sign, name) = (Symbol::User, t!("All contacts"));
            app.people.book.is_none() && !app.links.on
        }
        Target::Who(Who::Book(id)) => {
            sign = Symbol::Document;
            let book = app.people.books.iter().find(|b| b.id == id);
            name = book.map_or("", |b| app.book_word(b));
            app.people.book == Some(id) && !app.links.on
        }
        Target::Date(When::Owner(id)) => {
            let account = app.accounts.all.iter().find(|a| a.id == id);
            (sign, name) = (Symbol::User, account.map_or("", |a| &a.address));
            false
        }
        Target::Date(When::Calendar(id)) => {
            if let Some(calendar) = app.dates.calendar(id) {
                (name, depth) = (&calendar.name, usize::from(owned));
                (sign, ink) = match calendar.shown {
                    true => (Symbol::CheckCircle, color(app, id, p)),
                    false => (Symbol::Minus, p.text_dim),
                };
            }
            false
        }
        Target::Account(i) => {
            (sign, name) = (Symbol::User, &app.accounts.all[i].address);
            if app.needs_help(i) {
                (sign, ink) = (Symbol::Warning, p.warning);
            }
            !writes && mails.scope.is_none() && i == app.chosen
        }
        Target::Shelf(id) => {
            if let Some(shelf) = mails.shelf(id) {
                (name, sign) = shelf_word(shelf);
                (count, depth) = (shelf.unread, shelf.depth + 1);
            }
            !writes && mails.scope == Some(ListScope::Folder(id))
        }
        _ => false,
    };
    let here = here && app.setup.is_none();
    if here {
        ink = p.accent;
    }
    let count = (count > 0).then(|| (count.to_string(), p.text_dim));
    let line = Row {
        sign,
        ink,
        name,
        count,
        depth,
        here,
    };
    niwoe_scene::side::paint(out, r, &line, app.touch.on(target), p);
}

fn account(out: &mut PixmapMut, app: &App, p: Palette) {
    let Some(account) = app.account() else { return };
    let body = app.body();
    strong(
        out,
        &account.address,
        M.title,
        (body.x, body.y),
        body.w,
        p.text,
    );
    let y = body.y + line_height(M.title) + M.gap_small as f32;
    let (doing, wrong) = doing(app);
    let below = format!("{} · {doing}", account.provider);
    let ink = if wrong { p.warning } else { p.text_dim };
    text_fit(out, &below, M.text, body.x, y, body.w, ink);
    servers(out, app.servers(), [&account.imap, &account.smtp], p);
    let r = app.name_place();
    let naming = app.naming.as_ref().filter(|n| n.0 == account.id);
    ground(out, t!("Your name in mails"), r, naming.is_some(), p);
    let stands = Field::new(&account.name);
    let field = naming.map_or(&stands, |n| &n.1);
    typed(
        out,
        field,
        inner(r),
        naming.is_some(),
        t!("Only the address"),
        p,
    );
    if app.removing {
        let r = app.removing_note();
        let said = t!("Your mail stays at the provider, drafts stay here.");
        text_fit(out, said, M.text, r.x, r.y, body.w, p.warning);
    }
    for (target, word, r) in app.buttons() {
        let main = app.removing && target == Target::Remove;
        button(out, r, word, (main, true), app.touch.on(target), p);
    }
}

/// How the account is doing, and whether that needs the user.
fn doing(app: &App) -> (String, bool) {
    if let Some(shut) = app.shut {
        return (shut_word(shut).into(), true);
    }
    let Some(state) = app.state() else {
        return (t!("Connecting …").into(), false);
    };
    let kept = t!("{n} mails kept", n = state.kept);
    match (state.connection, state.first) {
        (Connection::Connected, false) => {
            let said = t!("Up to date");
            (format!("{said} · {kept}"), false)
        }
        (Connection::Connected, true) => (t!("Fetching, {n} so far …", n = state.kept), false),
        (Connection::Rejected, _) => (refused(state.why).into(), true),
        (Connection::Connecting | Connection::Offline, _) => match state.why {
            Some(Trouble::Unsafe) => (t!("No safe connection to the server").into(), true),
            Some(_) => (format!("{} · {kept}", t!("Not connected")), false),
            None => (t!("Connecting …").into(), false),
        },
    }
}

fn refused(why: Option<Trouble>) -> &'static str {
    match why {
        Some(Trouble::AppPassword) => t!("The provider wants a password made for programs"),
        Some(Trouble::Off) => t!("IMAP is switched off at the provider"),
        _ => t!("The provider refuses the password"),
    }
}

fn shut_word(why: Shut) -> &'static str {
    match why {
        Shut::Keyring => t!("The keyring does not answer"),
        Shut::Key => t!("The key of the stored mail is missing"),
        Shut::Elsewhere => t!("Open in another window"),
        Shut::Newer => t!("Stored by a newer NIWOE"),
        Shut::Disk => t!("The mail cannot be stored on this disk"),
    }
}

fn broken(out: &mut PixmapMut, app: &App, why: &str, p: Palette) {
    let (x, w) = (M.pad as f32, (app.width - 2 * M.pad) as f32);
    let mut y = M.head as f32;
    strong(
        out,
        t!("The accounts cannot be read"),
        M.title,
        (x, y),
        w,
        p.text,
    );
    y += line_height(M.title) + M.gap as f32;
    text_fit(out, "~/.config/niwoe/mail.toml", M.text, x, y, w, p.text);
    y += line_height(M.text) + M.gap_small as f32;
    let first = why.lines().next().unwrap_or_default();
    text_fit(out, first, M.text, x, y, w, p.text_dim);
}

/// The two servers as they are: what for, where, how it is encrypted.
fn servers(out: &mut PixmapMut, area: Rect, both: [&Server; 2], p: Palette) {
    round_fill(out, area, M.card_radius as f32, FileDialog::fill(p));
    let pad = M.card_pad as f32;
    for (i, (kind, server)) in KINDS.into_iter().zip(both).enumerate() {
        let h = M.server as f32;
        let r = Rect::new(area.x, area.y + i as f32 * h, area.w, h);
        if i > 0 {
            let line = Rect::new(r.x + pad, r.y, r.w - 2.0 * pad, 1.0);
            round_fill(out, line, 0.0, FileDialog::selected(p));
        }
        let sign = match kind {
            Kind::Imap => Symbol::Download,
            Kind::Smtp => Symbol::ArrowRight,
        };
        symbol(out, sign, p.text_dim, M.icon, r.x + pad, r.middle());
        let x = r.x + 2.0 * pad + M.icon as f32;
        let (a, b) = (line_height(M.text), line_height(M.small));
        let top = (r.middle() - (a + b) / 2.0).round();
        let room = r.right() - pad - x;
        text_fit(out, &server.host, M.text, x, top, room, p.text);
        let below = format!(
            "{} · Port {} · {} · {}",
            what_for(kind),
            server.port,
            security_word(server.security),
            server.user
        );
        text_fit(out, &below, M.small, x, top + a, room, p.text_dim);
    }
}

fn what_for(kind: Kind) -> &'static str {
    match kind {
        Kind::Imap => t!("Receiving"),
        Kind::Smtp => t!("Sending"),
    }
}

fn security_word(security: Security) -> &'static str {
    match security {
        Security::Tls => "TLS",
        Security::StartTls => "STARTTLS",
    }
}

// ---- setting up ----

fn setup(out: &mut PixmapMut, app: &App, draft: &Draft, p: Palette) {
    let Some(places) = app.places() else { return };
    let first = app.accounts.all.is_empty();
    let (title, about) = match (draft.is_first(), &draft.found) {
        (true, _) => (
            t!("Set up mail"),
            t!("With any provider. NIWOE looks for the servers itself."),
        ),
        (false, Some(found)) => (found.name.as_str(), draft.address.text.trim()),
        (false, None) => (t!("Set up by hand"), draft.address.text.trim()),
    };
    let r = places.title;
    strong(out, title, M.title, (r.x, r.y), r.w, p.text);
    let r = places.about;
    text_fit(out, about, M.text, r.x, r.y, r.w, p.text_dim);
    if let Some(found) = draft.found.as_ref().filter(|_| places.servers.h > 0.0) {
        servers(out, places.servers, [&found.imap, &found.smtp], p);
    }
    if draft.by_hand && !draft.is_first() {
        for (kind, r) in KINDS.into_iter().zip(places.heads) {
            let head = match kind {
                Kind::Imap => t!("Receiving (IMAP): server, port, encryption, user name"),
                Kind::Smtp => t!("Sending (SMTP): server, port, encryption, user name"),
            };
            text_fit(out, head, M.text, r.x, r.y, r.w, p.text_dim);
        }
    }
    let ink = if draft.browser() {
        p.warning
    } else {
        p.text_dim
    };
    let (r, lines) = &places.note;
    for (i, line) in lines.iter().enumerate() {
        let y = r.y + i as f32 * line_height(M.text);
        text(out, line, M.text, r.x, y, ink);
    }
    for (part, r) in &places.parts {
        field(out, app, draft, *part, *r, first, p);
    }
    let r = places.error;
    let said = match (&draft.error, draft.stage) {
        (Some(error), _) => Some((error.as_str(), p.error)),
        (None, Stage::Trying(Kind::Imap)) => Some((t!("Checking receiving …"), p.text)),
        (None, Stage::Trying(Kind::Smtp)) => Some((t!("Checking sending …"), p.text)),
        _ => None,
    };
    if let Some((said, ink)) = said {
        text_fit(out, said, M.text, r.x, r.y, r.w, ink);
    }
}

fn field(
    out: &mut PixmapMut,
    app: &App,
    draft: &Draft,
    part: Part,
    r: Rect,
    first: bool,
    p: Palette,
) {
    let (busy, on) = (draft.busy(), draft.focus == part && !draft.busy());
    let touch = app.touch.on(Target::Setup(part));
    let mut written = |label: &str, field, empty: &str| {
        ground(out, label, r, on, p);
        typed(out, field, inner(r), on, empty, p);
    };
    match part {
        Part::Address => written(t!("Mail address"), &draft.address, "name@example.org"),
        Part::Host(kind) => written("", &draft.written(kind).host, t!("Server")),
        Part::Port(kind) => written("", &draft.written(kind).port, t!("Port")),
        Part::User(kind) => written("", &draft.written(kind).user, t!("User name")),
        Part::Password => password(out, t!("Password"), &draft.password, (on, busy), r, p),
        Part::Security(kind) => {
            button_ground(out, p, r, Input::DEFAULT.radius as f32, touch);
            let word = security_word(draft.written(kind).security());
            let (x, y) = (r.x + r.w / 2.0, top_in(r, M.text));
            text_centered(out, word, M.text, x, y, p.text);
        }
        Part::ByHand => button(out, r, hand_word(draft), (false, !busy), touch, p),
        Part::Back => {
            let word = back_word(draft, first).unwrap_or_default();
            button(out, r, word, (false, true), touch, p);
        }
        Part::Go => {
            let on = !busy && !draft.browser();
            button(out, r, go_word(draft), (true, on), touch, p);
        }
    }
}
