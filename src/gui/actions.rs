use super::{
    MenuCloseProject, MenuEditCopy, MenuEditCut, MenuEditPaste, MenuEditRedo, MenuEditSelectAll,
    MenuEditUndo, MenuGoBook, MenuGoConnections, MenuGoData, MenuGoDedupe, MenuGoDna,
    MenuGoExplorer, MenuGoHistorical, MenuGoSettings, MenuGoSync, MenuGoTree, MenuNewProject,
    MenuOpenFbook, MenuQuit, MenuRecentFbooks, MenuSaveFbook, MenuSaveProject,
};
use gpui::{KeyBinding, actions};

actions!(
    familybook_workspace,
    [
        FocusNext,
        FocusPrev,
        NavigateNextView,
        NavigatePrevView,
        GoExplorer,
        GoTree,
        GoConnections,
        GoDna,
        GoHistorical,
        GoDedupe,
        GoSync,
        GoData,
        GoBook,
        GoInfo,
        GoSettings,
        FocusSearch,
        ListMoveUp,
        ListMoveDown,
        ListActivate,
        DismissNotice,
        ToggleThemeMode,
        TextCopy,
        TextPaste,
        TextCut,
        TextSelectAll
    ]
);

pub fn default_key_bindings() -> Vec<KeyBinding> {
    vec![
        KeyBinding::new("tab", FocusNext, Some("Workspace")),
        KeyBinding::new("shift-tab", FocusPrev, Some("Workspace")),
        KeyBinding::new("ctrl-tab", NavigateNextView, Some("Workspace")),
        KeyBinding::new("ctrl-shift-tab", NavigatePrevView, Some("Workspace")),
        KeyBinding::new("cmd-tab", NavigateNextView, Some("Workspace")),
        KeyBinding::new("cmd-shift-tab", NavigatePrevView, Some("Workspace")),
        // Navigation — cmd variant: wired to MenuGo* so shortcuts appear in menus
        KeyBinding::new("cmd-1", MenuGoExplorer, Some("Workspace")),
        KeyBinding::new("cmd-2", MenuGoTree, Some("Workspace")),
        KeyBinding::new("cmd-3", MenuGoConnections, Some("Workspace")),
        KeyBinding::new("cmd-4", MenuGoHistorical, Some("Workspace")),
        KeyBinding::new("cmd-5", MenuGoDna, Some("Workspace")),
        KeyBinding::new("cmd-6", MenuGoBook, Some("Workspace")),
        KeyBinding::new("cmd-7", MenuGoSync, Some("Workspace")),
        KeyBinding::new("cmd-8", MenuGoData, Some("Workspace")),
        KeyBinding::new("cmd-9", MenuGoDedupe, Some("Workspace")),
        // Navigation — ctrl variant (Linux/Windows alt, keeps Go* internal actions)
        KeyBinding::new("ctrl-1", GoExplorer, Some("Workspace")),
        KeyBinding::new("ctrl-2", GoTree, Some("Workspace")),
        KeyBinding::new("ctrl-3", GoConnections, Some("Workspace")),
        KeyBinding::new("ctrl-4", GoHistorical, Some("Workspace")),
        KeyBinding::new("ctrl-5", GoDna, Some("Workspace")),
        KeyBinding::new("ctrl-6", GoBook, Some("Workspace")),
        KeyBinding::new("ctrl-7", GoSync, Some("Workspace")),
        KeyBinding::new("ctrl-8", GoData, Some("Workspace")),
        KeyBinding::new("ctrl-9", GoDedupe, Some("Workspace")),
        KeyBinding::new("/", FocusSearch, Some("Workspace")),
        KeyBinding::new("up", ListMoveUp, Some("ExplorerList")),
        KeyBinding::new("down", ListMoveDown, Some("ExplorerList")),
        KeyBinding::new("k", ListMoveUp, Some("ExplorerList")),
        KeyBinding::new("j", ListMoveDown, Some("ExplorerList")),
        KeyBinding::new("enter", ListActivate, Some("ExplorerList")),
        KeyBinding::new("escape", DismissNotice, Some("Workspace")),
        KeyBinding::new("cmd-shift-l", ToggleThemeMode, Some("Workspace")),
        KeyBinding::new("ctrl-shift-l", ToggleThemeMode, Some("Workspace")),
        // Text input clipboard — scoped to TextInput context
        KeyBinding::new("cmd-c", TextCopy, Some("TextInput")),
        KeyBinding::new("ctrl-c", TextCopy, Some("TextInput")),
        KeyBinding::new("cmd-v", TextPaste, Some("TextInput")),
        KeyBinding::new("ctrl-v", TextPaste, Some("TextInput")),
        KeyBinding::new("cmd-x", TextCut, Some("TextInput")),
        KeyBinding::new("ctrl-x", TextCut, Some("TextInput")),
        KeyBinding::new("cmd-a", TextSelectAll, Some("TextInput")),
        // File menu shortcuts
        KeyBinding::new("cmd-n", MenuNewProject, Some("Workspace")),
        KeyBinding::new("cmd-o", MenuOpenFbook, Some("Workspace")),
        KeyBinding::new("cmd-shift-o", MenuRecentFbooks, Some("Workspace")),
        KeyBinding::new("cmd-s", MenuSaveProject, Some("Workspace")),
        KeyBinding::new("cmd-shift-s", MenuSaveFbook, Some("Workspace")),
        KeyBinding::new("cmd-shift-w", MenuCloseProject, Some("Workspace")),
        // Edit menu shortcuts (route to active text input via key dispatch)
        KeyBinding::new("cmd-z", MenuEditUndo, Some("Workspace")),
        KeyBinding::new("cmd-shift-z", MenuEditRedo, Some("Workspace")),
        KeyBinding::new("cmd-x", MenuEditCut, Some("Workspace")),
        KeyBinding::new("cmd-c", MenuEditCopy, Some("Workspace")),
        KeyBinding::new("cmd-v", MenuEditPaste, Some("Workspace")),
        KeyBinding::new("cmd-a", MenuEditSelectAll, Some("Workspace")),
        // App menu shortcuts
        KeyBinding::new("cmd-,", MenuGoSettings, Some("Workspace")),
        KeyBinding::new("cmd-q", MenuQuit, Some("Workspace")),
    ]
}
