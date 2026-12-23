use super::super::form_scroll::ScrollArea;
use super::*;
use crate::event::PointerPosition;
use crate::{compute_layout, hit_test, render_idle, PixelSize};

const WIDTH: i32 = 800;

fn row(on: bool) -> FormRow {
    let switch = Switch {
        on,
        ids: ["turn-on", "turn-off"],
    };
    FormRow::new("Name", "Explanation", Some(Box::new(switch)))
}

fn id_at(root: &dyn Widget, size: PixelSize, x: i32, y: i32) -> Option<&'static str> {
    let layout = compute_layout(root, size).unwrap();
    let path = hit_test(&layout, PointerPosition { x, y })?;
    let mut widget = root;
    for &index in path.as_slice() {
        widget = widget.children()[index].as_ref();
    }
    widget.id()
}

#[test]
fn every_control_ends_at_the_same_edge() {
    let segments = Segments::new([("a", "A", true), ("b", "B", false)]);
    let button = FormButton {
        id: Some("go"),
        label: "Go".into(),
        primary: false,
    };
    let rows = [
        row(true),
        FormRow::new("Bar", "", Some(Box::new(segments))),
        FormRow::new("Button", "", Some(Box::new(button))),
    ];
    let card = FormCard::new("", rows, WIDTH);
    let layout = compute_layout(
        &card,
        PixelSize {
            width: WIDTH as u32,
            height: card.height() as u32,
        },
    )
    .unwrap();
    for (i, row) in layout.root.children.iter().enumerate() {
        let control = row.children[0].rect;
        assert_eq!(control.x + control.width, WIDTH - F.row_pad, "row {i}");
        assert_eq!(control.y * 2 + control.height, F.row_height, "row {i}");
    }
}

#[test]
fn a_switch_asks_for_the_other_state() {
    let size = PixelSize {
        width: WIDTH as u32,
        height: F.row_height as u32,
    };
    for (on, id) in [(false, "turn-on"), (true, "turn-off")] {
        let card = FormCard::new("", [row(on)], WIDTH);
        let x = WIDTH - F.row_pad - F.switch_width / 2;
        assert_eq!(id_at(&card, size, x, F.row_height / 2), Some(id));
    }
}

#[test]
fn the_segments_fill_the_bar_without_a_gap() {
    let bar = Segments::new([("a", "A", true), ("b", "B", false), ("c", "C", false)]);
    let size = PixelSize {
        width: F.segments_width as u32,
        height: F.segments_height as u32,
    };
    let y = F.segments_height / 2;
    for x in F.segments_inset..F.segments_width - F.segments_inset {
        assert!(id_at(&bar, size, x, y).is_some(), "nothing at {x}");
    }
}

fn long_page(offset: i32) -> ScrollArea {
    let cards = (0..4)
        .map(|_| FormCard::new("Group", [row(false), row(true)], WIDTH - 20))
        .collect();
    ScrollArea::new(cards, offset, 10, (WIDTH, 200))
}

#[test]
fn nothing_is_painted_or_hit_outside_the_scroll_area() {
    // The area stands 100 below the top, 200 tall.
    for offset in [0, 90, 10_000] {
        let above = super::super::Container::leaf(sized(WIDTH, 100));
        let page =
            super::super::Container::column(0, vec![Box::new(above), Box::new(long_page(offset))]);
        let size = PixelSize {
            width: WIDTH as u32,
            height: 400,
        };
        let layout = compute_layout(&page, size).unwrap();
        let mut pixmap = tiny_skia::Pixmap::new(WIDTH as u32, 400).unwrap();
        render_idle(
            &page,
            &layout,
            &mut pixmap.as_mut(),
            &Theme::TOKYO_NIGHT_METRO,
        )
        .unwrap();
        let painted = |y: usize| {
            let row = WIDTH as usize * 4;
            pixmap.data()[y * row..(y + 1) * row].iter().any(|b| *b > 0)
        };
        assert!((0..100).chain(300..400).all(|y| !painted(y)), "{offset}");
        assert!((100..300).any(painted), "{offset}");
        for y in (0..100).chain(300..400) {
            assert_eq!(id_at(&page, size, WIDTH - 60, y), None, "{y}");
        }
    }
}

#[test]
fn a_page_scrolls_to_its_end_and_no_further() {
    let end = long_page(i32::MAX);
    let layout = compute_layout(
        &end,
        PixelSize {
            width: WIDTH as u32,
            height: 200,
        },
    )
    .unwrap();
    let content = layout.root.children[0].rect;
    assert_eq!(content.y + content.height, 200);
    let bar = layout.root.children[1].rect;
    assert_eq!(bar.y + bar.height, 200);
}

#[test]
fn an_open_list_lies_below_its_row_at_the_same_edge() {
    use super::super::form_list::DropDown;
    let drop = DropDown::new("open", "One", true);
    let list = FormRow::list([
        ListOption::new("one", "One", true),
        ListOption::new("two", "Two", false),
    ]);
    let rows = [FormRow::new("List", "", Some(Box::new(drop))), list];
    let card = FormCard::new("", rows, WIDTH);
    let size = PixelSize {
        width: WIDTH as u32,
        height: card.height() as u32,
    };
    let x = WIDTH - F.row_pad - F.control_width / 2;
    assert_eq!(id_at(&card, size, x, F.row_height / 2), Some("open"));
    let first = F.row_height + F.option_height / 2;
    assert_eq!(id_at(&card, size, x, first), Some("one"));
    assert_eq!(id_at(&card, size, x, first + F.option_height), Some("two"));
    assert_eq!(id_at(&card, size, F.row_pad, first), None);
}
