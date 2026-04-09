use gpui::{Hsla, rgb};

fn c(hex: u32) -> Hsla {
    rgb(hex).into()
}

#[derive(Debug, Clone)]
pub struct BackgroundTokens {
    pub app: Hsla,
    pub surface: Hsla,
    pub panel: Hsla,
    pub panel_muted: Hsla,
    pub elevated: Hsla,
    pub overlay: Hsla,
    pub selected: Hsla,
    pub selected_inactive: Hsla,
    pub hover: Hsla,
    pub drag_target: Hsla,
}

#[derive(Debug, Clone)]
pub struct BorderTokens {
    pub default: Hsla,
    pub muted: Hsla,
    pub strong: Hsla,
    pub focus: Hsla,
    pub selected: Hsla,
}

#[derive(Debug, Clone)]
pub struct BevelTokens {
    /// Outer edge: pure white (outermost light corner)
    pub white: Hsla,
    /// Inner light edge (#DFDFDF)
    pub light_highlight: Hsla,
    /// Inner dark edge (#808080)
    pub dark_shadow: Hsla,
    /// Outer edge: near-black (outermost dark corner)
    pub black: Hsla,
    /// Window/dialog face color
    pub face: Hsla,
}

#[derive(Debug, Clone)]
pub struct TextTokens {
    pub primary: Hsla,
    pub secondary: Hsla,
    pub muted: Hsla,
    pub disabled: Hsla,
    pub accent: Hsla,
    pub inverse: Hsla,
}

#[derive(Debug, Clone)]
pub struct AccentTokens {
    pub default: Hsla,
    pub hover: Hsla,
    pub active: Hsla,
    pub subtle: Hsla,
}

#[derive(Debug, Clone)]
pub struct StatusTokens {
    pub success: Hsla,
    pub warning: Hsla,
    pub error: Hsla,
    pub info: Hsla,
}

#[derive(Debug, Clone)]
pub struct TechnicalContentTokens {
    pub code_bg: Hsla,
    pub code_border: Hsla,
    pub code_inline: Hsla,
    pub list_row_hover: Hsla,
    pub list_row_selected: Hsla,
    pub pane_drop_target: Hsla,
    pub scrollbar_thumb: Hsla,
    pub scrollbar_thumb_hover: Hsla,
}

#[derive(Debug, Clone)]
pub struct ColorTokens {
    pub bg: BackgroundTokens,
    pub border: BorderTokens,
    pub bevel: BevelTokens,
    pub text: TextTokens,
    pub accent: AccentTokens,
    pub status: StatusTokens,
    pub tech: TechnicalContentTokens,
}

impl ColorTokens {
    pub fn dark() -> Self {
        // Values from Zed "One Dark" theme (assets/themes/one/one.json).
        Self {
            bg: BackgroundTokens {
                app: c(0x21252B),
                surface: c(0x282C34),
                panel: c(0x282C34),
                panel_muted: c(0x21252B),
                elevated: c(0x2C313A),
                overlay: c(0x2C313A).opacity(0.97),
                selected: c(0x3E4452),
                selected_inactive: c(0x3A3F4B),
                hover: c(0x2C313A),
                drag_target: c(0x528BFF).opacity(0.2),
            },
            border: BorderTokens {
                default: c(0x3E4452),
                muted: c(0x2C313A),
                strong: c(0x4B5263),
                focus: c(0x528BFF),
                selected: c(0x3E4452),
            },
            bevel: BevelTokens {
                white: c(0x4A5162),
                light_highlight: c(0x3E4452),
                dark_shadow: c(0x1A1E27),
                black: c(0x13161E),
                face: c(0x2C313A),
            },
            text: TextTokens {
                primary: c(0xABB2BF),
                secondary: c(0x828997),
                muted: c(0x5C6370),
                disabled: c(0x4B5263),
                accent: c(0x61AFEF),
                inverse: c(0x21252B),
            },
            accent: AccentTokens {
                default: c(0x61AFEF),
                hover: c(0x61AFEF),
                active: c(0x4E9FE0),
                subtle: c(0x2C313A),
            },
            status: StatusTokens {
                success: c(0x98C379),
                warning: c(0xE5C07B),
                error: c(0xE06C75),
                info: c(0x61AFEF),
            },
            tech: TechnicalContentTokens {
                code_bg: c(0x21252B),
                code_border: c(0x2C313A),
                code_inline: c(0x61AFEF),
                list_row_hover: c(0x2C313A),
                list_row_selected: c(0x3E4452),
                pane_drop_target: c(0x528BFF).opacity(0.2),
                scrollbar_thumb: c(0xABB2BF).opacity(0.20),
                scrollbar_thumb_hover: c(0x3E4452),
            },
        }
    }

