fn settings_group_width(content_width: u32) -> i32 {
    content_width as i32 - SETTINGS_CHROME.content_pad * 2
}


/// Every page's card has the same height: the whole page body, with the
/// same distance to the bottom edge as to the sides. Its size never follows
/// the amount of content.
fn settings_group_height(content_height: u32) -> i32 {
    (content_height as i32 - SETTINGS_CHROME.content_pad).max(0)
}
