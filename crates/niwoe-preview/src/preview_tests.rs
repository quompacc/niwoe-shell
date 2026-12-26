//! Pictures of the window, for looking at: `NIWOE_PREVIEW_PICTURES=<folder>
//! cargo test -p niwoe-preview pictures`. Without it they are only drawn.

use niwoe_scene::keys::{Key, Mods};
use niwoe_scene::Style;
use niwoe_ui::Scale;

use crate::app::tests::{app, REGAL};
use crate::app::App;
use crate::render::render;

const TOML: &str = "# Drucker-Profil für PETG\n[druck]\nschicht      = 0.2\nwände        = 5\n\
füllung      = 40\nstütze       = false\n\n[temperatur]\ndüse         = 240\nbett         = 80\n\
lüfter       = 35\n\n[halter]\ndatei        = \"Halter.stl\"\nanzahl       = 8\n\
drehen       = 90\nwände        = 6      # Rippe trägt alles\n";

const RUST: &str = "//! Ein Halter.\n\nuse std::fmt;\n\n/// Was er trägt, in kg.\n\
pub fn trägt(wände: u32, breite: f32) -> f32 {\n    let je_wand = 4.5; // gemessen\n\
    /* und\n       geschätzt */\n    match wände {\n        0 => 0.0,\n\
        n => n as f32 * je_wand * breite,\n    }\n}\n\nimpl fmt::Display for Halter<'_> {\n\
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {\n\
        write!(f, \"Halter {:?} → {}\", self.name, '日')\n    }\n}\n";

const TABLE: &str = "## Teile\n\n| Teil | Anzahl | Bemerkung |\n|---|--:|---|\n\
| Boden | 4 | Multiplex, 18 mm, die Kanten gebrochen und dreimal geölt |\n| Halter | 8 | PETG |\n\n\
1. Halter drucken\n2. Wand **prüfen**\n   - Strom\n   - Wasser\n10. ~~Fertig~~ von vorn\n\n\
```sh\ncargo build --release # dauert\n./drucke Halter.stl\n```\n\n> Zitat mit `code`\n\n---\n\n\
Mehr steht im [Handbuch](handbuch.md).\n";

fn draw(name: &str, a: &mut App) {
    let folder = std::env::var_os("NIWOE_PREVIEW_PICTURES");
    for mode in ["dark", "light"] {
        for percent in [100, 150] {
            let scale = Scale::ONE.enlarged(percent);
            let _scale = niwoe_ui::scale::enter(scale);
            a.rescale(scale);
            let (w, h) = (scale.len(a.width as u32), scale.len(a.height as u32));
            let mut bytes = vec![0; (w * h * 4) as usize];
            render(&mut bytes, a, &Style::load(mode));
            assert!(bytes.iter().any(|b| *b > 0));
            let Some(folder) = &folder else { continue };
            niwoe_scene::kit::swap_channels(&mut bytes);
            let path = std::path::Path::new(folder).join(format!("{name}-{mode}-{percent}.png"));
            let kind = image::ExtendedColorType::Rgba8;
            image::save_buffer(path, &bytes, w, h, kind).unwrap();
        }
    }
}

#[test]
fn pictures() {
    niwoe_i18n::set(niwoe_i18n::Language::German);
    let ctrl = Mods {
        ctrl: true,
        ..Mods::default()
    };
    let mut a = app("Regal.md", REGAL);
    a.moved(300.0, 200.0);
    draw("ansicht", &mut a);
    a.show(false);
    a.key(Key::End, Mods::default(), "");
    a.key(Key::Char('!'), Mods::default(), "!");
    draw("bearbeiten", &mut a);
    a.close();
    draw("frage", &mut a);
    let mut a = app("Drucker.toml", TOML);
    a.find();
    for c in "wände".chars() {
        a.key(Key::Char(c), Mods::default(), &c.to_string());
    }
    draw("toml", &mut a);
    let mut a = app("halter.rs", RUST);
    a.moved(300.0, 200.0);
    a.key(Key::Down, Mods::default(), "");
    a.key(Key::Char('a'), ctrl, "");
    draw("rust", &mut a);
    let mut a = app("Teile.md", TABLE);
    a.moved(300.0, 200.0);
    a.picked = (0, 60);
    a.told = Some("Eine andere Anwendung hat die Datei geändert.".into());
    draw("tabelle", &mut a);
    let sample = crate::pdf::tests::on_disk("bild.pdf", &crate::pdf::tests::sample());
    if crate::pdf::tests::can_read(&sample) {
        let mut a = app("Anleitung.pdf", "");
        a.resize(680.0, 962.0);
        a.opened(crate::pdf::open(&sample));
        crate::pdf::texts(&sample, |first, texts| {
            a.told_texts(1, first, texts);
            true
        });
        a.rescale(Scale::ONE.enlarged(150));
        while let Some(wanted) = a.wanted_sheet() {
            let image = crate::pdf::draw(&sample, wanted.page, wanted.dots);
            assert!(image.is_some());
            a.drawn(wanted, image);
        }
        a.moved(150.0, 178.0);
        a.press(150.0, 178.0, 9000, Mods::default());
        a.moved(330.0, 200.0);
        a.release(330.0, 200.0);
        draw("pdf", &mut a);
        a.find();
        a.search.as_mut().unwrap().field.set("en");
        a.look_up();
        a.scroll_to(600.0);
        draw("pdf-suche", &mut a);
    }
    std::fs::remove_file(sample).unwrap();
    solids();
    offices();
    let mut a = app("Ein ziemlich langer Name.md", REGAL);
    a.resize(400.0, 280.0);
    a.show(false);
    a.moved(300.0, 200.0);
    draw("klein", &mut a);
}

