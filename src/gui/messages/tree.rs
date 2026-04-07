use crate::gui::views::tree::{FanChartStyle, TreeLayoutMode};

#[derive(Debug, Clone)]
pub(crate) enum TreeMsg {
    SetTreeLayoutMode(TreeLayoutMode),
    SetTreeFanChartStyle(FanChartStyle),
    ExportTreeSvg,
    ExportTreePdf,
    ToggleDescendantsSection,
}
