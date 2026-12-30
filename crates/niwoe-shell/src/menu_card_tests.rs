use super::*;

const LINES: [Line<'_>; 4] = [
    Line::Title("HH"),
    Line::Row(Row {
        label: "HH",
        icon: Some(Symbol::Minus),
        enabled: true,
        depth: 0,
        more: false,
    }),
    Line::Rule,
    Line::Row(Row {
        label: "HH",
        icon: None,
        enabled: true,
        depth: 1,
        more: false,
    }),
];

/// The first and the last line of pixels that differ from the ground in
/// `columns` of `rect`, from its upper and lower edge.
fn free(card: &Pixmap, rect: Rect, columns: std::ops::Range<i32>) -> (i32, i32) {
    let scale = niwoe_ui::scale::current();
    let at = |x: i32, y: i32| card.pixel(x as u32, y as u32).unwrap();
    let (top, end) = (scale.px(rect.y), scale.px(rect.y + rect.height));
    let ground = at(scale.px(columns.start), top + 1);
    let drawn = |y: &i32| {
        (scale.px(columns.start)..scale.px(columns.end)).any(|x| {
            let (a, b) = (at(x, *y), ground);
            a.red().abs_diff(b.red()) > 60
        })
    };
    let first = (top + 1..end).find(drawn).expect("something is drawn");
    let last = (top + 1..end).rev().find(drawn).unwrap();
    (first - top, end - 1 - last)
}

#[test]
fn text_and_signs_stand_in_the_middle_of_their_row() {
    let theme = ThemeConfig::default();
    for factor in [120, 150, 180, 240] {
        let _scale = niwoe_ui::scale::enter(niwoe_ui::Scale::from_steps(factor));
        let plan = plan(&LINES, None, i32::MAX);
        let card = plan.paint(&LINES, None, &theme, Ground::Card).unwrap();
        for (line, rect) in LINES.iter().zip(&plan.rects) {
            let text = match line {
                Line::Rule => continue,
                Line::Title(_) => T::HORIZONTAL_PAD,
                Line::Row(row) => plan.text + row.depth * T::INDENT,
            };
            let (over, under) = free(&card, *rect, text..text + 14);
            assert!((over - under).abs() <= 2, "{factor}: {over} {under}");
        }
        let sign = T::HORIZONTAL_PAD..T::HORIZONTAL_PAD + ICON;
        let (over, under) = free(&card, plan.rects[1], sign);
        assert!((over - under).abs() <= 1, "{factor}: {over} {under}");
    }
}

#[test]
fn the_lit_row_keeps_one_distance_to_every_rim() {
    let plan = plan(&LINES, None, i32::MAX);
    let (first, last) = (plan.rects[0], plan.rects[3]);
    let rims = [
        first.x,
        first.y,
        plan.width - first.x - first.width,
        plan.height - last.y - last.height,
    ];
    assert_eq!(rims, [T::VERTICAL_PAD; 4]);
}

#[test]
fn a_menu_is_as_wide_as_its_text_within_limits() {
    let wide = |label: &str| {
        let lines = [Line::Row(Row::new(Some(Symbol::Start), label))];
        plan(&lines, None, i32::MAX).width
    };
    assert_eq!(wide("x"), T::LEAST);
    assert_eq!(wide(&"lang ".repeat(40)), T::MOST);
    let label = "Von der Leiste lösen und";
    let used = plan(&LINES, None, i32::MAX).text + measure_text(label, TEXT).0;
    assert_eq!(wide(label), (used + T::HORIZONTAL_PAD).max(T::LEAST));
}

#[test]
fn a_menu_stays_on_what_it_lies_on() {
    for at in [(0, 0), (870, 10), (10, 610), (880, 620)] {
        let (x, y) = within(at, (200, 100), (880, 620));
        assert!(x >= 0 && x + 200 <= 880 && y >= 0 && y + 100 <= 620);
    }
}
