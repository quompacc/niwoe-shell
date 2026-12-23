#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PinnedApp {
    pub label: String,
    pub program: String,
    pub args: Vec<String>,
    pub terminal: bool,
    pub icon_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PanelWindowEntry {
    pub id: String,
    pub title: String,
    pub focused: bool,
    pub minimized: bool,
    pub app_id: Option<String>,
}
