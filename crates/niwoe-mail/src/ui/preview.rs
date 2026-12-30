//! Pictures of the window for looking at:
//! `NIWOE_MAIL_PREVIEW=<folder> cargo test -p niwoe-mail preview`.
//! Without the variable they are only drawn. Everything in them is made up.

use std::path::PathBuf;

use niwoe_mail::accounts::Accounts;
use niwoe_mail::net::Trouble;
use niwoe_mail::server::Kind;

use super::app::{App, Target, M};
use super::render::render;
use super::setup::{Part, Stage};
use super::tests::{click, german, searched, with_accounts, write};

#[test]
fn preview() {
    let dir = std::env::var_os("NIWOE_MAIL_PREVIEW").map(PathBuf::from);
    type Page = fn() -> App;
    let pages: [(&str, Page); 10] = [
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
        ("konten", || with_accounts(&["erika@gmx.de", "erika@ik.me"])),
        ("entfernen", || {
            let mut a = with_accounts(&["erika@gmx.de", "erika@ik.me"]);
            click(&mut a, Target::Remove);
            a
        }),
        ("unlesbar", || {
            App::new(Err("expected `=` at line 3".into()))
        }),
    ];
    german(|| {
        for theme in ["dark", "light"] {
            let style = niwoe_scene::Style::load(theme);
            for (name, page) in &pages {
                for (w, h) in [(M.min_width, M.min_height), (M.width, M.height)] {
                    let scale = niwoe_ui::Scale::from_steps(180);
                    let _scale = niwoe_ui::scale::enter(scale);
                    let mut app = page();
                    (app.frame.minimize, app.frame.fill) = (true, true);
                    app.resize(w, h);
                    let (cw, ch) = (w as u32, h as u32);
                    let mut bytes = vec![0u8; niwoe_ui::scale::canvas_bytes(cw, ch)];
                    let ground = niwoe_tokens::WindowBar::ground(style.palette, true);
                    render(&mut bytes, cw, ch, &app, &style, ground);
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
        }
    });
}
