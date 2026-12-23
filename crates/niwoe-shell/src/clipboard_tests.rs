use super::*;

pub(crate) fn text(s: &str) -> Clip {
    Clip::new(vec![(TEXT[0], s.as_bytes().to_vec())]).unwrap()
}

pub(crate) fn png(w: u32, h: u32) -> Clip {
    let mut pixmap = Pixmap::new(w, h).unwrap();
    pixmap.fill(tiny_skia::Color::from_rgba8(40, 160, 90, 255));
    Clip::new(vec![(PNG, pixmap.encode_png().unwrap())]).unwrap()
}

fn offered(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| n.to_string()).collect()
}

#[test]
fn a_secret_is_never_asked_for() {
    assert!(wanted(&offered(&["text/plain", SECRET])).is_empty());
    assert!(wanted(&offered(&[SECRET, TEXT[0], HTML, PNG])).is_empty());
    assert!(wanted(&offered(&[TEXT[0], OWN])).is_empty());
    assert!(wanted(&offered(&["application/x-other"])).is_empty());
}

#[test]
fn the_best_formats_are_read() {
    assert_eq!(
        wanted(&offered(&["STRING", "text/plain", "text/html", PNG])),
        ["text/plain", "text/html"]
    );
    // A picture copied in a browser comes with HTML around its address.
    assert_eq!(wanted(&offered(&["text/html", PNG])), [PNG]);
    assert_eq!(
        wanted(&offered(&["text/plain", FILES, URIS])),
        [URIS, FILES, "text/plain"]
    );
}

#[test]
fn newest_first_and_the_same_only_once() {
    let mut history = History::default();
    let first = history.add(text("eins"));
    history.add(text("zwei"));
    let again = history.add(text("eins"));
    assert_ne!(first, again);
    let titles: Vec<_> = history.clips.iter().map(|c| c.title.as_str()).collect();
    assert_eq!(titles, ["eins", "zwei"]);
    let two = history.clips[1].id;
    history.raise(two);
    assert_eq!(history.clips[0].id, two);
    history.remove(two);
    assert_eq!(history.clips.len(), 1);
}

#[test]
fn count_and_memory_stay_bounded() {
    let mut history = History::default();
    for i in 0..MAX_CLIPS + 20 {
        history.add(text(&format!("Text {i}")));
    }
    assert_eq!(history.clips.len(), MAX_CLIPS);
    for i in 0..60 {
        let big = format!("{i}{}", "x".repeat(MAX_TEXT - 10));
        history.add(text(&big));
    }
    let total: usize = history.clips.iter().map(Clip::bytes).sum();
    assert!(total <= MAX_TOTAL && history.clips.len() > 1);
}

#[test]
fn entries_say_what_they_are() {
    let clip = text("\n\n   Hallo\t  Welt \nzweite Zeile\n");
    assert_eq!(clip.title(), "Hallo Welt");
    assert_eq!(clip.detail(), "Text · 2 Zeilen");
    // Offered under every name programs ask for, unchanged.
    assert_eq!(clip.formats[0].names, TEXT);
    assert!(clip.formats[0].data.starts_with(b"\n\n   Hallo"));

    let list = b"file:///home/a/Mein%20Bild%C3%A4.png\r\nfile:///home/a/Ordner/\r\n";
    let files = Clip::new(vec![(URIS, list.to_vec())]).unwrap();
    assert_eq!(files.title(), "Mein Bildä.png");
    assert_eq!(files.detail(), "2 Dateien");

    let image = png(400, 200);
    assert_eq!(image.title(), "Bild 400 × 200");
    let thumb = image.thumb.as_ref().unwrap();
    assert_eq!((thumb.width(), thumb.height()), (THUMB, THUMB / 2));

    assert!(Clip::new(vec![(TEXT[0], b"  \n ".to_vec())]).is_none());
    assert!(Clip::new(vec![(TEXT[0], vec![0xff, 0xfe])]).is_none());
    assert!(Clip::new(Vec::new()).is_none());
    // Broken pictures are kept, without a small one.
    let broken = Clip::new(vec![(PNG, b"nope".to_vec())]).unwrap();
    assert!(broken.thumb.is_none());
}

#[test]
fn the_list_searches_whole_texts_and_ends_with_the_options() {
    let mut history = History::default();
    history.add(text("Erste Zeile\nirgendwo Nadel"));
    history.add(text("Heu"));
    let rows = history.rows("nadel", true);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].title, "Erste Zeile");
    let all = history.rows("", true);
    let targets: Vec<_> = all.iter().skip(2).map(|r| r.target.clone()).collect();
    assert_eq!(targets, [Target::ClipClear, Target::ClipSwitch]);
    history.clear();
    let off = history.rows("", false);
    assert_eq!(off.len(), 1);
    assert_eq!(off[0].title, "Verlauf einschalten");
}
