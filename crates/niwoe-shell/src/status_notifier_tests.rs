use std::collections::HashMap;

use zbus::zvariant::{OwnedValue, Structure, Value};

use super::{
    method_unsupported, normalize_menu_label, normalize_service, parse_dbus_menu_layout,
    parse_registration, snapshot_items, DbusMenuItemKind, DbusMenuLayoutNode, DbusMenuProperties,
    Registration, StatusNotifierItem, WatcherState, ITEM_PATH,
};

fn text_value(value: &'static str) -> OwnedValue {
    OwnedValue::try_from(Value::from(value)).expect("test string value converts")
}

fn item_node(id: i32, properties: DbusMenuProperties, children: Vec<OwnedValue>) -> OwnedValue {
    OwnedValue::try_from(Structure::from((id, properties, children)))
        .expect("test menu node converts")
}

fn props(entries: &[(&'static str, OwnedValue)]) -> DbusMenuProperties {
    entries
        .iter()
        .map(|(key, value)| ((*key).to_string(), value.try_clone().unwrap()))
        .collect::<HashMap<_, _>>()
}

#[test]
fn a_vanished_owner_takes_its_items_along() {
    let mut state = WatcherState::default();
    for (service, owner) in [
        (":1.40", ":1.40"),
        ("org.kde.StatusNotifierItem-7-1", ":1.41"),
        (":1.50", ":1.50"),
    ] {
        state.items.insert(
            service.to_string(),
            StatusNotifierItem {
                service: service.to_string(),
                path: "/StatusNotifierItem".to_string(),
                title: None,
                id: None,
                icon_name: None,
                icon_pixmap: None,
                menu_path: None,
                item_is_menu: false,
            },
        );
        state.owners.insert(service.to_string(), owner.to_string());
    }

    assert_eq!(state.remove_vanished(":1.40"), vec![":1.40".to_string()]);
    assert_eq!(
        state.remove_vanished(":1.41"),
        vec!["org.kde.StatusNotifierItem-7-1".to_string()]
    );
    assert!(state.remove_vanished(":1.99").is_empty());
    assert_eq!(state.items.keys().collect::<Vec<_>>(), vec![":1.50"]);
    assert_eq!(state.owners.len(), 1);
}

fn registration(id: &str, bus: &str, path: &str) -> Option<Registration> {
    Some(Registration {
        id: id.to_string(),
        bus: bus.to_string(),
        path: path.to_string(),
    })
}

#[test]
fn a_bus_name_registers_the_item_at_the_default_path() {
    assert_eq!(
        parse_registration(" org.kde.StatusNotifierItem-7-1 ", Some(":1.41")),
        registration(
            "org.kde.StatusNotifierItem-7-1",
            "org.kde.StatusNotifierItem-7-1",
            "/StatusNotifierItem"
        )
    );
    assert_eq!(
        parse_registration(":1.50", None),
        registration(":1.50", ":1.50", "/StatusNotifierItem")
    );
}

#[test]
fn a_path_registers_the_callers_item_at_that_path() {
    assert_eq!(
        parse_registration("/org/ayatana/NotificationItem/nm_applet", Some(":1.45")),
        registration(
            ":1.45/org/ayatana/NotificationItem/nm_applet",
            ":1.45",
            "/org/ayatana/NotificationItem/nm_applet"
        )
    );
    assert_eq!(parse_registration("/org/ayatana/x", None), None);
}

#[test]
fn a_bus_name_with_a_path_names_both() {
    assert_eq!(
        parse_registration(":1.45/org/ayatana/NotificationItem/nm_applet", Some(":1.9")),
        registration(
            ":1.45/org/ayatana/NotificationItem/nm_applet",
            ":1.45",
            "/org/ayatana/NotificationItem/nm_applet"
        )
    );
}

#[test]
fn empty_or_broken_registrations_are_refused() {
    assert_eq!(parse_registration("  ", Some(":1.4")), None);
    assert_eq!(parse_registration("/bad path", Some(":1.4")), None);
    assert_eq!(parse_registration("/trailing/", Some(":1.4")), None);
}

#[test]
fn a_path_item_leaves_with_its_connection() {
    let mut state = WatcherState::default();
    let id = ":1.45/org/ayatana/NotificationItem/nm_applet".to_string();
    state.items.insert(
        id.clone(),
        StatusNotifierItem {
            service: ":1.45".to_string(),
            path: "/org/ayatana/NotificationItem/nm_applet".to_string(),
            title: None,
            id: None,
            icon_name: None,
            icon_pixmap: None,
            menu_path: None,
            item_is_menu: false,
        },
    );
    state.owners.insert(id.clone(), ":1.45".to_string());
    assert!(state.remove_vanished(":1.4").is_empty());
    assert_eq!(state.remove_vanished(":1.45"), vec![id]);
    assert!(state.items.is_empty() && state.owners.is_empty());
}

#[test]
fn normalize_service_trims_input() {
    assert_eq!(
        normalize_service("  org.example.Tray  ".to_string()),
        "org.example.Tray"
    );
}

#[test]
fn snapshot_items_is_sorted_and_stable() {
    let mut state = WatcherState::default();
    state.items.insert(
        "z".to_string(),
        StatusNotifierItem {
            service: "z".to_string(),
            path: "/StatusNotifierItem".to_string(),
            title: None,
            id: None,
            icon_name: None,
            icon_pixmap: None,
            menu_path: None,
            item_is_menu: false,
        },
    );
    state.items.insert(
        "a".to_string(),
        StatusNotifierItem {
            service: "a".to_string(),
            path: "/StatusNotifierItem".to_string(),
            title: Some("A".to_string()),
            id: None,
            icon_name: Some("a-icon".to_string()),
            icon_pixmap: None,
            menu_path: Some("/Menu".to_string()),
            item_is_menu: false,
        },
    );
    assert_eq!(
        snapshot_items(&state),
        vec![
            StatusNotifierItem {
                service: "a".to_string(),
                path: "/StatusNotifierItem".to_string(),
                title: Some("A".to_string()),
                id: None,
                icon_name: Some("a-icon".to_string()),
                icon_pixmap: None,
                menu_path: Some("/Menu".to_string()),
                item_is_menu: false,
            },
            StatusNotifierItem {
                service: "z".to_string(),
                path: "/StatusNotifierItem".to_string(),
                title: None,
                id: None,
                icon_name: None,
                icon_pixmap: None,
                menu_path: None,
                item_is_menu: false,
            }
        ]
    );
}

#[test]
fn normalize_menu_label_removes_mnemonics() {
    assert_eq!(normalize_menu_label("_Open"), "Open");
    assert_eq!(normalize_menu_label("Save __As"), "Save _As");
    assert_eq!(normalize_menu_label("  E_xit  "), "Exit");
}

#[test]
fn parse_dbus_menu_layout_filters_hidden_items() {
    let root: DbusMenuLayoutNode = (
        0,
        DbusMenuProperties::new(),
        vec![
            item_node(
                1,
                props(&[("label", text_value("_Open")), ("enabled", true.into())]),
                Vec::new(),
            ),
            item_node(
                2,
                props(&[("label", text_value("Hidden")), ("visible", false.into())]),
                Vec::new(),
            ),
        ],
    );
    let menu = parse_dbus_menu_layout(7, root);
    assert_eq!(menu.revision, 7);
    assert_eq!(menu.root_id, 0);
    assert_eq!(menu.items.len(), 1);
    assert_eq!(menu.items[0].id, 1);
    assert_eq!(menu.items[0].label, "Open");
    assert!(menu.items[0].enabled);
    assert_eq!(menu.visible_item_count(), 1);
    assert_eq!(menu.actionable_item_count(), 1);
    assert_eq!(menu.first_item_label(), Some("Open"));
}

#[test]
fn parse_dbus_menu_layout_keeps_separators_and_children() {
    let child = item_node(
        11,
        props(&[("label", text_value("Child")), ("enabled", false.into())]),
        Vec::new(),
    );
    let root: DbusMenuLayoutNode = (
        0,
        DbusMenuProperties::new(),
        vec![
            item_node(10, props(&[("label", text_value("Parent"))]), vec![child]),
            item_node(12, props(&[("type", text_value("separator"))]), Vec::new()),
        ],
    );
    let menu = parse_dbus_menu_layout(1, root);
    assert_eq!(menu.items.len(), 2);
    assert_eq!(menu.items[0].children.len(), 1);
    assert_eq!(menu.items[0].children[0].label, "Child");
    assert!(!menu.items[0].children[0].enabled);
    assert_eq!(menu.items[1].kind, DbusMenuItemKind::Separator);
    assert_eq!(menu.visible_item_count(), 3);
    assert_eq!(menu.actionable_item_count(), 1);
}

#[test]
fn display_entries_flattens_children_with_depth() {
    let child = item_node(2, props(&[("label", text_value("Child"))]), Vec::new());
    let root: DbusMenuLayoutNode = (
        0,
        DbusMenuProperties::new(),
        vec![item_node(
            1,
            props(&[("label", text_value("Parent"))]),
            vec![child],
        )],
    );
    let entries = parse_dbus_menu_layout(1, root).display_entries();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].id, 1);
    assert_eq!(entries[0].depth, 0);
    assert_eq!(entries[1].id, 2);
    assert_eq!(entries[1].depth, 1);
}

