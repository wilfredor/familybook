use gpui::{BoxShadow, Hsla, Pixels, Styled, point, px};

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
    let mut panel = this
        .bg(theme.tokens.colors.bg.panel)
        .border_1()
        .border_color(theme.tokens.colors.border.default)
        .rounded(px(theme.tokens.density.radius.md));

    if theme.mode == ThemeMode::Win95 {
        panel = panel
            .rounded(px(0.0))
            .bg(theme.tokens.colors.bevel.face)
            .border_1()
            .border_color(theme.tokens.colors.bevel.face)
            .shadow(w95_raised_shadows(&theme.tokens.colors.bevel));
    }
    panel
}

pub fn apply_panel_muted<T: Styled>(this: T, theme: &AppTheme) -> T {
    let mut panel = this
        .bg(theme.tokens.colors.bg.panel_muted)
        .border_1()
        .border_color(theme.tokens.colors.border.muted)
        .rounded(px(theme.tokens.density.radius.md));

    if theme.mode == ThemeMode::Win95 {
        panel = panel
            .rounded(px(0.0))
            .bg(theme.tokens.colors.bevel.face)
            .border_1()
            .border_color(theme.tokens.colors.bevel.face)
            .shadow(w95_sunken_shadows(&theme.tokens.colors.bevel));
    }
    panel
}

pub fn apply_panel_elevated<T: Styled>(this: T, theme: &AppTheme) -> T {
    let mut panel = this
        .bg(theme.tokens.colors.bg.elevated)
        .border_1()
        .border_color(theme.tokens.colors.border.strong)
        .rounded(px(theme.tokens.density.radius.md));

    if theme.mode == ThemeMode::Win95 {
        panel = panel
            .rounded(px(0.0))
            .bg(theme.tokens.colors.bevel.face)
            .border_1()
            .border_color(theme.tokens.colors.bevel.face)
            .shadow(w95_raised_shadows(&theme.tokens.colors.bevel));
    }
    panel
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
}

/// Build the 4 box-shadows that simulate a W95 RAISED (outset) bevel.
/// Two outer shadows (offset ±2) give the white/black outermost edge;
/// two inner shadows (offset ±1) give the light/dark inner edge.
pub fn w95_raised_shadows(bevel: &super::colors::BevelTokens) -> Vec<BoxShadow> {
    w95_bevel_shadows(
        bevel.light_highlight,
        bevel.dark_shadow,
        bevel.white,
        bevel.black,
    )
}

/// Build the 4 box-shadows that simulate a W95 SUNKEN (inset) bevel.
pub fn w95_sunken_shadows(bevel: &super::colors::BevelTokens) -> Vec<BoxShadow> {
    w95_bevel_shadows(
        bevel.dark_shadow,
        bevel.light_highlight,
        bevel.black,
        bevel.white,
    )
}

fn w95_bevel_shadows(
    tl_inner: Hsla,
    br_inner: Hsla,
    tl_outer: Hsla,
    br_outer: Hsla,
) -> Vec<BoxShadow> {
    fn sh(color: Hsla, dx: f32, dy: f32) -> BoxShadow {
        BoxShadow {
            color,
            offset: point(px(dx), px(dy)),
            blur_radius: px(0.0),
            spread_radius: px(0.0),
        }
    }
    // inner ±1 rendered on top of outer ±2 (list order = front to back)
    vec![
        sh(tl_inner, -1.0, -1.0), // top-left inner
        sh(br_inner,  1.0,  1.0), // bottom-right inner
        sh(tl_outer, -2.0, -2.0), // top-left outer
        sh(br_outer,  2.0,  2.0), // bottom-right outer
    ]
}

pub fn apply_raised_bevel<T: Styled>(this: T, theme: &AppTheme) -> T {
    if theme.mode == ThemeMode::Win95 {
        this.border_1()
            .border_color(theme.tokens.colors.bevel.face)
            .shadow(w95_raised_shadows(&theme.tokens.colors.bevel))
    } else {
        this
    }
}

pub fn apply_sunken_bevel<T: Styled>(this: T, theme: &AppTheme) -> T {
    if theme.mode == ThemeMode::Win95 {
        this.border_1()
            .border_color(theme.tokens.colors.bevel.dark_shadow)
            .shadow(w95_sunken_shadows(&theme.tokens.colors.bevel))
    } else {
        this
    }
}
