#[derive(Debug, Clone)]
pub(crate) enum ExplorerMsg {
    SelectPerson(String),
    NavigateToPerson(String),
    NavigateBack,
    BeginPersonEdit,
    CancelPersonEdit,
    SavePersonEdit,
    DeletePerson(String),
    ConfirmDeletePerson(String),
    DismissDeletePersonConfirm,
    QuickSetBirthPlace(String, String),
    QuickSetDeathPlace(String, String),
    ToggleBatchMode,
    BatchTogglePerson(String),
    BatchSelectAll,
    BatchClearSelection,
    BatchApplyDeathPlace(String),
    BatchMarkDeceased,
    SetPeoplePage(usize),
    ToggleExplorerFilterPanel,
    ClearExplorerFilters,
    SetFilterGender(Option<String>),
    SetFilterDeceased(u8),
    CloseRelLinkMode,
    DoLinkExistingPerson(String),
    ConfirmDeleteRel {
        person_id: String,
        relation_type: String,
        related_person_id: String,
    },
    DeleteRel {
        person_id: String,
        relation_type: String,
        related_person_id: String,
    },
    DismissDeleteRelConfirm,
    PlacesSearchBirth(String),
    PlacesSelectBirth(String),
    PlacesSearchDeath(String),
    PlacesSelectDeath(String),
    ToggleHistoricalGroup,
    /// Close the tab at the given index.
    ClosePersonTab(usize),
    /// Switch to the tab at the given index.
    SwitchPersonTab(usize),
    /// Pin the tab at the given index (moves it to the pinned section).
    PinPersonTab(usize),
    /// Unpin the tab at the given index.
    UnpinPersonTab(usize),
    /// Close all tabs except the one at the given index.
    CloseOtherPersonTabs(usize),
    /// Close all tabs to the right of the given index.
    ClosePersonTabsToRight(usize),
    /// Close all tabs to the left of the given index (skips pinned).
    ClosePersonTabsToLeft(usize),
    /// Close all tabs (skips pinned).
    CloseAllPersonTabs,
    /// Activate the next tab (wraps around).
    NextPersonTab,
    /// Activate the previous tab (wraps around).
    PrevPersonTab,
    /// Reopen the last closed tab (Cmd+Shift+T).
    ReopenClosedPersonTab,
    /// Navigate forward (back-stack forward).
    NavigateForward,
}
