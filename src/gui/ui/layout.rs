use gpui::{div, prelude::*};

/// Horizontal flexbox with items centered vertically
pub fn h_flex() -> gpui::Div {
    div().flex().flex_row().items_center()
}

/// Vertical flexbox
pub fn v_flex() -> gpui::Div {
    div().flex().flex_col()
}

/// Horizontal flexbox with gap and centered items
pub fn h_group() -> gpui::Div {
    h_flex().gap_2()
}

/// Vertical flexbox with gap
pub fn v_group() -> gpui::Div {
    v_flex().gap_2()
}
