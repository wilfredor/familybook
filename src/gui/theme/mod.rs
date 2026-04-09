#![allow(dead_code, unused_imports)]

pub mod appearance;
pub mod colors;
pub mod density;
pub mod elevation;
pub mod tokens;
pub mod typography;

pub use appearance::{
    AppTheme, apply_code_text, apply_control_focus_ring, apply_panel_default, apply_panel_elevated,
    apply_panel_muted, apply_raised_bevel, apply_raised_bevel_w95, apply_sunken_bevel,
    apply_sunken_bevel_w95, apply_text_muted, apply_text_secondary, w95_pressed_bevel_wrap,
    w95_raised_bevel_wrap, w95_raised_shadows, w95_sunken_bevel_wrap, w95_sunken_shadows,
};
pub use elevation::ElevationIndex;
pub use tokens::{DesignTokens, ThemeMode};
pub use typography::StyledTypography;

/// Trait to access the active theme from context.
/// Allows any context (App or WindowContext) to retrieve the global AppTheme.
pub trait ActiveTheme {
    fn theme(&self) -> &AppTheme;
}

impl ActiveTheme for gpui::App {
    fn theme(&self) -> &AppTheme {
        self.global::<AppTheme>()
    }
}
