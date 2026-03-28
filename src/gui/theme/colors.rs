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
        Self {
            bg: BackgroundTokens {
                app: c(0x0B0D10),
                surface: c(0x0F1318),
                panel: c(0x151A22),
                panel_muted: c(0x10151C),
                elevated: c(0x1A202B),
                overlay: c(0x090C11).opacity(0.96),
                selected: c(0x1E2D45),
                selected_inactive: c(0x1A2231),
                hover: c(0x1A2130),
                drag_target: c(0x16344F),
            },
            border: BorderTokens {
                default: c(0x2A3342),
                muted: c(0x222A37),
                strong: c(0x364256),
                focus: c(0x4B8DF8),
                selected: c(0x3B82F6),
            },
            text: TextTokens {
                primary: c(0xE7ECF4),
                secondary: c(0xC1CDDD),
                muted: c(0x8E9CB1),
                disabled: c(0x627086),
                accent: c(0x8EBBFF),
                inverse: c(0x0D121A),
            },
            accent: AccentTokens {
                default: c(0x4E8EF7),
                hover: c(0x5A97FA),
                active: c(0x3E7FEA),
                subtle: c(0x1A2B45),
            },
            status: StatusTokens {
                success: c(0x3DAF78),
                warning: c(0xD08A2F),
                error: c(0xC95A5A),
                info: c(0x3D8FD8),
            },
            tech: TechnicalContentTokens {
                code_bg: c(0x0E141C),
                code_border: c(0x293244),
                code_inline: c(0x8FB8FF),
                list_row_hover: c(0x1A2332),
                list_row_selected: c(0x1E2D45),
                pane_drop_target: c(0x193B5B),
                scrollbar_thumb: c(0x394457),
                scrollbar_thumb_hover: c(0x4A576F),
            },
        }
    }

    pub fn light() -> Self {
        Self {
            bg: BackgroundTokens {
                app: c(0xF3F5F8),
                surface: c(0xFFFFFF),
                panel: c(0xF8FAFD),
                panel_muted: c(0xF0F3F7),
                elevated: c(0xFFFFFF),
                overlay: c(0xF8FAFE).opacity(0.97),
                selected: c(0xDCEAFF),
                selected_inactive: c(0xE7EDF7),
                hover: c(0xEAF0FA),
                drag_target: c(0xCFE4FF),
            },
            border: BorderTokens {
                default: c(0xD0D8E4),
                muted: c(0xDEE4EE),
                strong: c(0xBCC8D8),
                focus: c(0x2B6ED8),
                selected: c(0x3E7DE0),
            },
            text: TextTokens {
                primary: c(0x111723),
                secondary: c(0x2F3C4F),
                muted: c(0x5D6B80),
                disabled: c(0x8C97A8),
                accent: c(0x235EBA),
                inverse: c(0xF7F9FD),
            },
            accent: AccentTokens {
                default: c(0x356FCC),
                hover: c(0x2C63BC),
                active: c(0x2756A5),
                subtle: c(0xE2EBFA),
            },
            status: StatusTokens {
                success: c(0x248255),
                warning: c(0xA9671D),
                error: c(0xAB4242),
                info: c(0x2E73C4),
            },
            tech: TechnicalContentTokens {
                code_bg: c(0xF3F6FB),
                code_border: c(0xD3DDEC),
                code_inline: c(0x2E63BA),
                list_row_hover: c(0xEBF1FB),
                list_row_selected: c(0xDCEAFF),
                pane_drop_target: c(0xCFE4FF),
                scrollbar_thumb: c(0xC0CAD9),
                scrollbar_thumb_hover: c(0xAEBBD0),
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
