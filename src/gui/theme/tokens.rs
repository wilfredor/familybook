use super::colors::ColorTokens;
use super::density::DensityTokens;
use super::typography::TypographyTokens;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    Dark,
    Light,
    Win95,
}

impl ThemeMode {
    pub fn next(self) -> Self {
        match self {
            ThemeMode::Dark => ThemeMode::Light,
            ThemeMode::Light => ThemeMode::Win95,
            ThemeMode::Win95 => ThemeMode::Dark,
        }
    }

    pub fn label_es(self) -> &'static str {
        match self {
            ThemeMode::Dark => "Oscuro",
            ThemeMode::Light => "Claro",
            ThemeMode::Win95 => "Windows 95",
        }
    }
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
            ThemeMode::Win95 => ColorTokens::win95(),
        };

        let typography = match mode {
            ThemeMode::Win95 => TypographyTokens::windows95(),
            ThemeMode::Dark | ThemeMode::Light => TypographyTokens::zed_like(),
        };

        let density = match mode {
            ThemeMode::Win95 => DensityTokens::windows95(),
            ThemeMode::Dark | ThemeMode::Light => DensityTokens::compact(),
        };

        Self {
            colors,
            typography,
            density,
        }
    }
}
