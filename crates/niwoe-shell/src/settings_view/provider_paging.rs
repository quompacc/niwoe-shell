/// The items on `page` of a list with `slots` to a page.
pub(crate) fn provider_page_range(
    page: usize,
    slots: usize,
    count: usize,
) -> std::ops::Range<usize> {
    let slots = slots.max(1);
    let page = page.min(count.div_ceil(slots).max(1) - 1);
    let start = (page * slots).min(count);
    start..(start + slots).min(count)
}
