use super::*;

fn wrap(e: &Editor) -> Wrap {
    Wrap::new(&e.lines, None)
}

fn pos(line: usize, at: usize) -> Pos {
    Pos { line, at }
}

fn typed(e: &mut Editor, s: &str) {
    for c in s.chars() {
        e.insert(&c.to_string());
    }
}

#[test]
fn typing_goes_back_word_by_word() {
    let mut e = Editor::new("");
    typed(&mut e, "eins zwei");
    assert!(e.undo());
    assert_eq!(e.text(), "eins ");
    assert!(e.undo());
    assert_eq!(e.text(), "");
    assert!(!e.undo() && !e.dirty());
    assert!(e.redo() && e.redo() && !e.redo());
    assert_eq!(e.text(), "eins zwei");
    assert_eq!(e.caret, pos(0, 9));
}

#[test]
fn erasing_goes_back_in_one_step_and_restores_the_caret() {
    let mut e = Editor::new("Grüße\nzwei");
    e.put(pos(0, 7), false);
    for _ in 0..3 {
        let w = wrap(&e);
        e.erase(Go::Left, &w);
    }
    assert_eq!(e.text(), "Gr\nzwei");
    e.undo();
    assert_eq!((e.text().as_str(), e.caret), ("Grüße\nzwei", pos(0, 7)));
    let w = wrap(&e);
    e.erase(Go::Right, &w);
    assert_eq!(e.text(), "Grüßezwei");
    e.undo();
    e.select(pos(0, 2), pos(1, 2));
    e.insert("x\ny");
    assert_eq!((e.text().as_str(), e.caret), ("Grx\nyei", pos(1, 1)));
    e.undo();
    assert_eq!(e.selection(), (pos(0, 2), pos(1, 2)));
    assert_eq!(e.selected_text(), "üße\nzw");
}

#[test]
fn the_dot_goes_when_the_text_is_that_of_the_file() {
    let mut e = Editor::new("a");
    e.put(pos(0, 1), false);
    typed(&mut e, "b");
    let state = e.state();
    e.kept(state);
    assert!(!e.dirty());
    // Typing on after saving is a change of its own.
    typed(&mut e, "c");
    assert!(e.dirty());
    e.undo();
    assert!(!e.dirty());
    e.undo();
    assert!(e.dirty());
    e.insert("z");
    e.undo();
    // The state of the file cannot be reached any more.
    assert!(e.dirty());
}

#[test]
fn undo_is_the_exact_way_back() {
    // A walk of changes, some thousand of them, there and back again.
    let start = "eins\n\nzwei drei\nGrüße 日本\n";
    let mut e = Editor::new(start);
    let mut seed = 7u64;
    let mut next = |n: usize| {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 33) as usize % n
    };
    let news = ["", "ä", "\n", "x\ny\n", "lang und breit", " "];
    for _ in 0..2000 {
        let (l1, l2) = (next(e.lines.len()), next(e.lines.len()));
        let a = e.valid(pos(l1, next(12)));
        let b = e.valid(pos(l2, next(12)));
        let mut w = Wrap::new(&e.lines, Some(9));
        e.touched.clear();
        e.replace(a.min(b), a.max(b), news[next(news.len())]);
        for t in e.touched.drain(..) {
            w.replace(&e.lines, t.line, t.old, t.new);
        }
        assert_eq!(w.rows(), Wrap::new(&e.lines, Some(9)).rows());
    }
    let end = e.text();
    while e.undo() {}
    assert_eq!(e.text(), start);
    while e.redo() {}
    assert_eq!(e.text(), end);
}

#[test]
fn the_caret_goes_by_words_rows_and_whole_characters() {
    let mut e = Editor::new("    let größe = e\u{301}x;\nkurz\n\nlang genug hier");
    let w = wrap(&e);
    e.go(Go::WordRight, false, &w);
    assert_eq!(e.caret, pos(0, 4));
    e.go(Go::WordRight, true, &w);
    e.go(Go::WordRight, true, &w);
    assert_eq!(e.selected_text(), "let größe ");
    e.go(Go::Right, false, &w);
    assert_eq!(e.caret, e.anchor);
    e.go(Go::RowEnd, false, &w);
    e.go(Go::Left, false, &w);
    e.go(Go::Left, false, &w);
    e.go(Go::Left, false, &w);
    assert_eq!(&e.lines[0][e.caret.at..], "e\u{301}x;");
    e.go(Go::RowStart, false, &w);
    assert_eq!(e.caret.at, 4);
    e.go(Go::RowStart, false, &w);
    assert_eq!(e.caret.at, 0);
    // Up and down keep to the column over shorter lines.
    e.put(pos(0, 12), false);
    e.go(Go::Down(1), false, &w);
    assert_eq!(e.caret, pos(1, 4));
    e.go(Go::Down(2), false, &w);
    assert_eq!(e.caret, pos(3, 11));
    e.go(Go::Down(1), false, &w);
    assert_eq!(e.caret, e.end());
    e.go(Go::Up(99), false, &w);
    assert_eq!(e.caret, pos(0, 12));
}

#[test]
fn a_broken_line_is_walked_row_by_row() {
    let mut e = Editor::new("eins zwei drei");
    let w = Wrap::new(&e.lines, Some(9));
    e.go(Go::RowEnd, false, &w);
    assert_eq!((e.caret.at, w.row(e.caret)), (9, 0));
    e.go(Go::Down(1), false, &w);
    assert_eq!((e.caret.at, w.row(e.caret)), (14, 1));
    e.go(Go::RowStart, false, &w);
    assert_eq!(e.caret.at, 10);
}

#[test]
fn clicks_take_words_and_lines() {
    let e = Editor::new("fn größe(a)\nx");
    let word = |at| {
        let (a, b) = e.word(pos(0, at));
        &e.lines[0][a.at..b.at]
    };
    assert_eq!(word(4), "größe");
    assert_eq!(word(10), "größe");
    assert_eq!(word(12), "a");
    assert_eq!(word(13), ")");
    assert_eq!(e.whole_line(0), (pos(0, 0), pos(1, 0)));
    assert_eq!(e.whole_line(1), (pos(1, 0), pos(1, 1)));
    assert_eq!(Editor::new("").word(pos(0, 0)), (pos(0, 0), pos(0, 0)));
}