    pub fn light() -> Self {
        // Values from Zed "One Light" theme (assets/themes/one/one.json).
        Self {
            bg: BackgroundTokens {
                app: c(0xF0F0F0),
                surface: c(0xFAFAFA),
                panel: c(0xF5F5F5),
                panel_muted: c(0xF0F0F0),
                elevated: c(0xFFFFFF),
                overlay: c(0xFFFFFF).opacity(0.97),
                selected: c(0xCACACA),
                selected_inactive: c(0xD4D4D5),
                hover: c(0xE8E8E9),
                drag_target: c(0x7E8087).opacity(0.5),
            },
            border: BorderTokens {
                default: c(0xC9C9CA),
                muted: c(0xE8E8E9),
                strong: c(0xD3D3D4),
                focus: c(0x7D82E8),
                selected: c(0xCBCDF6),
            },
            bevel: BevelTokens {
                white: c(0xFFFFFF),
                light_highlight: c(0xFAFAFA),
                dark_shadow: c(0x7E8087),
                black: c(0x404040),
                face: c(0xF0F0F0),
            },
            text: TextTokens {
                primary: c(0x242529),
                secondary: c(0x58585A),
                muted: c(0x7E8086),
                disabled: c(0x7E8086),
                accent: c(0x5C78E2),
                inverse: c(0xFAFAFA),
            },
            accent: AccentTokens {
                default: c(0x5C78E2),
                hover: c(0x5C78E2),
                active: c(0x4F67C8),
                subtle: c(0xE8E8E9),
            },
            status: StatusTokens {
                success: c(0x669F59),
                warning: c(0xA48819),
                error: c(0xD36151),
                info: c(0x5C78E2),
            },
            tech: TechnicalContentTokens {
                code_bg: c(0xFAFAFA),
                code_border: c(0xE8E8E9),
                code_inline: c(0x5C78E2),
                list_row_hover: c(0xE8E8E9),
                list_row_selected: c(0xCACACA),
                pane_drop_target: c(0x7E8087).opacity(0.5),
                scrollbar_thumb: c(0x383A41).opacity(0.30),
                scrollbar_thumb_hover: c(0xE8E8E9),
            },
        }
    }

    pub fn win95() -> Self {
        Self {
            bg: BackgroundTokens {
                app: c(0x008080),
                surface: c(0xC0C0C0),
                panel: c(0xC0C0C0),
                panel_muted: c(0xD4D0C8),
                elevated: c(0xE0E0E0),
                overlay: c(0xD4D0C8).opacity(0.98),
                selected: c(0x000080),
                selected_inactive: c(0xA0A0A0),
                hover: c(0xDCDCDC),
                drag_target: c(0xA9A9A9),
            },
            border: BorderTokens {
                default: c(0x808080),
                muted: c(0xA0A0A0),
                strong: c(0x404040),
                focus: c(0x000080),
                selected: c(0x000080),
            },
            bevel: BevelTokens {
                white: c(0xFFFFFF),
                light_highlight: c(0xDFDFDF),
                dark_shadow: c(0x808080),
                black: c(0x000000),
                face: c(0xC0C0C0),
            },
            text: TextTokens {
                primary: c(0x000000),
                secondary: c(0x101010),
                muted: c(0x303030),
                disabled: c(0x808080),
                accent: c(0x000080),
                inverse: c(0xFFFFFF),
            },
            accent: AccentTokens {
                default: c(0x000080),
                hover: c(0x0000A0),
                active: c(0x000060),
                subtle: c(0xC0C0C0),
            },
            status: StatusTokens {
                success: c(0x008000),
                warning: c(0x808000),
                error: c(0x800000),
                info: c(0x000080),
            },
            tech: TechnicalContentTokens {
                code_bg: c(0xFFFFFF),
                code_border: c(0x808080),
                code_inline: c(0x000080),
                list_row_hover: c(0xDCDCDC),
                list_row_selected: c(0x000080),
                pane_drop_target: c(0xA0A0A0),
                scrollbar_thumb: c(0xC0C0C0),
                scrollbar_thumb_hover: c(0x808080),
            },
        }
    }
}
