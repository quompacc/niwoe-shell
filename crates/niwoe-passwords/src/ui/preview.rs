//! Pictures of the window for looking at:
//! `NIWOE_PASSWORDS_PREVIEW=<folder> cargo test -p niwoe-passwords preview`.
//! Without the variable they are only drawn. Everything in them is made up.

use std::path::PathBuf;

use niwoe_scene::keys::{Key, Mods};
use niwoe_tokens::FileDialog;

use super::app::{App, Target, M};
use super::form::Spot;
use super::new::Part;
use super::render::{render, Frame, Scratch};
use super::tests::{click, german, open, row, spot, weak, write};
use crate::settings::{Settings, Yubikey};

/// On the way to a YubiKey with these slots in use.
fn setup(app: &mut App, used: [bool; 2]) {
    app.start_rekey();
    spot(app, Spot::SetUp);
    app.found_sticks(Ok(vec![niwoe_vault::stick::Found {
        serial: 7,
        answers: Vec::new(),
        used,
    }]));
}

#[test]
fn preview() {
    let dir = std::env::var_os("NIWOE_PASSWORDS_PREVIEW").map(PathBuf::from);
    let mut scratch = Scratch::default();
    type Setup = fn(&mut App);
    let show = |name: &'static str| {
        move |app: &mut App| {
            let i = row(app, name);
            click(app, Target::Row(i));
        }
    };
    let pages: [(&str, Option<&str>, Setup); 32] = [
        ("eintrag", Some("Google"), |a| {
            a.told = Some("Passwort kopiert · wird in 20 s gelöscht".into());
            a.hover = Target::Copy(1);
        }),
        ("gezeigt", Some("Musterbank"), |a| {
            click(a, Target::Show(1));
        }),
        ("alle", Some("Alle Einträge"), |a| {
            a.hover = Target::Item(1)
        }),
        ("suche", None, |a| {
            a.key(Key::Other, Mods::default(), "goo");
        }),
        ("bearbeiten", Some("Google"), |a| {
            a.edit(false);
        }),
        ("neu", Some("Google"), |a| {
            a.edit(true);
            write(a, "Bahn");
            a.key(Key::Tab, Mods::default(), "\t");
            write(a, "Rei");
        }),
        ("erzeugen", Some("Google"), |a| {
            a.edit(false);
            spot(a, Spot::Make);
        }),
        ("loeschen", Some("Papierkorb"), |a| {
            let i = row(a, "Altes Konto");
            click(a, Target::Row(i));
            a.delete();
        }),
        ("ordner", Some("Privat"), |_| ()),
        ("ordner-name", Some("Privat"), |a| {
            a.edit(false);
            write(a, "Zuhause");
            spot(a, Spot::Do);
        }),
        ("ordner-weg", Some("Privat"), |a| {
            let action = a.delete();
            super::tests::done(a, action);
            let i = row(a, "Papierkorb");
            click(a, Target::Row(i));
            let i = row(a, "Privat");
            click(a, Target::Row(i));
        }),
        ("ablauf", Some("Router"), |a| {
            a.edit(false);
            spot(a, Spot::Expires);
        }),
        ("entsperren", None, |a| {
            a.lock();
            a.pasted("beispiel-text");
        }),
        ("falsch", None, |a| {
            a.lock();
            a.settings.key_file = Some("/home/mara/schluessel.keyx".into());
            a.failed(&niwoe_vault::Error::WrongKey);
        }),
        ("yubikey", None, |a| {
            a.lock();
            a.pasted("beispiel-text");
            a.settings.yubikey = Some(Yubikey { serial: 7, slot: 2 });
            a.unlock();
            a.touch = true;
        }),
        ("yubikey-speichern", Some("Google"), |a| {
            a.touch = true;
        }),
        ("schluessel-yubikey", None, |a| {
            a.settings.yubikey = Some(Yubikey { serial: 7, slot: 2 });
            a.start_rekey();
            a.pasted("beispiel-text");
        }),
        ("einrichten", None, |a| {
            setup(a, [false, false]);
            a.hover = Target::Form(Spot::Touch);
        }),
        ("einrichten-belegt", None, |a| setup(a, [true, true])),
        ("einrichten-geheimnis", None, |a| {
            setup(a, [true, false]);
            spot(a, Spot::Do);
        }),
        ("einrichten-ueberschreiben", None, |a| {
            setup(a, [true, true]);
            spot(a, Spot::Place(1));
            spot(a, Spot::Do);
        }),
        ("einrichten-zettel", None, |a| {
            setup(a, [false, false]);
            spot(a, Spot::Do);
            spot(a, Spot::Own);
            a.pasted("0123 4567 89ab cdef 0123 4567");
        }),
        ("einrichten-fertig", None, |a| {
            setup(a, [false, false]);
            spot(a, Spot::Do);
            spot(a, Spot::Do);
            a.stick_set_up(Ok(true));
        }),
        ("erste", None, |a| {
            a.lock();
            a.settings = Settings::default();
        }),
        ("anlegen", None, |a| {
            a.lock();
            a.start_new();
        }),
        ("anlegen-kurz", None, |a| {
            a.lock();
            a.start_new();
            a.pasted("kurz");
            a.hover = Target::Make(Part::Manual);
        }),
        ("anlegen-manuell", None, |a| {
            a.lock();
            a.start_new();
            a.pasted("vier zufaellige worte hier");
            a.release_new(Part::Manual);
            a.release_new(Part::Make);
            a.new_key(Some("/home/mara/Schlüssel/passwoerter.keyx".into()));
            a.hover = Target::Make(Part::More(2));
        }),
        ("schluessel", None, |a| {
            a.start_rekey();
            write(a, "beispiel-text");
        }),
        ("schluessel-datei", None, |a| {
            a.start_rekey();
            a.new_key(Some("/home/mara/Passwörter.keyx".into()));
            a.hover = Target::Form(Spot::KeyNone);
        }),
        ("schluessel-falsch", None, |a| {
            a.start_rekey();
            a.pasted("beispiel-text");
            a.set_busy(true);
            a.not_saved(&niwoe_vault::Error::WrongKey);
        }),
        ("alt", Some("Google"), |a| weak(a, true)),
        ("erneuern", None, |a| {
            weak(a, true);
            let i = row(a, "Verschlüsselung erneuern");
            click(a, Target::Row(i));
        }),
    ];
    german(|| {
        for theme in ["dark", "light"] {
            let style = niwoe_scene::Style::load(theme);
            for (name, entry, prepare) in &pages {
                for (w, h) in [(M.min_width, M.min_height), (M.width, M.height)] {
                    if dir.is_none() && w == M.width {
                        continue; // Nobody looks: the small one is enough.
                    }
                    let scale = niwoe_ui::Scale::from_steps(180);
                    let _scale = niwoe_ui::scale::enter(scale);
                    let mut app = open("preview");
                    app.frame.minimize = true;
                    app.frame.fill = true;
                    app.resize(w, h);
                    if let Some(entry) = entry {
                        show(entry)(&mut app);
                    }
                    prepare(&mut app);
                    app.now = 71;
                    let (w, h) = (w as u32, h as u32);
                    let mut bytes = vec![0u8; niwoe_ui::scale::canvas_bytes(w, h)];
                    let mut frame = Frame {
                        style: &style,
                        cover: FileDialog::cover(style.palette, true),
                        scratch: &mut scratch,
                    };
                    render(&mut bytes, w, h, &mut app, &mut frame);
                    assert!(bytes.iter().any(|&b| b > 0));
                    let Some(dir) = &dir else { continue };
                    for px in bytes.as_chunks_mut::<4>().0 {
                        px.swap(0, 2);
                        px[3] = 255;
                    }
                    let (pw, ph) = (scale.len(w), scale.len(h));
                    let picture = image::RgbaImage::from_raw(pw, ph, bytes).unwrap();
                    let file = dir.join(format!("{name}-{theme}-{w}.png"));
                    picture.save(file).unwrap();
                }
            }
        }
    });
}
