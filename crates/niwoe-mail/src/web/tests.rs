use super::*;

fn answer(head: &str, pixels: usize) -> Vec<u8> {
    let mut out = head.as_bytes().to_vec();
    out.extend(std::iter::repeat_n([10u8, 20, 250, 200], pixels).flatten());
    out
}

#[test]
fn the_answer_is_read_like_one_of_a_stranger() {
    let good = read(answer("2 3 1\n4 1.0 2.0 3.5 4.0\n\n", 6), 2).unwrap();
    assert_eq!(good.links, [([1.0, 2.0, 3.5, 4.0], 4)]);
    assert!(good.cut);
    // Red, green, blue, none above the alpha.
    assert_eq!(good.picture.data()[..4], [200, 20, 10, 200]);
    for (head, pixels) in [
        ("", 0),
        ("2 3 0\n", 6),
        ("2 3 0\n\n", 5),
        ("2 3 0\n\n", 7),
        ("3 2 0\n\n", 6),
        ("2 0 0\n\n", 0),
        ("2 99999 0\n\n", 6),
        ("2 3 0\nx 1 2 3 4\n\n", 6),
        ("2 3 0\n1 2 3\n\n", 6),
        ("-2 3 0\n\n", 6),
    ] {
        assert_eq!(read(answer(head, pixels), 2), None, "{head:?}");
    }
    let far = read(answer("2 3 0\n1 NaN 2 3 4\n1 1 inf 1 1\n\n", 6), 2).unwrap();
    assert!(far.links.is_empty());
}

#[test]
fn a_mail_without_colours_takes_those_of_the_window() {
    let own = Colors {
        text: [1, 2, 3],
        dim: [4, 5, 6],
        link: [7, 8, 9],
    };
    let white = Colors {
        text: [9, 9, 9],
        ..own
    };
    let mut mail = Html {
        body: "<p>a</p>".into(),
        ..Html::default()
    };
    assert!(page(&mail, own, white, 14.0).contains("color:#010203"));
    mail.colored = true;
    let page = page(&mail, own, white, 14.0);
    assert!(page.contains("background:white") && page.contains("color:#090909"));
    assert!(page.contains("default-src 'none'"));
}

#[test]
fn an_engine_that_was_left_behind_does_not_count() {
    let file = |numbers: &str| format!("/usr/lib/libwebkit2gtk-4.1.so.0{numbers}");
    assert!(is_maintained(&file(".20.0")));
    for old in [".19.7", ".9.1", "", ".x.1", "."] {
        assert!(!is_maintained(&file(old)), "{old:?}");
    }
}
