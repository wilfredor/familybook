#![allow(dead_code, unused_imports)]

pub mod appearance;
pub mod colors;
pub mod density;
pub mod elevation;
pub mod tokens;
pub mod typography;

pub use appearance::{
    AppTheme, apply_code_text, apply_control_focus_ring, apply_panel_default, apply_panel_elevated,
    apply_panel_muted, apply_text_muted, apply_text_secondary,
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

impl ActiveTheme for gpui::WindowContext<'_> {
    fn theme(&self) -> &AppTheme {
        self.global::<AppTheme>()
    }
}
