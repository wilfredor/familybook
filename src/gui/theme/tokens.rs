use super::colors::ColorTokens;
use super::density::DensityTokens;
use super::typography::TypographyTokens;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    Dark,
    Light,
}

impl gpui::Global for ThemeMode {}

#[derive(Debug, Clone)]
pub struct DesignTokens {
    pub colors: ColorTokens,
    pub typography: TypographyTokens,
    pub density: DensityTokens,
}

impl DesignTokens {
    pub fn new(mode: ThemeMode) -> Self {
        let colors = match mode {
            ThemeMode::Dark => ColorTokens::dark(),
            ThemeMode::Light => ColorTokens::light(),
        };

        Self {
            colors,
            typography: TypographyTokens::zed_like(),
            density: DensityTokens::compact(),
        }
    }
}
