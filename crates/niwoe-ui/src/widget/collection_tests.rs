use super::*;
use crate::{compute_layout, render, PixelSize};

fn theme() -> Theme {
    Theme::DARK
}

fn draw(root: &dyn Widget, width: u32, height: u32) -> crate::paint::LayoutTree {
    let layout = compute_layout(root, PixelSize { width, height }).unwrap();
    let mut pixmap = Pixmap::new(width, height).unwrap();
    render(root, &layout, &mut pixmap.as_mut(), &theme(), &|_| {
        WidgetState::Idle
    })
    .unwrap();
    layout
}

#[test]
fn a_row_puts_its_action_on_the_right_and_cuts_long_titles() {
    let row = ItemRow::new(
        Some("open-0"),
        400,
        Mark::letter("gimp"),
        (
            "A very long name that does not fit into the room of this row",
            Some((0, 6)),
            "Bildbearbeitung",
        ),
        Trailing::Action(ActionButton::new(Some("act-0"), "Installieren", false)),
    );
    assert!(row.title.ends_with('…') || row.title.len() < 60);
    assert_eq!(row.matched, None, "a cut title is not highlighted");
    let layout = draw(&row, 400, S.row_height as u32);
    let button = layout.root.children[0].rect;
    assert_eq!(button.x + button.width, 400 - S.item_pad);
    assert_eq!(button.height, S.action_height);
    assert_eq!(row.children()[0].id(), Some("act-0"));
}

#[test]
fn a_tile_keeps_its_action_at_the_bottom() {
    let tile = ItemTile::new(
        Some("open-1"),
        200,
        Mark::letter("Firefox"),
        ("Firefox", "Webbrowser"),
        Trailing::Action(ActionButton::new(Some("act-1"), "Installieren", true)),
    );
    let layout = draw(&tile, 200, S.tile_height as u32);
    let button = layout.root.children[0].rect;
    assert_eq!(button.x, S.item_pad);
    assert_eq!(button.y + button.height, S.tile_height - S.item_pad);
}

#[test]
fn disabled_pills_have_no_id() {
    let pager = pager(600, 0, 3, ("prev", "next")).unwrap();
    let ids: Vec<_> = pager.children().iter().map(|c| c.id()).collect();
    assert_eq!(ids[..2], [None, Some("next")]);
    assert!(super::pager(600, 0, 1, ("prev", "next")).is_none());
    let last = super::pager(600, 9, 3, ("prev", "next")).unwrap();
    let ids: Vec<_> = last.children().iter().map(|c| c.id()).collect();
    assert_eq!(ids[..2], [Some("prev"), None]);
}

#[test]
fn grids_fill_rows_and_cells_share_the_width() {
    let items: Vec<Box<dyn Widget>> = (0..5)
        .map(|_| {
            Box::new(ProgressBar {
                fraction: 0.5,
                width: 10,
            }) as Box<dyn Widget>
        })
        .collect();
    let grid = grid(2, 8, 8, items);
    assert_eq!(grid.children().len(), 3);
    assert_eq!(cell_width(100, 2, 10), 45);
    assert_eq!(Mark::letter("0 A.D.").letter_text(), Some("0"));
    assert_eq!(Mark::letter("über").letter_text(), Some("Ü"));
}
