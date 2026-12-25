const DEFAULT_APP_TYPE_MAX: usize = 128;

/// Stable `'static` ids `prefix` + index, leaked once per table.
fn default_apps_id(
    table: &'static std::sync::OnceLock<Vec<&'static str>>,
    prefix: &str,
    len: usize,
    index: usize,
) -> Option<&'static str> {
    table
        .get_or_init(|| {
            (0..len)
                .map(|i| Box::leak(format!("{prefix}{i}").into_boxed_str()) as &'static str)
                .collect()
        })
        .get(index)
        .copied()
}

fn default_apps_group_id(index: usize) -> Option<&'static str> {
    static IDS: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    let len = crate::default_apps::DefaultAppCategory::ALL.len();
    default_apps_id(&IDS, crate::widget_action::DEFAULT_APPS_GROUP_PREFIX, len, index)
}

fn default_apps_store_id(index: usize) -> Option<&'static str> {
    static IDS: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    let len = crate::default_apps::DefaultAppCategory::ALL.len();
    default_apps_id(&IDS, crate::widget_action::DEFAULT_APPS_STORE_PREFIX, len, index)
}

fn default_apps_choice_id(index: usize) -> Option<&'static str> {
    static IDS: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    let len = crate::default_apps::MAX_APPS_PER_CATEGORY;
    default_apps_id(&IDS, crate::widget_action::DEFAULT_APPS_CHOICE_PREFIX, len, index)
}

fn default_apps_type_id(index: usize) -> Option<&'static str> {
    static IDS: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
    let prefix = crate::widget_action::DEFAULT_APPS_TYPE_PREFIX;
    default_apps_id(&IDS, prefix, DEFAULT_APP_TYPE_MAX, index)
}
