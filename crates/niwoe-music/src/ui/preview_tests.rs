//! Pictures of the window, for looking at: `NIWOE_MUSIC_PREVIEW=<folder>
//! cargo test -p niwoe-music preview`. Without the variable it only draws.

use smithay_client_toolkit::reexports::calloop::channel;

use super::app::{App, View};
use super::layout::Target;
use super::render::{render, Frame};
use crate::covers::Covers;
use crate::library::{tests::song, Library};
use crate::player::Player;
use crate::store::{List, Settings};
use niwoe_tokens::Music;

const ALBUMS: [(&str, &str); 10] = [
    ("Tiefer Grund", "Nordlicht"),
    ("Kompass", "Marabu"),
    ("Hinter den Bergen", "Ida Falk"),
    ("Takt der Stadt", "Kollektiv Neun"),
    ("Kristall", "Nordlicht"),
    ("Stille Post", "Lena Winter"),
    ("Mondfahrt mit einem sehr langen Namen", "Ida Falk"),
    ("Nullpunkt", "Echoraum"),
    ("Gipfelbuch", "Die Almen"),
    ("Frequenz", "Sora"),
];

fn app() -> App {
    let (out, _) = channel::channel();
    let mut songs = Vec::new();
    for (name, artist) in ALBUMS {
        for (i, title) in ["Aufbruch", "Nachtzug", "Weites Land", "Rückenwind"]
            .into_iter()
            .enumerate()
        {
            let path = format!("/m/{name}/{i}.flac");
            songs.push(song(&path, title, artist, name, i as u32 + 1));
        }
    }
    let list = List {
        name: "Nachtfahrt".into(),
        songs: songs[..12].to_vec(),
    };
    let settings = Settings {
        folders: vec!["/home/mara/Musik".into(), "/m".into()],
        ..Settings::default()
    };
    let mut player = Player::new(out, 50, false);
    player.queue = songs[9..24].to_vec();
    player.at = Some(1);
    player.length = 257.0;
    let mut app = App::new(settings, vec![list], player);
    app.reading = false;
    app.found(Library::new(songs), Vec::new());
    app
}

#[test]
fn preview() {
    let dir = std::env::var_os("NIWOE_MUSIC_PREVIEW").map(std::path::PathBuf::from);
    let (out, _) = channel::channel();
    let mut covers = Covers::spawn(out).unwrap();
    let m = Music::DEFAULT;
    let mut scratch = None;
    let album = || {
        View::Album(
            "/m/Takt der Stadt".into(),
            "Takt der Stadt".into(),
            "Kollektiv Neun".into(),
        )
    };
    type Setup = fn(&mut App);
    let pages: [(&str, View, Setup); 8] = [
        ("alben", View::Albums, |_| {}),
        ("kuenstler", View::Artists, |_| {}),
        ("titel", View::Songs, |a| a.hover = Target::Item(2)),
        ("album", album(), |a| {
            a.queue_open = true;
            a.back = Some((View::Albums, 0.0));
        }),
        ("liste", View::List("Nachtfahrt".into()), |a| {
            a.open_menu(Target::Item(2), 500.0, 200.0);
        }),
        ("ordner", View::Folders, |a| a.away = vec!["/m".into()]),
        ("youtube", View::YouTube, |a| {
            a.typing = true;
            a.start_naming(Vec::new());
        }),
        ("leer", View::Albums, |a| {
            a.found(Library::default(), Vec::new())
        }),
    ];
    for theme in ["dark", "light"] {
        let style = niwoe_scene::Style::load(theme);
        for (name, view, setup) in &pages {
            for (w, h) in [(m.min_width, m.min_height), (m.width, m.height)] {
                if dir.is_none() && w == m.width {
                    continue; // Nobody looks: the small one is enough.
                }
                let mut app = app();
                app.resize(w, h);
                app.show(view.clone());
                setup(&mut app);
                app.refresh();
                let scale = niwoe_ui::Scale::from_steps(180);
                let _scale = niwoe_ui::scale::enter(scale);
                let (w, h) = (w as u32, h as u32);
                let mut bytes = vec![0u8; niwoe_ui::scale::canvas_bytes(w, h)];
                let mut frame = Frame {
                    style: &style,
                    ground: niwoe_tokens::WindowBar::ground(style.palette, true),
                    covers: &mut covers,
                    scratch: &mut scratch,
                };
                render(&mut bytes, w, h, &app, &mut frame);
                assert!(bytes.iter().any(|&b| b > 0));
                let Some(dir) = &dir else { continue };
                // Wayland's byte order is blue first.
                for px in bytes.as_chunks_mut::<4>().0 {
                    px.swap(0, 2);
                }
                let mut picture =
                    image::RgbaImage::from_raw(scale.len(w), scale.len(h), bytes).unwrap();
                for px in picture.pixels_mut() {
                    px.0[3] = 255;
                }
                picture
                    .save(dir.join(format!("{name}-{theme}-{w}.png")))
                    .unwrap();
            }
        }
    }
}
