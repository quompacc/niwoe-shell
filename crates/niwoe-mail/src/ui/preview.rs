//! Pictures of the window for looking at:
//! `NIWOE_MAIL_PREVIEW=<folder> cargo test -p niwoe-mail preview`.
//! Without the variable they are only drawn. Everything in them is made up.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use niwoe_mail::accounts::Accounts;
use niwoe_mail::cal::View;
use niwoe_mail::clean::SenderWarning;
use niwoe_mail::net::Trouble;
use niwoe_mail::post::{News, Shut, State};
use niwoe_mail::server::Kind;
use niwoe_mail::store::Change;
use niwoe_mail::sync::{Connection, FetchError};

use super::app::{App, Target, M};
use super::render::{render, Frame};
use super::setup::{Part, Stage};
use super::tests::{click, german, searched, with_accounts, write};
use super::tests_art;
use super::tests_dates;
use super::tests_mails::{self, reading};
use super::tests_people;
use super::tests_plan;
use super::tests_search;
use super::tests_text;
use super::tests_writing;
use super::tools::{Do, Tool};
use super::writing::Spot;

fn doing(connection: Connection, first: bool, kept: u32, why: Option<Trouble>) -> App {
    let mut app = with_accounts(&["erika@gmx.de", "erika@ik.me"]);
    let state = State {
        connection,
        first,
        kept,
        why,
    };
    app.heard(News::Account(0, state));
    app
}

