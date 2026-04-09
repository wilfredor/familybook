use gpui::{BoxShadow, Div, Hsla, IntoElement, Pixels, Styled, div, point, px, prelude::*};

use super::tokens::{DesignTokens, ThemeMode};

#[derive(Debug, Clone)]
pub struct AppTheme {
    pub mode: ThemeMode,
    pub tokens: DesignTokens,
    /// Cuando es true, se eliminan sombras con blur y fondos semitransparentes
    /// para mejorar el rendimiento en hardware antiguo con GPU integrada.
    pub reduce_effects: bool,
}

impl gpui::Global for AppTheme {}

impl AppTheme {
    pub fn new(mode: ThemeMode) -> Self {
        Self {
            mode,
            tokens: DesignTokens::new(mode),
            reduce_effects: false,
        }
    }

    pub fn set_mode(&mut self, mode: ThemeMode) {
        self.mode = mode;
        self.tokens = DesignTokens::new(self.mode);
    }

    pub fn toggle_mode(&mut self) {
        self.set_mode(self.mode.next());
    }

    /// Aplica shadow_sm solo si reduce_effects=false.
    pub fn apply_shadow_sm<T: Styled>(&self, el: T) -> T {
        if self.reduce_effects { el } else { el.shadow_sm() }
    }

    /// Aplica shadow_md solo si reduce_effects=false.
    pub fn apply_shadow_md<T: Styled>(&self, el: T) -> T {
        if self.reduce_effects { el } else { el.shadow_md() }
    }

    /// Aplica shadow_lg solo si reduce_effects=false.
    pub fn apply_shadow_lg<T: Styled>(&self, el: T) -> T {
        if self.reduce_effects { el } else { el.shadow_lg() }
    }

    /// Devuelve el color con opacidad dada, o sólido si reduce_effects=true.
    pub fn color_alpha(&self, color: Hsla, alpha: f32) -> Hsla {
        if self.reduce_effects { color } else { color.opacity(alpha) }
    }

    pub fn px_space(&self, value: f32) -> Pixels {
        px(value)
    }

    pub fn control_xs(&self) -> Pixels {
        px(self.tokens.density.control_height.xs)
    }

