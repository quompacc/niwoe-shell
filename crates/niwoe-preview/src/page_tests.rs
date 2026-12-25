use super::*;
use crate::mark;
use crate::table::shares;

fn page(text: &str, width: f32) -> (Page, Faces) {
    let mut faces = Faces::load("NoSuchFamilyNiwoe").unwrap();
    let doc = mark::read(text);
    let page = set(&doc, width, &mut faces, &|_| None);
    (page, faces)
}

fn row(page: &Page, i: usize) -> String {
    let pieces = &page.pieces[page.rows[i].pieces.clone()];
    pieces.iter().map(|p| &page.plain[p.at.clone()]).collect()
}

#[test]
fn words_stay_whole_and_within_the_width() {
    let text = "Vier **Böden** an der *Rückwand*, getragen von acht gedruckten **Halt**er*n*. ";
    let (p, _) = page(&text.repeat(6), 240.0);
    assert!(p.rows.len() > 8);
    let all: String = (0..p.rows.len()).map(|i| row(&p, i)).collect();
    assert_eq!(all.trim_end(), p.plain.trim_end());
    for (i, r) in p.rows.iter().enumerate() {
        let last = p.pieces[r.pieces.clone()].last().unwrap();
        assert!(last.x + last.width <= 240.5, "{}", row(&p, i));
        assert!(p.pieces[r.pieces.start].x < 0.01);
        // "Haltern" is one word in three looks.
        assert!(!row(&p, i).starts_with("er") && !row(&p, i).starts_with("n."));
    }
    for pair in p.rows.windows(2) {
        assert!(pair[1].top >= pair[0].top + pair[0].height - 0.01);
    }
}

#[test]
fn a_word_wider_than_the_page_is_cut() {
    let (p, _) = page(&format!("kurz {} Ende", "x".repeat(200)), 200.0);
    let last = |r: &Row| p.pieces[r.pieces.clone()].last().map(|p| p.x + p.width);
    assert!(p.rows.iter().all(|r| last(r).unwrap() <= 200.5));
    let all: String = (0..p.rows.len()).map(|i| row(&p, i)).collect();
    assert_eq!(all.trim_end(), p.plain.trim_end());
}

#[test]
fn what_is_clicked_is_what_is_there() {
    let (p, mut faces) = page("eins zwei\n\n|a|b|\n|-|-|\n|links|rechts|\n", 400.0);
    for word in ["zwei", "links", "rechts"] {
        let at = p.plain.find(word).unwrap();
        let row = p.rows.iter().find(|r| {
            let pieces = &p.pieces[r.pieces.clone()];
            pieces.iter().any(|p| p.at.contains(&at))
        });
        let row = row.unwrap();
        let pieces = &p.pieces[row.pieces.clone()];
        let piece = pieces.iter().find(|p| p.at.contains(&at)).unwrap();
        let hit = p.at(&mut faces, piece.x + 1.0, row.top + 5.0);
        assert_eq!(&p.plain[p.word(hit)], word);
        assert_eq!(p.top_of(at), Some(row.top));
    }
    assert_eq!(p.at(&mut faces, -50.0, -50.0), 0);
}

#[test]
fn lists_boxes_and_headings_have_their_shapes() {
    let text =
        "# Für dich & mich!\n\n- a\n- [x] b\n\n9. x\n10. y\n\n> z\n\n    code\tmit\n\n![B](b.png)";
    let (p, _) = page(text, 400.0);
    assert_eq!(p.heads[0].0, "für-dich--mich");
    let count = |f: fn(&Shape) -> bool| p.shapes.iter().filter(|s| f(s)).count();
    assert_eq!(count(|s| matches!(s, Shape::Dot(_))), 1);
    assert_eq!(count(|s| matches!(s, Shape::Check(_, true))), 1);
    assert_eq!(count(|s| matches!(s, Shape::Box(r) if r.h > 20.0)), 2);
    assert!(p.plain.contains("10.") && p.plain.contains("code    mit"));
    assert_eq!(p.pictures, ["b.png"]);
    let (p, _) = page("", 400.0);
    assert_eq!((p.rows.len(), p.height), (0, 0.0));
}

#[test]
fn wide_tables_share_the_room() {
    assert_eq!(shares(&[50.0, 60.0], 200.0), [50.0, 60.0]);
    assert_eq!(shares(&[50.0, 500.0, 900.0], 450.0), [50.0, 200.0, 200.0]);
    let long = "lang ".repeat(60);
    let (p, _) = page(&format!("|a|b|\n|-|-|\n|1|{long}|\n"), 300.0);
    let end = |p: &Piece| p.x + p.width;
    assert!(p.pieces.iter().all(|p| end(p) <= 300.5));
}
