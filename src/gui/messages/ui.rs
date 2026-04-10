use crate::gui::View;

#[derive(Debug, Clone)]
pub(crate) enum UiMsg {
    NavigateTo(View),
    ReloadDbStatus,
    ExtendedStatsLoaded(familybook::db::status::ExtendedDbStats),
    ToggleStatsSection(u8),
    SetReopenLastProject(bool),
    HighlightPathInTree(Vec<String>),
    ClearTreePathHighlight,
    DismissNotice,
    ToggleGlobalSearch,
    ToggleShortcutsOverlay,
    GlobalSearchNavigate(String),
    OpenUrl(&'static str),
}
