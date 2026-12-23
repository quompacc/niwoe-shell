//! The store's lists: "Entdecken" (tiles of the recommended programs, rows
//! of the popular ones), "Installiert", a category and the hits of a
//! search, in pages of two columns.
use super::{ids, mark, rows_fitting, spacer, trailing, Inner, StoreState, S};
use crate::store::{scan::ScanState, Listing, Section};
use niwoe_i18n::t;
use niwoe_ui::widget::collection::{
    cell_width, grid, pager, ItemRow, ItemTile, SectionLabel, TextLine,
};
use niwoe_ui::{widget::Widget, Theme};

pub(super) fn build(inner: Inner, state: &StoreState<'_>, theme: &Theme) -> Vec<Box<dyn Widget>> {
    let ui = state.ui;
    if ui.programs.is_empty() {
        let text = match ui.scan_state {
            ScanState::Failed => t!("The package list could not be read."),
            _ => t!("Reading the package list …"),
        };
        return vec![Box::new(TextLine::new(text, inner.width, false, true))];
    }
    let listing = crate::store::listing(ui);
    if listing.featured > 0 {
        discover(inner, &listing, state, theme)
    } else {
        list(inner, &listing, state, theme)
    }
}

fn label(text: &str, width: i32, out: &mut Vec<Box<dyn Widget>>) {
    out.push(Box::new(SectionLabel::new(text, width)));
    out.push(spacer(S.label_gap));
}

fn row(
    index: usize,
    listing: &Listing<'_>,
    width: i32,
    state: &StoreState<'_>,
    theme: &Theme,
) -> Box<dyn Widget> {
    let program = listing.items[index];
    Box::new(ItemRow::new(
        ids::open_id(index),
        width,
        mark(program, state.icons, super::ICON_SIZE),
        (&program.name, listing.matched[index], &program.summary),
        trailing(program, ids::act_id(index), state, theme),
    ))
}

/// The start page: four tiles, then as many popular rows as fit.
fn discover(
    inner: Inner,
    listing: &Listing<'_>,
    state: &StoreState<'_>,
    theme: &Theme,
) -> Vec<Box<dyn Widget>> {
    let mut out = Vec::new();
    label(t!("Recommended"), inner.width, &mut out);
    let tile_w = cell_width(inner.width, S.tile_columns, S.item_gap);
    let tiles: Vec<Box<dyn Widget>> = (0..listing.featured.min(S.tile_columns as usize))
        .map(|i| {
            let program = listing.items[i];
            Box::new(ItemTile::new(
                ids::open_id(i),
                tile_w,
                mark(
                    program,
                    state.icons,
                    niwoe_tokens::Hub::DEFAULT.tile_icon_size as u32,
                ),
                (&program.name, &program.summary),
                trailing(program, ids::act_id(i), state, theme),
            )) as Box<dyn Widget>
        })
        .collect();
    out.push(Box::new(grid(
        S.tile_columns as usize,
        S.item_gap,
        S.row_gap,
        tiles,
    )));
    let popular = listing.items.len() - listing.featured;
    if popular == 0 {
        return out;
    }
    out.push(spacer(S.section_gap));
    label(t!("Popular"), inner.width, &mut out);
    let used = (S.label_height + S.label_gap) * 2 + S.tile_height + S.section_gap;
    let slots = rows_fitting(inner.height - used) * S.list_columns as usize;
    let row_w = cell_width(inner.width, S.list_columns, S.item_gap);
    let rows: Vec<Box<dyn Widget>> = (listing.featured..listing.items.len())
        .take(slots)
        .map(|i| row(i, listing, row_w, state, theme))
        .collect();
    out.push(Box::new(grid(
        S.list_columns as usize,
        S.item_gap,
        S.row_gap,
        rows,
    )));
    out
}

/// The items one page of a list shows, and how many pages there are.
pub(super) fn page_range(
    page: usize,
    per_page: usize,
    count: usize,
) -> (std::ops::Range<usize>, usize) {
    let per_page = per_page.max(1);
    let pages = count.div_ceil(per_page).max(1);
    let page = page.min(pages - 1);
    let start = page * per_page;
    (start..(start + per_page).min(count), pages)
}

/// Items per page of a list in `inner`: rows that fit below the heading
/// and above the pager, two to a row.
pub(super) fn per_page(inner: Inner) -> usize {
    let reserved = S.label_height + S.label_gap + S.section_gap + S.action_height;
    rows_fitting(inner.height - reserved) * S.list_columns as usize
}

fn list(
    inner: Inner,
    listing: &Listing<'_>,
    state: &StoreState<'_>,
    theme: &Theme,
) -> Vec<Box<dyn Widget>> {
    let ui = state.ui;
    let count = listing.items.len();
    let searching = !ui.query.trim().is_empty();
    let mut out = Vec::new();
    let heading = match (searching, count) {
        (true, 1) => t!("1 result").to_string(),
        (true, n) => t!("{count} results", count = n),
        (false, 1) => t!("1 app").to_string(),
        (false, n) => t!("{count} apps", count = n),
    };
    label(&heading, inner.width, &mut out);
    if count == 0 {
        let text = match (searching, ui.section) {
            (true, _) => {
                if ui.flathub() == crate::flathub::Source::Off {
                    t!("Nothing found. Flathub has many more apps; it can be turned on on the page “Flathub”.")
                } else {
                    t!("Nothing found. The store knows the apps of its catalog and all installed ones; libraries and tools without a window are not included.")
                }
            }
            (false, Section::Installed) => t!("No apps installed yet."),
            _ => t!("There is nothing in this category right now."),
        };
        out.push(Box::new(TextLine::new(text, inner.width, false, true)));
        return out;
    }
    let (range, pages) = page_range(ui.page, per_page(inner), count);
    let row_w = cell_width(inner.width, S.list_columns, S.item_gap);
    let rows: Vec<Box<dyn Widget>> = range
        .map(|i| row(i, listing, row_w, state, theme))
        .collect();
    let shown_rows = rows.len().div_ceil(S.list_columns as usize) as i32;
    out.push(Box::new(grid(
        S.list_columns as usize,
        S.item_gap,
        S.row_gap,
        rows,
    )));
    if let Some(pager) = pager(
        inner.width,
        ui.page,
        pages,
        (ids::PAGE_PREVIOUS, ids::PAGE_NEXT),
    ) {
        // The pager stays at the bottom, wherever the rows end.
        let rows_h = shown_rows * (S.row_height + S.row_gap) - S.row_gap;
        let used = S.label_height + S.label_gap + rows_h + S.action_height;
        out.push(spacer((inner.height - used).max(S.section_gap)));
        out.push(Box::new(pager));
    }
    out
}
