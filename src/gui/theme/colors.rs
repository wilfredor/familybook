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
    pub text: TextTokens,
    pub accent: AccentTokens,
    pub status: StatusTokens,
    pub tech: TechnicalContentTokens,
}

impl ColorTokens {
    pub fn dark() -> Self {
        // Values copied from Zed "One Dark" theme (assets/themes/one/one.json).
        Self {
            bg: BackgroundTokens {
                app: c(0x3B414D),
                surface: c(0x2F343E),
                panel: c(0x2F343E),
                panel_muted: c(0x2E343E),
                elevated: c(0x2F343E),
                overlay: c(0x2F343E).opacity(0.97),
                selected: c(0x454A56),
                selected_inactive: c(0x454A56),
                hover: c(0x363C46),
                drag_target: c(0x838994).opacity(0.5),
            },
            border: BorderTokens {
                default: c(0x464B57),
                muted: c(0x363C46),
                strong: c(0x414754),
                focus: c(0x47679E),
                selected: c(0x293B5B),
            },
            text: TextTokens {
                primary: c(0xDCE0E5),
                secondary: c(0xA9AFBC),
                muted: c(0x878A98),
                disabled: c(0x878A98),
                accent: c(0x74ADE8),
                inverse: c(0x282C33),
            },
            accent: AccentTokens {
                default: c(0x74ADE8),
                hover: c(0x74ADE8),
                active: c(0x5A9BDB),
                subtle: c(0x363C46),
            },
            status: StatusTokens {
                success: c(0xA1C181),
                warning: c(0xDEC184),
                error: c(0xD07277),
                info: c(0x74ADE8),
            },
            tech: TechnicalContentTokens {
                code_bg: c(0x282C33),
                code_border: c(0x363C46),
                code_inline: c(0x74ADE8),
                list_row_hover: c(0x363C46),
                list_row_selected: c(0x454A56),
                pane_drop_target: c(0x838994).opacity(0.5),
                scrollbar_thumb: c(0xC8CCD4).opacity(0.30),
                scrollbar_thumb_hover: c(0x363C46),
            },
        }
    }

    pub fn light() -> Self {
        // Values copied from Zed "One Light" theme (assets/themes/one/one.json).
        Self {
            bg: BackgroundTokens {
                app: c(0xDCDCDD),
                surface: c(0xEBEBEC),
                panel: c(0xEBEBEC),
                panel_muted: c(0xFAFAFA),
                elevated: c(0xEBEBEC),
                overlay: c(0xEBEBEC).opacity(0.97),
                selected: c(0xCACACA),
                selected_inactive: c(0xCACACA),
                hover: c(0xDFDFE0),
                drag_target: c(0x7E8087).opacity(0.5),
            },
            border: BorderTokens {
                default: c(0xC9C9CA),
                muted: c(0xDFDFE0),
                strong: c(0xD3D3D4),
                focus: c(0x7D82E8),
                selected: c(0xCBCDF6),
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
                subtle: c(0xDFDFE0),
            },
            status: StatusTokens {
                success: c(0x669F59),
                warning: c(0xA48819),
                error: c(0xD36151),
                info: c(0x5C78E2),
            },
            tech: TechnicalContentTokens {
                code_bg: c(0xFAFAFA),
                code_border: c(0xDFDFE0),
                code_inline: c(0x5C78E2),
                list_row_hover: c(0xDFDFE0),
                list_row_selected: c(0xCACACA),
                pane_drop_target: c(0x7E8087).opacity(0.5),
                scrollbar_thumb: c(0x383A41).opacity(0.30),
                scrollbar_thumb_hover: c(0xDFDFE0),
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
                scrollbar_thumb: c(0x808080),
                scrollbar_thumb_hover: c(0x5A5A5A),
            },
        }
    }
}