    /// Returns 0px radius in Win95 mode, otherwise the given radius.
    /// Use for all panels, cards, buttons, inputs — anything that should be square in Win95.
    pub fn corner(&self, r: f32) -> Pixels {
        if self.mode == ThemeMode::Win95 { px(0.0) } else { px(r) }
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
        .rounded(theme.corner(theme.tokens.density.radius.md));

    if theme.mode == ThemeMode::Win95 {
        panel = apply_raised_bevel_w95(panel, &theme.tokens.colors.bevel)
            .rounded(px(0.0))
            .bg(theme.tokens.colors.bevel.face);
    }
    panel
}

pub fn apply_panel_muted<T: Styled>(this: T, theme: &AppTheme) -> T {
    let mut panel = this
        .bg(theme.tokens.colors.bg.panel_muted)
        .border_1()
        .border_color(theme.tokens.colors.border.muted)
        .rounded(theme.corner(theme.tokens.density.radius.md));

    if theme.mode == ThemeMode::Win95 {
        panel = apply_sunken_bevel_w95(panel, &theme.tokens.colors.bevel)
            .rounded(px(0.0))
            .bg(theme.tokens.colors.bevel.face);
    }
    panel
}

pub fn apply_panel_elevated<T: Styled>(this: T, theme: &AppTheme) -> T {
    let mut panel = this
        .bg(theme.tokens.colors.bg.elevated)
        .border_1()
        .border_color(theme.tokens.colors.border.strong)
        .rounded(theme.corner(theme.tokens.density.radius.md));

    if theme.mode == ThemeMode::Win95 {
        panel = apply_raised_bevel_w95(panel, &theme.tokens.colors.bevel)
            .rounded(px(0.0))
            .bg(theme.tokens.colors.bevel.face);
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
/// The 4th layer (outermost) is supplemented by `border_color` on the parent div
/// when using `apply_raised_bevel_w95`. Shadow offsets (-1,-1)/(1,1)/(-2,-2)/(2,2)
/// produce a correct 2px two-tone bevel effect.
pub fn w95_raised_shadows(bevel: &super::colors::BevelTokens) -> Vec<BoxShadow> {
    w95_bevel_shadows(
        bevel.light_highlight,
        bevel.dark_shadow,
        bevel.white,
        bevel.black,
    )
}

/// Build the 4 box-shadows that simulate a W95 SUNKEN (inset) bevel.
/// The 4th layer (outermost) is supplemented by `border_color` on the parent div
/// when using `apply_sunken_bevel_w95`. Shadow offsets produce a correct 2px bevel effect.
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
    // Matches CSS spec shadow-outer-1 / shadow-inner-*:
    //   inner layer: ±2px  (spec: inset 2px)
    //   outer layer: ±4px  (spec: inset 4px)
    vec![
        sh(tl_inner, -1.0, -1.0), // top-left inner (1px)
        sh(br_inner,  1.0,  1.0), // bottom-right inner (1px)
        sh(tl_outer, -2.0, -2.0), // top-left outer (2px)
        sh(br_outer,  2.0,  2.0), // bottom-right outer (2px)
    ]
}

pub fn apply_raised_bevel<T: Styled>(this: T, theme: &AppTheme) -> T {
    if theme.mode == ThemeMode::Win95 {
        apply_raised_bevel_w95(this, &theme.tokens.colors.bevel)
    } else {
        this
    }
}

/// Etched shadows for group boxes and dividers (engraved groove).
pub fn w95_etched_shadows(bevel: &super::colors::BevelTokens) -> Vec<BoxShadow> {
    fn sh(color: Hsla, dx: f32, dy: f32) -> BoxShadow {
        BoxShadow {
            color,
            offset: point(px(dx), px(dy)),
            blur_radius: px(0.0),
            spread_radius: px(0.0),
        }
    }
    vec![
        sh(bevel.dark_shadow, -1.0, -1.0),
        sh(bevel.white,        1.0,  1.0),
    ]
}

/// Apply a simplified Win95 RAISED bevel using a solid border — for panels and misc elements.
/// For proper 3D buttons, use `w95_raised_bevel_wrap` instead.
pub fn apply_raised_bevel_w95<T: Styled>(this: T, bevel: &super::colors::BevelTokens) -> T {
    this.border_2()
        .border_color(bevel.dark_shadow)
        .rounded(px(0.0))
}

/// Apply a simplified Win95 SUNKEN bevel using a solid border — for panels and misc elements.
/// For proper 3D inputs/controls, use `w95_sunken_bevel_wrap` instead.
pub fn apply_sunken_bevel_w95<T: Styled>(this: T, bevel: &super::colors::BevelTokens) -> T {
    this.border_2()
        .border_color(bevel.dark_shadow)
        .rounded(px(0.0))
}

/// Win95 RAISED bevel via nested divs — correct 3D effect without inset shadows.
/// top=light_highlight, left=light_highlight, bottom=dark_shadow, right=dark_shadow.
/// Win95 RAISED bevel via 4 nested divs.
/// Outside-in: black(1px) → white(1px) → dark_shadow(1px) → light_highlight(1px) → face interior.
/// Visible border: top-left = white+light (highlight), bottom-right = black+dark (shadow).
pub fn w95_raised_bevel_wrap(content: impl IntoElement, bevel: &super::colors::BevelTokens) -> Div {
    div()
        .bg(bevel.black)
        .rounded(px(0.0))
        .flex()
        .flex_col()
        .child(
            div()
                .bg(bevel.white)
                .rounded(px(0.0))
                .flex()
                .flex_col()
                .flex_grow()
                .mr(px(1.0))
                .mb(px(1.0))
                .child(
                    div()
                        .bg(bevel.dark_shadow)
                        .rounded(px(0.0))
                        .flex()
                        .flex_col()
                        .flex_grow()
                        .mt(px(1.0))
                        .ml(px(1.0))
                        .child(
                            div()
                                .bg(bevel.light_highlight)
                                .rounded(px(0.0))
                                .flex()
                                .flex_col()
                                .flex_grow()
                                .mr(px(1.0))
                                .mb(px(1.0))
                                .child(
                                    div()
                                        .bg(bevel.face)
                                        .rounded(px(0.0))
                                        .flex()
                                        .flex_col()
                                        .flex_grow()
                                        .mt(px(1.0))
                                        .ml(px(1.0))
                                        .child(content),
                                ),
                        ),
                ),
        )
}

/// Win95 SUNKEN bevel via 4 nested divs.
/// Outside-in: black(1px) → dark_shadow(1px) → light_highlight(1px) → white(1px) → window interior.
/// Visible border: top-left = black+dark (shadow), bottom-right = light+white (highlight).
pub fn w95_sunken_bevel_wrap(content: impl IntoElement, bevel: &super::colors::BevelTokens) -> Div {
    div()
        .bg(bevel.white)
        .rounded(px(0.0))
        .flex()
        .flex_col()
        .child(
            div()
                .bg(bevel.black)
                .rounded(px(0.0))
                .flex()
                .flex_col()
                .flex_grow()
                .mr(px(1.0))
                .mb(px(1.0))
                .child(
                    div()
                        .bg(bevel.light_highlight)
                        .rounded(px(0.0))
                        .flex()
                        .flex_col()
                        .flex_grow()
                        .mt(px(1.0))
                        .ml(px(1.0))
                        .child(
                            div()
                                .bg(bevel.dark_shadow)
                                .rounded(px(0.0))
                                .flex()
                                .flex_col()
                                .flex_grow()
                                .mr(px(1.0))
                                .mb(px(1.0))
                                .child(
                                    div()
                                        .bg(bevel.white)
                                        .rounded(px(0.0))
                                        .flex()
                                        .flex_col()
                                        .flex_grow()
                                        .mt(px(1.0))
                                        .ml(px(1.0))
                                        .child(content),
                                ),
                        ),
                ),
        )
}

/// Win95 PRESSED bevel via 4 nested divs — for pressed/active buttons.
/// Same as sunken but with `face` interior instead of white.
pub fn w95_pressed_bevel_wrap(content: impl IntoElement, bevel: &super::colors::BevelTokens) -> Div {
    div()
        .bg(bevel.white)
        .rounded(px(0.0))
        .flex()
        .flex_col()
        .child(
            div()
                .bg(bevel.black)
                .rounded(px(0.0))
                .flex()
                .flex_col()
                .flex_grow()
                .mr(px(1.0))
                .mb(px(1.0))
                .child(
                    div()
                        .bg(bevel.light_highlight)
                        .rounded(px(0.0))
                        .flex()
                        .flex_col()
                        .flex_grow()
                        .mt(px(1.0))
                        .ml(px(1.0))
                        .child(
                            div()
                                .bg(bevel.dark_shadow)
                                .rounded(px(0.0))
                                .flex()
                                .flex_col()
                                .flex_grow()
                                .mr(px(1.0))
                                .mb(px(1.0))
                                .child(
                                    div()
                                        .bg(bevel.face)
                                        .rounded(px(0.0))
                                        .flex()
                                        .flex_col()
                                        .flex_grow()
                                        .mt(px(1.0))
                                        .ml(px(1.0))
                                        .child(content),
                                ),
                        ),
                ),
        )
}

/// Apply Win95 focus rectangle: solid black 1px border.
/// (Win95 uses a dotted black rect for focus; GPUI can only do solid border)
pub fn apply_win95_focus_rect<T: Styled>(this: T) -> T {
    this.border_1().border_color(gpui::rgb(0x000000))
}

/// Apply Win95 disabled text style: gray text, NO opacity change.
/// Win95 never uses opacity for disabled controls — only text color changes.
pub fn apply_win95_disabled_text<T: Styled>(this: T, bevel: &super::colors::BevelTokens) -> T {
    this.text_color(bevel.dark_shadow)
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
