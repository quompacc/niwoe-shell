use super::super::dialog::tests::previews;
use super::super::dialog::Dialog;
use super::*;
use crate::files::choices::Offer;
use crate::portal::Options;

fn program(id: &str, name: &str, note: &str) -> Program {
    Program {
        id: id.into(),
        name: name.into(),
        note: note.into(),
        icon_names: Vec::new(),
        icon: None,
        reads_text: id == "featherpad",
    }
}

fn pdf() -> Choices {
    Choices {
        mime: "application/pdf".into(),
        kind: "PDF-Dokument".into(),
        short: "PDF".into(),
        recommended: vec![
            program(
                "org.gnome.Papers",
                "Dokumentbetrachter",
                "Papers · Standard für PDF",
            ),
            program("firefox", "Firefox", ""),
        ],
        others: vec![program("gimp", "GIMP", "")],
        rest: vec![
            program("featherpad", "FeatherPad", ""),
            program("mpv", "mpv", ""),
        ],
        store: Vec::new(),
    }
}

fn xcf() -> Choices {
    let offer = |package: &str, name: &str, summary: &str| Offer {
        package: package.into(),
        name: name.into(),
        summary: summary.into(),
        icon: None,
    };
    Choices {
        mime: "image/x-xcf".into(),
        kind: "GIMP-Bild".into(),
        short: "XCF".into(),
        recommended: Vec::new(),
        others: Vec::new(),
        rest: vec![program("featherpad", "FeatherPad", "")],
        store: vec![
            offer("gimp", "GIMP", "Bildbearbeitung"),
            offer("krita", "Krita", "Malen und Zeichnen"),
        ],
    }
}

fn dialog(data: Choices, name: &str) -> Dialog {
    let mut d = Dialog::new("Öffnen mit".into(), &Options::default(), "/".into());
    let mut c = Chooser::new(name.into(), data.mime.clone(), Vec::new());
    c.set_data(data);
    d.chooser = Some(Box::new(c));
    let (w, h) = (D.chooser_width, D.chooser_height);
    d.resize(w, h);
    d
}

fn chooser(d: &mut Dialog) -> &mut Chooser {
    d.chooser.as_deref_mut().unwrap()
}

#[test]
fn the_default_is_chosen_and_enter_opens_it() {
    let mut d = dialog(pdf(), "Anleitung.pdf");
    assert_eq!(chooser(&mut d).selected, Some(0));
    assert_eq!(chooser(&mut d).programs(), 3);
    let action = d.key(Key::Enter, Default::default(), "");
    assert_eq!(
        action,
        Action::Answer(Answer::App {
            choice: "org.gnome.Papers".into(),
            always: None,
        })
    );
    d.key(Key::Down, Default::default(), "");
    d.key(Key::Down, Default::default(), "");
    d.key(Key::Down, Default::default(), "");
    assert_eq!(chooser(&mut d).selected, Some(2), "stops at the last");
}

#[test]
fn all_programs_open_on_request_and_the_choice_stays() {
    let mut d = dialog(pdf(), "Anleitung.pdf");
    chooser(&mut d).selected = Some(1);
    let show_all = chooser(&mut d)
        .items
        .iter()
        .any(|(i, _)| *i == Item::ShowAll);
    assert!(show_all);
    d.activate(Target::ShowAll);
    assert_eq!(chooser(&mut d).programs(), 5);
    // New programs from the worker keep the chosen one by its ID.
    let mut again = pdf();
    again.recommended.reverse();
    chooser(&mut d).set_data(again);
    assert_eq!(chooser(&mut d).selected, Some(0));
    assert_eq!(chooser(&mut d).program(0).unwrap().id, "firefox");
}

#[test]
fn the_switch_and_the_store_card_answer_to_the_pointer() {
    let mut d = dialog(pdf(), "Anleitung.pdf");
    let t = chooser(&mut d).toggle;
    let (x, y) = (t.x as f64 + 10.0, t.middle() as f64);
    assert_eq!(d.hit(x, y), Target::Always);
    d.press(x, y, 0, false, false);
    d.release(x, y);
    assert!(chooser(&mut d).always);
    let c = chooser(&mut d);
    let (_, card) = *c.items.iter().find(|(i, _)| *i == Item::StoreCard).unwrap();
    let (cx, cy) = (
        c.area.x + card.x + 20.0,
        c.area.y + card.y - c.scroll + 10.0,
    );
    if cy < c.area.bottom() {
        assert_eq!(d.hit(cx as f64, cy as f64), Target::StoreLink);
        assert_eq!(
            d.activate(Target::StoreLink),
            Action::Store(niwoe_ctl::Command::StoreSearch("PDF".into()))
        );
    }
}

#[test]
fn without_a_program_the_store_offers_and_installs_once() {
    let mut d = dialog(xcf(), "Plakat.xcf");
    let c = chooser(&mut d);
    assert_eq!(c.selected, None);
    assert!(c.accept.w == 0.0, "no Öffnen");
    assert!(c.items.iter().any(|(i, _)| *i == Item::Offer(1)));
    assert_eq!(c.programs(), 1, "Trotzdem öffnen mit");
    let (_, row) = *c.items.iter().find(|(i, _)| *i == Item::Offer(0)).unwrap();
    let pill = Chooser::pill_of(row);
    let (x, y) = (c.area.x + pill.x + pill.w / 2.0, c.area.y + pill.middle());
    assert_eq!(d.hit(x as f64, y as f64), Target::Offer(0));
    assert_eq!(
        d.key(Key::Enter, Default::default(), ""),
        Action::Install("gimp".into())
    );
    assert_eq!(d.activate(Target::Offer(1)), Action::None, "one at a time");
    chooser(&mut d)
        .installing
        .as_mut()
        .unwrap()
        .set(0.0, false, Some("abgelehnt".into()));
    assert_eq!(
        d.activate(Target::Offer(1)),
        Action::Install("krita".into())
    );
}

#[test]
fn texts_are_made_before_drawing() {
    let mut d = dialog(pdf(), "Anleitung.pdf");
    let c = chooser(&mut d);
    c.write_lines(Some("Firefox"));
    assert_eq!(c.lines.file, "PDF-Dokument · aus Firefox");
    assert_eq!(c.lines.always, "Immer für PDF-Dateien verwenden");
    let mut d = dialog(xcf(), "Plakat.xcf");
    d.activate(Target::Offer(0));
    let x = chooser(&mut d).installing.as_mut().unwrap();
    x.set(0.4, false, None);
    assert_eq!(x.line, "Wird installiert … 40 %");
}

#[test]
fn preview_chooser() {
    previews("oeffnen-mit", || {
        let mut d = dialog(pdf(), "Bedienungsanleitung KM 300.pdf");
        chooser(&mut d).always = true;
        d
    });
    previews("oeffnen-mit-alle", || {
        let mut d = dialog(pdf(), "Bedienungsanleitung KM 300.pdf");
        d.activate(Target::ShowAll);
        d
    });
    previews("oeffnen-mit-store", || {
        dialog(xcf(), "Plakat Sommerfest.xcf")
    });
    previews("oeffnen-mit-installiert", || {
        let mut d = dialog(xcf(), "Plakat Sommerfest.xcf");
        d.activate(Target::Offer(0));
        chooser(&mut d)
            .installing
            .as_mut()
            .unwrap()
            .set(0.4, false, None);
        d
    });
}
