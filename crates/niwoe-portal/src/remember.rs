//! "Immer für … verwenden" in the portal's own memory: xdg-desktop-portal
//! opens a type without asking once the same program was chosen often
//! enough for it (`desktop-used-apps` in the permission store: program,
//! count, threshold). Setting the count to the threshold makes the next
//! `OpenURI`/`OpenFile` of that app open the file at once. Written before
//! the answer goes out, so the frontend's own update counts on from here.

const STORE: &str = "org.freedesktop.impl.portal.PermissionStore";
const PATH: &str = "/org/freedesktop/impl/portal/PermissionStore";
const TABLE: &str = "desktop-used-apps";
/// The frontend's threshold when it has none stored.
const THRESHOLD: u32 = 3;

/// The entry: the program, its count and the threshold, as strings.
pub fn entry(choice: &str, threshold: u32) -> [String; 3] {
    [
        choice.to_owned(),
        threshold.to_string(),
        threshold.to_string(),
    ]
}

pub async fn always(conn: &zbus::Connection, app_id: &str, mime: &str, choice: &str) {
    let perms = entry(choice, THRESHOLD);
    let body = (TABLE, true, mime, app_id, &perms[..]);
    let iface = Some(STORE);
    match conn
        .call_method(Some(STORE), PATH, iface, "SetPermission", &body)
        .await
    {
        Ok(_) => tracing::info!(app_id, mime, choice, "portal remembers the program"),
        Err(e) => tracing::warn!("portal memory not set: {e}"),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_count_reaches_the_threshold() {
        assert_eq!(super::entry("firefox", 3), ["firefox", "3", "3"]);
    }
}
