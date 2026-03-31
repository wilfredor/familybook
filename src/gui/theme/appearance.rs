use gpui::{Pixels, Styled, px};

use super::tokens::{DesignTokens, ThemeMode};

#[derive(Debug, Clone)]
pub struct AppTheme {
    pub mode: ThemeMode,
    pub tokens: DesignTokens,
}

impl gpui::Global for AppTheme {}

impl AppTheme {
    pub fn new(mode: ThemeMode) -> Self {
        Self {
            mode,
            tokens: DesignTokens::new(mode),
        }
    }

    pub fn set_mode(&mut self, mode: ThemeMode) {
        self.mode = mode;
        self.tokens = DesignTokens::new(self.mode);
    }

    pub fn toggle_mode(&mut self) {
        self.set_mode(self.mode.next());
    }

    pub fn px_space(&self, value: f32) -> Pixels {
        px(value)
    }

    pub fn control_xs(&self) -> Pixels {
        px(self.tokens.density.control_height.xs)
    }

    pub fn control_sm(&self) -> Pixels {
        px(self.tokens.density.control_height.sm)
    }

    pub fn control_md(&self) -> Pixels {
        px(self.tokens.density.control_height.md)
    }

    pub fn text_xs(&self) -> Pixels {
        px(self.tokens.typography.size.xs)
    }

    pub fn text_sm(&self) -> Pixels {
        px(self.tokens.typography.size.sm)
    }

    pub fn text_md(&self) -> Pixels {
        px(self.tokens.typography.size.md)
    }

    pub fn text_lg(&self) -> Pixels {
        px(self.tokens.typography.size.lg)
    }

    pub fn line_height_tight(&self) -> Pixels {
        px(self.tokens.typography.line_height.tight)
    }

    pub fn line_height_normal(&self) -> Pixels {
        px(self.tokens.typography.line_height.normal)
    }
}

pub fn apply_panel_default<T: Styled>(this: T, theme: &AppTheme) -> T {
    this.bg(theme.tokens.colors.bg.panel)
        .border_1()
        .border_color(theme.tokens.colors.border.default)
        .rounded(px(theme.tokens.density.radius.md))
}

pub fn apply_panel_muted<T: Styled>(this: T, theme: &AppTheme) -> T {
    this.bg(theme.tokens.colors.bg.panel_muted)
        .border_1()
        .border_color(theme.tokens.colors.border.muted)
        .rounded(px(theme.tokens.density.radius.md))
}

pub fn apply_panel_elevated<T: Styled>(this: T, theme: &AppTheme) -> T {
    this.bg(theme.tokens.colors.bg.elevated)
        .border_1()
        .border_color(theme.tokens.colors.border.strong)
        .rounded(px(theme.tokens.density.radius.md))
}

pub fn apply_text_secondary<T: Styled>(this: T, theme: &AppTheme) -> T {
    this.text_color(theme.tokens.colors.text.secondary)
        .text_size(theme.text_sm())
}

pub fn apply_text_muted<T: Styled>(this: T, theme: &AppTheme) -> T {
    this.text_color(theme.tokens.colors.text.muted)
        .text_size(theme.text_sm())
}

pub fn apply_code_text<T: Styled>(this: T, theme: &AppTheme) -> T {
    this.font_family(theme.tokens.typography.family.mono)
        .text_color(theme.tokens.colors.tech.code_inline)
        .text_size(theme.text_sm())
}

pub fn apply_control_focus_ring<T: Styled>(this: T, theme: &AppTheme) -> T {
    this.border_color(theme.tokens.colors.border.focus)
        .bg(theme.tokens.colors.bg.selected)
}
