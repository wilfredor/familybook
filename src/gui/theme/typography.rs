#[derive(Debug, Clone)]
pub struct FontFamilyTokens {
    pub ui: &'static str,
    pub mono: &'static str,
}

#[derive(Debug, Clone)]
pub struct FontSizeTokens {
    pub xs: f32,
    pub sm: f32,
    pub md: f32,
    pub lg: f32,
}

#[derive(Debug, Clone)]
pub struct FontWeightTokens {
    pub regular: f32,
    pub medium: f32,
    pub semibold: f32,
}

#[derive(Debug, Clone)]
pub struct LineHeightTokens {
    pub tight: f32,
    pub normal: f32,
}

#[derive(Debug, Clone)]
pub struct TypographyTokens {
    pub family: FontFamilyTokens,
    pub size: FontSizeTokens,
    pub weight: FontWeightTokens,
    pub line_height: LineHeightTokens,
}

impl TypographyTokens {
    pub fn zed_like() -> Self {
        Self {
            family: FontFamilyTokens {
                ui: "SF Pro Text",
                mono: "SF Mono",
            },
            size: FontSizeTokens {
                xs: 11.0,
                sm: 12.0,
                md: 13.0,
                lg: 15.0,
            },
            weight: FontWeightTokens {
                regular: 400.0,
                medium: 500.0,
                semibold: 600.0,
            },
            line_height: LineHeightTokens {
                tight: 14.0,
                normal: 18.0,
            },
        }
    }

    pub fn windows95() -> Self {
        Self {
            family: FontFamilyTokens {
                ui: "W95FA", // W95FA = pixel-perfect Win95 font recreation; fallback: "Microsoft Sans Serif", "Arial"
                mono: "Courier New",
            },
            size: FontSizeTokens {
                xs: 11.0,
                sm: 11.0,
                md: 11.0,
                lg: 13.0,
            },
            weight: FontWeightTokens {
                regular: 400.0,
                medium: 400.0,
                semibold: 700.0,
            },
            line_height: LineHeightTokens {
                tight: 13.0,
                normal: 15.0,
            },
        }
    }
}

use super::ActiveTheme;
use gpui::{Pixels, Styled, px};

/// Trait to apply typography sizes to styled elements using context access.
/// Allows elements to access the active theme without receiving it as a parameter.
pub trait StyledTypography: gpui::Styled + Sized {
    fn text_ui(self, cx: &gpui::App) -> Self {
        self.text_size(cx.theme().text_md())
    }

    fn text_ui_sm(self, cx: &gpui::App) -> Self {
        self.text_size(cx.theme().text_sm())
    }

    fn text_ui_xs(self, cx: &gpui::App) -> Self {
        self.text_size(cx.theme().text_xs())
    }

    fn text_ui_lg(self, cx: &gpui::App) -> Self {
        self.text_size(cx.theme().text_lg())
    }
}

impl<E: gpui::Styled> StyledTypography for E {}