/// A table and a text, and with `NIWOE_PREVIEW_OFFICE=<folder>` the files
/// in there.
fn offices() {
    let mut a = crate::book::tests::app();
    a.moved(300.0, 200.0);
    a.key(Key::Down, Mods::default(), "");
    draw("buch", &mut a);
    a.open_sheet(1);
    a.scrolled(false, 1000.0);
    a.scrolled(true, 333.0);
    a.press(300.0, 200.0, 0, Mods::default());
    a.moved(500.0, 300.0);
    draw("buch-lang", &mut a);
    let mut all = Vec::new();
    let own = crate::office::tests::word_on_disk();
    all.extend(own.clone());
    if let Some(folder) = std::env::var_os("NIWOE_PREVIEW_OFFICE") {
        all.extend(
            std::fs::read_dir(folder)
                .unwrap()
                .flatten()
                .map(|e| e.path()),
        );
    }
    for path in all {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let mut a = App::new(
            Some(path.clone()),
            crate::faces::Faces::load("Inter 11").unwrap(),
        );
        a.resize(820.0, 1000.0);
        a.opened_office(crate::office::open(&path));
        a.office = true;
        for (address, _) in a.wanted() {
            let own = a.wanted_picture(&address).unwrap();
            a.pictured(address, crate::ui::own_picture(&own));
        }
        a.moved(300.0, 200.0);
        draw(&format!("buero-{name}"), &mut a);
        if let Some(small) = crate::still::drawn(&mut a, 512) {
            assert!(small.width().max(small.height()) <= 514);
        }
    }
    if let Some(dir) = own.as_deref().and_then(std::path::Path::parent) {
        std::fs::remove_dir_all(dir).unwrap();
    }
}

/// A ring, and with `NIWOE_PREVIEW_SOLIDS=<folder>` the files in there.
fn solids() {
    let mut a = crate::model::tests::body();
    a.moved(300.0, 200.0);
    solid("koerper", &mut a);
    let Some(folder) = std::env::var_os("NIWOE_PREVIEW_SOLIDS") else {
        return;
    };
    for entry in std::fs::read_dir(folder).unwrap().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let mut a = app(&name, "");
        a.opened_solid(crate::solid::open(&entry.path()));
        a.moved(300.0, 200.0);
        solid(&name, &mut a);
    }
}

/// The body has its colour from the mode.
fn solid(name: &str, a: &mut App) {
    let folder = std::env::var_os("NIWOE_PREVIEW_PICTURES");
    for mode in ["dark", "light"] {
        let style = Style::load(mode);
        let ink = niwoe_tokens::Preview::body_ink(style.palette);
        let scale = Scale::ONE.enlarged(150);
        let _scale = niwoe_ui::scale::enter(scale);
        a.rescale(scale);
        a.recoloured();
        crate::model::tests::drawn_with(a, ink);
        let (w, h) = (scale.len(a.width as u32), scale.len(a.height as u32));
        let mut bytes = vec![0; (w * h * 4) as usize];
        render(&mut bytes, a, &style);
        let Some(folder) = &folder else { continue };
        niwoe_scene::kit::swap_channels(&mut bytes);
        let path = std::path::Path::new(folder).join(format!("{name}-{mode}.png"));
        image::save_buffer(path, &bytes, w, h, image::ExtendedColorType::Rgba8).unwrap();
    }
}