#[test]
fn preview() {
    let dir = std::env::var_os("NIWOE_MAIL_PREVIEW").map(PathBuf::from);
    type Page = fn() -> App;
    let pages: [(&str, Page); 45] = [
        ("adresse", || App::new(Ok(Accounts::default()))),
        ("adresse-falsch", || {
            let mut a = App::new(Ok(Accounts::default()));
            write(&mut a, "erika.muster");
            super::tests::enter(&mut a);
            a
        }),
        ("gefunden", || {
            let mut a = searched("erika@gmx.de");
            write(&mut a, "beispiel");
            a.touch.over = Target::Setup(Part::Go);
            a
        }),
        ("app-passwort", || {
            let mut a = searched("erika.muster@gmail.com");
            write(&mut a, "beispiel");
            let draft = a.setup.as_mut().unwrap();
            draft.failed(Kind::Imap, Trouble::Rejected);
            a
        }),
        ("browser", || searched("erika@outlook.com")),
        ("von-hand", || {
            let mut a = searched("ich@verein.example");
            write(&mut a, "mail.verein.example");
            a
        }),
        ("prueft", || {
            let mut a = searched("erika@ik.me");
            write(&mut a, "beispiel");
            a.setup.as_mut().unwrap().stage = Stage::Trying(Kind::Smtp);
            a
        }),
        ("konten", || doing(Connection::Connected, false, 4812, None)),
        ("holt", || doing(Connection::Connected, true, 300, None)),
        ("ohne-netz", || {
            doing(Connection::Offline, false, 4812, Some(Trouble::Network))
        }),
        ("abgelehnt", || {
            doing(Connection::Rejected, false, 4812, Some(Trouble::Rejected))
        }),
        ("lesen", || reading(&["erika@gmx.de", "erika@ik.me"])),
        ("liste", || {
            let mut a = reading(&["erika@gmx.de"]);
            a.mails.close();
            a.touch.over = Target::Mail(2);
            a
        }),
        ("markiert", || {
            let mut a = tests_text::plain();
            a.mails.marked = Some((6, 40));
            a.touch.to(Target::Link(0));
            a
        }),
        ("suche", tests_search::found),
        ("suche-weiter", || {
            let mut a = tests_search::found();
            a.touch.to(Target::Further);
            a.mails.search.on = false;
            a
        }),
        ("gewarnt", || {
            let mut a = reading(&["erika@gmx.de"]);
            let mut bad = tests_mails::mail(4);
            bad.from = (
                "service@bank.example".into(),
                "x7@xn--bnk-hoa.example".into(),
            );
            bad.forged = true;
            bad.warnings = vec![
                SenderWarning::NameShowsOtherAddress,
                SenderWarning::LookalikeDomain,
            ];
            a.mails.choose(4);
            a.heard(News::Read(4, Ok(Box::new(bad))));
            a
        }),
        ("lang", || {
            let mut a = reading(&["erika@gmx.de"]);
            let mut long = tests_mails::mail(3);
            long.text = "Ein Absatz mit vielen Worten, der umbrechen muss. ".repeat(200);
            long.text.push_str(&"y".repeat(900));
            a.mails.choose(3);
            a.heard(News::Read(3, Ok(Box::new(long))));
            a.resize(M.width, M.height);
            a.wheel(3.0, 1000.0, 300.0);
            a.wheel(4.0, 400.0, 300.0);
            a
        }),
        ("menu", || reading(&["erika@gmx.de"])),
        ("endgueltig", || {
            let mut a = reading(&["erika@gmx.de"]);
            a.mails.lines[1].folder = 5;
            a
        }),
        ("abgelehnt", || {
            let mut a = reading(&["erika@gmx.de"]);
            a.heard(News::Undone(Change::Move(5)));
            a.touch.to(Target::Tool(Tool::Delete));
            a.mails.lines[1].flagged = true;
            a
        }),
        ("bilder-netz", || tests_art::designed()),
        ("anhang", || {
            let mut a = reading(&["erika@gmx.de"]);
            let mut two = tests_mails::mail(1);
            two.attachments.push(two.attachments[0].clone());
            two.attachments[1].name = "Vertrag ".repeat(14) + ".zip";
            a.heard(News::Read(1, Ok(Box::new(two))));
            a.touch.to(Target::File(1));
            a
        }),
        ("mail-fehlt", || {
            let mut a = reading(&["erika@gmx.de"]);
            a.mails.choose(3);
            a.heard(News::Read(3, Err(FetchError::Offline)));
            a
        }),
        ("ohne-schluessel", || {
            let mut a = with_accounts(&["erika@gmx.de", "erika@ik.me"]);
            a.heard(News::Shut(Shut::Key));
            a
        }),
        ("entfernen", || {
            let mut a = with_accounts(&["erika@gmx.de", "erika@ik.me"]);
            click(&mut a, Target::Remove);
            a
        }),
        ("schreiben", || {
            let mut a = reading(&["erika@gmx.de", "erika@ik.me"]);
            click(&mut a, Target::New);
            a
        }),
        ("antwort", || {
            let mut a = tests_writing::answering();
            a.touch.to(Target::Write(Spot::Attach));
            a
        }),
        ("brief-fehlt", || tests_writing::failed()),
        ("nicht-an", || {
            let mut a = with_accounts(&["erika@gmx.de"]);
            click(&mut a, Target::New);
            write(&mut a, "max@");
            click(&mut a, Target::Write(Spot::Send));
            a
        }),
        ("kalender", || tests_dates::january(M.width, M.height)),
        ("kalender-offen", || tests_dates::opened(M.width, M.height)),
        ("kalender-tag", || {
            tests_dates::viewed(View::Day, M.width, M.height)
        }),
        ("kalender-woche", || {
            tests_dates::viewed(View::Week, M.width, M.height)
        }),
        ("kalender-woche-offen", || {
            tests_dates::week_opened(M.width, M.height)
        }),
        ("kalender-jahr", || {
            tests_dates::viewed(View::Year, M.width, M.height)
        }),
        ("kalender-konten", || {
            tests_dates::connecting(M.width, M.height)
        }),
        ("termin-neu", || tests_plan::begun(M.width, M.height)),
        ("termin-gefuellt", || tests_plan::filled(M.width, M.height)),
        ("termin-aendern", || tests_plan::changing(M.width, M.height)),
        ("termin-fehlt", || tests_plan::failed(M.width, M.height)),
        ("kontakte", || tests_people::contacts(M.width, M.height)),
        ("kontakte-offen", || tests_people::opened(M.width, M.height)),
        ("kontakte-firma", || {
            let mut app = tests_people::contacts(M.width, M.height);
            app.use_who(super::people::Who::Contact(4));
            app
        }),
        ("unlesbar", || {
            App::new(Err("expected `=` at line 3".into()))
        }),
    ];
    // Drawing takes long: every core takes the next page.
    let next = AtomicUsize::new(0);
    let all: Vec<_> = ["dark", "light"]
        .into_iter()
        .flat_map(|theme| pages.iter().map(move |page| (theme, page)))
        .collect();
    let draw = || {
        german(|| {
            while let Some((theme, (name, page))) = all.get(next.fetch_add(1, Relaxed)) {
                let style = niwoe_scene::Style::load(theme);
                for (w, h) in [(M.min_width, M.min_height), (M.width, M.height)] {
                    let scale = niwoe_ui::Scale::from_steps(180);
                    let _scale = niwoe_ui::scale::enter(scale);
                    let mut app = page();
                    (app.frame.minimize, app.frame.fill) = (true, true);
                    app.resize(w, h);
                    if *name == "menu" {
                        if w == M.min_width {
                            app.mails.close();
                        }
                        app.right(500.0, 210.0);
                        app.show_folders();
                        app.touch.to(Target::Do(Do::To(6)));
                    } else if *name == "endgueltig" {
                        app.use_tool(Tool::Delete);
                    }
                    let (cw, ch) = (w as u32, h as u32);
                    let mut bytes = vec![0u8; niwoe_ui::scale::canvas_bytes(cw, ch)];
                    let ground = niwoe_tokens::WindowBar::ground(style.palette);
                    let mut frame = Frame {
                        style: &style,
                        ground,
                        scratch: &mut Default::default(),
                    };
                    render(&mut bytes, cw, ch, &app, &mut frame);
                    assert!(bytes.iter().any(|&b| b > 0));
                    let Some(dir) = &dir else { continue };
                    for px in bytes.as_chunks_mut::<4>().0 {
                        px.swap(0, 2);
                        px[3] = 255;
                    }
                    let (pw, ph) = (scale.len(cw), scale.len(ch));
                    let picture = image::RgbaImage::from_raw(pw, ph, bytes).unwrap();
                    picture
                        .save(dir.join(format!("{name}-{theme}-{w}.png")))
                        .unwrap();
                }
            }
        });
    };
    std::thread::scope(|threads| {
        for _ in 0..std::thread::available_parallelism().map_or(1, |n| n.get().min(6)) {
            threads.spawn(draw);
        }
    });
}
