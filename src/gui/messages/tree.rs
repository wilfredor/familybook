use crate::gui::views::tree::{FanChartStyle, TreeLayoutMode};

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub(crate) enum TreeMsg {
    // navigation / loading
    LoadTreeForRoot(String),
    ReloadTree,
    // node expansion
    ExpandSiblings(String),
    CollapseSiblings(String),
    ToggleAncestors(String),
    ToggleChildren(String),
    // spouse
    SetActiveSpouse(Option<String>),
    ToggleSpouseMenu,
    // node add menu
    OpenNodeAddMenu(String),
    CloseNodeAddMenu,
    // display options
    SetPedigreeDepth(usize),
    SetTreeLayoutMode(TreeLayoutMode),
    SetTreeFanChartStyle(FanChartStyle),
    // export / print
    ExportTreeSvg,
    ExportTreePdf,
    PrintTree,
    ToggleDescendantsSection,
}
