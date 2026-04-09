use super::{ActiveTheme, AppTheme, ThemeMode};
use gpui::Styled;

/// Elevation levels for UI components.
/// Controls background color and shadow depth to create visual hierarchy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum ElevationIndex {
    /// App background color, typically the root level
    Background,
    /// Default panel/surface level
    Surface,
    /// Elevated surface (cards, modals without overlay)
    ElevatedSurface,
    /// Modal overlay surface (highest layer)
    ModalSurface,
}

impl ElevationIndex {
    /// Get the background color for this elevation level
    pub fn bg(self, cx: &gpui::App) -> gpui::Hsla {
        let colors = &cx.theme().tokens.colors;
        match self {
            ElevationIndex::Background => colors.bg.app,
            ElevationIndex::Surface => colors.bg.panel,
            ElevationIndex::ElevatedSurface => colors.bg.elevated,
            ElevationIndex::ModalSurface => colors.bg.overlay,
        }
    }

    /// Apply elevation styling (background + shadow) to a styled element
    pub fn apply<T: Styled>(self, element: T, cx: &gpui::App) -> T {
        let theme = cx.theme();
        let bg = self.bg(cx);
        let themed = element.bg(bg);

        if theme.reduce_effects {
            return themed;
        }
        match self {
            ElevationIndex::ElevatedSurface => themed.shadow_sm(),
            ElevationIndex::ModalSurface => themed.shadow_lg(),
            _ => themed,
        }
    }
}