#[test]
fn only_a_missing_method_falls_back_to_the_menu() {
    assert!(method_unsupported(
        "org.freedesktop.DBus.Error.UnknownMethod"
    ));
    assert!(method_unsupported(
        "org.freedesktop.DBus.Error.NotSupported"
    ));
    assert!(!method_unsupported("org.freedesktop.DBus.Error.NoReply"));
    assert!(!method_unsupported(
        "org.freedesktop.DBus.Error.ServiceUnknown"
    ));
}

fn named_item(
    service: &str,
    path: &str,
    title: Option<&str>,
    id: Option<&str>,
) -> StatusNotifierItem {
    StatusNotifierItem {
        service: service.to_string(),
        path: path.to_string(),
        title: title.map(str::to_string),
        id: id.map(str::to_string),
        icon_name: Some("nm-signal-75".to_string()),
        icon_pixmap: None,
        menu_path: None,
        item_is_menu: false,
    }
}

#[test]
fn an_item_is_named_by_title_then_id_then_path_then_well_known_name() {
    let ayatana = "/org/ayatana/NotificationItem/nm_applet";
    let name = |service, path, title, id| {
        named_item(service, path, title, id)
            .name()
            .map(str::to_string)
    };
    assert_eq!(
        name(":1.20", ayatana, Some("Network"), Some("nm-applet")).as_deref(),
        Some("Network")
    );
    assert_eq!(
        name(":1.20", ayatana, Some("  "), Some("nm-applet")).as_deref(),
        Some("nm-applet")
    );
    assert_eq!(
        name(":1.20", ayatana, None, None).as_deref(),
        Some("nm_applet")
    );
    assert_eq!(
        name("org.kde.StatusNotifierItem-7-1", ITEM_PATH, None, None).as_deref(),
        Some("StatusNotifierItem-7-1")
    );
}

#[test]
fn a_unique_bus_name_never_names_an_item() {
    assert_eq!(named_item(":1.20", ITEM_PATH, None, None).name(), None);
}
