use gpui::{Context, IntoElement, Window, div, prelude::*, px};

use super::tree_types::format_zoom_percent;
use crate::gui::messages::TreeMsg;
use crate::gui::ui::buttons::{ButtonVariant, ControlSize, IconButtonVariant, button, icon_button};
use crate::gui::{GpuiRoot, i18n};

// Thin vertical rule between toolbar sections.
fn toolbar_sep(theme: &crate::gui::theme::AppTheme) -> impl IntoElement {
    div()
        .w(px(1.0))
        .h(px(18.0))
        .bg(theme.tokens.colors.border.default)
        .mx(px(2.0))
}

impl GpuiRoot {
    pub(crate) fn render_tree_controls(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let theme = &self.theme;
        let reduce_fx = theme.reduce_effects;
        let t = i18n::t(self.lang);
        let fullscreen = window.is_fullscreen();
        let zoom_label = format_zoom_percent(self.tree.zoom);
        let layout_mode = self.tree.layout_mode;
        let fan_chart_style = self.tree.fan_chart_style;
        let layout_combo_open = self.tree.layout_combo_open;
        let curved_edges = self.tree.curved_edges;
        let depth = self.tree.pedigree_depth;

        use crate::gui::views::tree::FanChartStyle;
        use crate::gui::views::tree::TreeLayoutMode;

        let is_standard = layout_mode == TreeLayoutMode::Standard;
        let is_fan = layout_mode == TreeLayoutMode::Fan;

        let layout_label: &'static str = match layout_mode {
            TreeLayoutMode::Standard => t.tree_layout_standard,
            TreeLayoutMode::Fan => t.tree_layout_fan,
            TreeLayoutMode::Symbols => t.tree_layout_symbols,
            TreeLayoutMode::Landscape => t.tree_layout_landscape,
            TreeLayoutMode::Descendants => t.tree_layout_descendants,
        };

        // ── Layout dropdown (opens upward) ───────────────────────────────────
        let dropdown = if layout_combo_open {
            let xs = theme.tokens.density.control_height.xs;
            // Position above the layout button; each option is xs tall + 2px py.
            let option_h = xs + 4.0;
            let num_opts = 5_f32;
            let _panel_h = option_h * num_opts + 8.0;
            Some(
                div()
                    .absolute()
                    .top(px(xs + 4.0))
                    .left(px(0.0))
                    .min_w(px(110.0))
                    .bg(theme.tokens.colors.bg.elevated)
                    .border_1()
                    .border_color(theme.tokens.colors.border.default)
                    .when(!reduce_fx, |d| d.shadow_md())
                    .rounded(theme.corner(theme.tokens.density.radius.md))
                    .flex()
                    .flex_col()
                    .py(px(4.0))
                    .child(layout_option(
                        theme,
                        t.tree_layout_standard,
                        layout_mode == TreeLayoutMode::Standard,
                        cx.listener(|this, _, _, cx| {
                            this.handle_message(
                                TreeMsg::SetTreeLayoutMode(TreeLayoutMode::Standard),
                                cx,
                            );
                            this.tree.layout_combo_open = false;
                            cx.notify();
                        }),
                        0,
                    ))
                    .child(layout_option(
                        theme,
                        t.tree_layout_fan,
                        layout_mode == TreeLayoutMode::Fan,
                        cx.listener(|this, _, _, cx| {
                            this.handle_message(
                                TreeMsg::SetTreeLayoutMode(TreeLayoutMode::Fan),
                                cx,
                            );
                            this.tree.layout_combo_open = false;
                            cx.notify();
                        }),
                        1,
                    ))
                    .child(layout_option(
                        theme,
                        t.tree_layout_symbols,
                        layout_mode == TreeLayoutMode::Symbols,
                        cx.listener(|this, _, _, cx| {
                            this.handle_message(
                                TreeMsg::SetTreeLayoutMode(TreeLayoutMode::Symbols),
                                cx,
                            );
                            this.tree.layout_combo_open = false;
                            cx.notify();
                        }),
                        2,
                    ))
                    .child(layout_option(
                        theme,
                        t.tree_layout_landscape,
                        layout_mode == TreeLayoutMode::Landscape,
                        cx.listener(|this, _, _, cx| {
                            this.handle_message(
                                TreeMsg::SetTreeLayoutMode(TreeLayoutMode::Landscape),
                                cx,
                            );
                            this.tree.layout_combo_open = false;
                            cx.notify();
                        }),
                        3,
                    ))
                    .child(layout_option(
                        theme,
                        t.tree_layout_descendants,
                        layout_mode == TreeLayoutMode::Descendants,
                        cx.listener(|this, _, _, cx| {
                            this.handle_message(
                                TreeMsg::SetTreeLayoutMode(TreeLayoutMode::Descendants),
                                cx,
                            );
                            this.tree.layout_combo_open = false;
                            cx.notify();
                        }),
                        4,
                    )),
            )
        } else {
            None
        };

        // ── Path highlight pill (shown above toolbar when path is active) ─────
        let path_pill = if !self.tree.highlighted_path_ids.is_empty() {
            let count = self.tree.highlighted_path_ids.len();
            Some(
                div()
                    .absolute()
                    .top(px(52.0))
                    .right(px(12.0))
                    .px_2()
                    .py(px(3.0))
                    .bg(theme.tokens.colors.bg.app)
                    .border_1()
                    .border_color(theme.tokens.colors.border.default)
                    .rounded(theme.corner(theme.tokens.density.radius.md))
                    .when(!reduce_fx, |d| d.shadow_sm())
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_size(px(10.0))
                            .text_color(gpui::Hsla::from(gpui::rgb(0xF0C040)))
                            .child(format!("● {count} {}", t.tree_on_path)),
                    )
                    .child(
                        button(
                            theme,
                            t.tree_clear,
                            ButtonVariant::Subtle,
                            ControlSize::Xs,
                            false,
                        )
                        .id("clear_path_highlight")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.tree.highlighted_path_ids.clear();
                            cx.notify();
                        })),
                    ),
            )
        } else {
            None
        };

        // ── Main toolbar ─────────────────────────────────────────────────────
        let toolbar = div()
            .absolute()
            .top(px(12.0))
            .right(px(12.0))
            .flex()
            .flex_row()
            .items_center()
            .gap(px(1.0))
            .px(px(6.0))
            .py(px(4.0))
            .bg(theme.tokens.colors.bg.app)
            .border_1()
            .border_color(theme.tokens.colors.border.default)
            .rounded(theme.corner(theme.tokens.density.radius.md))
            .when(!reduce_fx, |d| d.shadow_sm())
            .opacity(0.6)
            .hover(|h| h.opacity(1.0))
            // ── Zoom ─────────────────────────────────────────────────────────
            .child(
                icon_button(
                    theme,
                    "−",
                    IconButtonVariant::Toolbar,
                    ControlSize::Sm,
                    false,
                    false,
                )
                .id("zoom_out")
                .on_click(cx.listener(Self::on_zoom_out)),
            )
            .child(
                button(
                    theme,
                    zoom_label,
                    ButtonVariant::Ghost,
                    ControlSize::Sm,
                    false,
                )
                .id("zoom_reset")
                .on_click(cx.listener(Self::on_zoom_reset)),
            )
            .child(
                icon_button(
                    theme,
                    "+",
                    IconButtonVariant::Toolbar,
                    ControlSize::Sm,
                    false,
                    false,
                )
                .id("zoom_in")
                .on_click(cx.listener(Self::on_zoom_in)),
            )
            .child(
                button(
                    theme,
                    t.tree_center_root,
                    ButtonVariant::Ghost,
                    ControlSize::Sm,
                    false,
                )
                .id("center_root")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.center_on_root(cx);
                })),
            )
            .when(is_standard, |row| {
                row.child(
                    button(
                        theme,
                        if curved_edges {
                            t.tree_curves
                        } else {
                            t.tree_straight
                        },
                        if curved_edges {
                            ButtonVariant::Primary
                        } else {
                            ButtonVariant::Secondary
                        },
                        ControlSize::Sm,
                        false,
                    )
                    .id("toggle_curved_edges")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.tree.curved_edges = !this.tree.curved_edges;
                        cx.notify();
                    })),
                )
            })
            // ── Layout selector ───────────────────────────────────────────────
            .child(toolbar_sep(theme))
            .child(
                div()
                    .relative()
                    .child(
                        button(
                            theme,
                            format!("{} ▾", layout_label),
                            ButtonVariant::Ghost,
                            ControlSize::Sm,
                            false,
                        )
                        .id("tree_layout_combo_trigger")
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.tree.layout_combo_open = !this.tree.layout_combo_open;
                            cx.notify();
                        })),
                    )
                    .children(dropdown),
            )
            // ── Fan chart style (Fan mode only) ───────────────────────────────
            .when(is_fan, |row| {
                row.child(toolbar_sep(theme))
                    .child(
                        button(
                            theme,
                            t.tree_fan_style_traditional,
                            if fan_chart_style == FanChartStyle::Traditional {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Ghost
                            },
                            ControlSize::Sm,
                            false,
                        )
                        .id("tree_fan_style_traditional")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.handle_message(
                                TreeMsg::SetTreeFanChartStyle(FanChartStyle::Traditional),
                                cx,
                            );
                        })),
                    )
                    .child(
                        button(
                            theme,
                            t.tree_fan_style_familysearch,
                            if fan_chart_style == FanChartStyle::FamilySearch {
                                ButtonVariant::Primary
                            } else {
                                ButtonVariant::Ghost
                            },
                            ControlSize::Sm,
                            false,
                        )
                        .id("tree_fan_style_familysearch")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.handle_message(
                                TreeMsg::SetTreeFanChartStyle(FanChartStyle::FamilySearch),
                                cx,
                            );
                        })),
                    )
            })
            // ── Ancestor depth ────────────────────────────────────────────────
            .child(toolbar_sep(theme))
            .child(
                icon_button(
                    theme,
                    "−",
                    IconButtonVariant::Toolbar,
                    ControlSize::Sm,
                    false,
                    false,
                )
                .id("pedigree_minus")
                .on_click(cx.listener(|this, _, _, cx| {
                    if this.tree.pedigree_depth > 1 {
                        this.tree.pedigree_depth -= 1;
                        let root = this.explorer.root_person_id.clone();
                        if !root.is_empty() {
                            if this.tree.layout_mode == TreeLayoutMode::Descendants {
                                this.load_descendants_async(cx);
                            } else {
                                this.load_tree_for_root_async_keep_pan(root, false, cx);
                            }
                        }
                    }
                    cx.notify();
                })),
            )
            .child(
                div()
                    .h(theme.control_sm())
                    .px(px(4.0))
                    .flex()
                    .items_center()
                    .text_size(theme.text_sm())
                    .text_color(theme.tokens.colors.text.muted)
                    .child(format!("{depth}")),
            )
            .child(
                icon_button(
                    theme,
                    "+",
                    IconButtonVariant::Toolbar,
                    ControlSize::Sm,
                    false,
                    false,
                )
                .id("pedigree_plus")
                .on_click(cx.listener(|this, _, _, cx| {
                    if this.tree.pedigree_depth < 10 {
                        this.tree.pedigree_depth += 1;
                        let root = this.explorer.root_person_id.clone();
                        if !root.is_empty() {
                            if this.tree.layout_mode == TreeLayoutMode::Descendants {
                                this.load_descendants_async(cx);
                            } else {
                                this.load_tree_for_root_async_keep_pan(root, false, cx);
                            }
                        }
                    }
                    cx.notify();
                })),
            )
            // ── Export ────────────────────────────────────────────────────────
            .child(toolbar_sep(theme))
            .child(
                button(theme, "SVG", ButtonVariant::Ghost, ControlSize::Sm, false)
                    .id("save_svg")
                    .on_click(cx.listener(|_this, _, _, cx| {
                        cx.spawn(
                            move |this: gpui::WeakEntity<crate::gui::GpuiRoot>,
                                  cx: &mut gpui::AsyncApp| {
                                let mut cx = cx.clone();
                                async move {
                                    let path = rfd::AsyncFileDialog::new()
                                        .set_file_name("familybook-tree.svg")
                                        .save_file()
                                        .await
                                        .map(|h| h.path().to_owned());
                                    let Some(path) = path else { return };
                                    let _ = this.update(&mut cx, |this, cx| {
                                        if let Err(err) = this.export_svg_to_path(&path) {
                                            this.set_error(format!("export svg: {err:#}"));
                                        }
                                        cx.notify();
                                    });
                                }
                            },
                        )
                        .detach();
                    })),
            )
            .child(
                button(theme, "PDF", ButtonVariant::Ghost, ControlSize::Sm, false)
                    .id("save_pdf")
                    .on_click(cx.listener(|_this, _, _, cx| {
                        cx.spawn(
                            move |this: gpui::WeakEntity<crate::gui::GpuiRoot>,
                                  cx: &mut gpui::AsyncApp| {
                                let mut cx = cx.clone();
                                async move {
                                    let path = rfd::AsyncFileDialog::new()
                                        .set_file_name("familybook-tree.pdf")
                                        .save_file()
                                        .await
                                        .map(|h| h.path().to_owned());
                                    let Some(path) = path else { return };
                                    let _ = this.update(&mut cx, |this, cx| {
                                        if let Err(err) = this.export_pdf_to_path(&path) {
                                            this.set_error(format!("export pdf: {err:#}"));
                                        }
                                        cx.notify();
                                    });
                                }
                            },
                        )
                        .detach();
                    })),
            )
            // ── Fullscreen ────────────────────────────────────────────────────
            .child(toolbar_sep(theme))
            .child(
                icon_button(
                    theme,
                    if fullscreen { "⊡" } else { "⛶" },
                    IconButtonVariant::Toolbar,
                    ControlSize::Sm,
                    false,
                    false,
                )
                .id("toggle_fullscreen")
                .on_click(cx.listener(|_, _, window, cx| {
                    window.toggle_fullscreen();
                    cx.notify();
                })),
            );

        div()
            .absolute()
            .top(px(0.0))
            .left(px(0.0))
            .size_full()
            .children(path_pill)
            .child(toolbar)
            .into_any_element()
    }
}

// Renders a single dropdown option row.
fn layout_option<F>(
    theme: &crate::gui::theme::AppTheme,
    label: &'static str,
    active: bool,
    handler: F,
    idx: usize,
) -> impl IntoElement
where
    F: Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
{
    let is_win95 = theme.mode == crate::gui::theme::ThemeMode::Win95;
    div()
        .id(("tree_layout_opt", idx))
        .px(px(10.0))
        .py(px(3.0))
        .rounded(theme.corner(theme.tokens.density.radius.sm))
        .text_size(gpui::px(11.0))
        .font_weight(if active {
            gpui::FontWeight::SEMIBOLD
        } else {
            gpui::FontWeight::NORMAL
        })
        .text_color(if active {
            theme.tokens.colors.text.primary
        } else {
            theme.tokens.colors.text.secondary
        })
        .bg(if active {
            theme.tokens.colors.bg.selected
        } else {
            theme.tokens.colors.bg.elevated
        })
        .cursor_pointer()
        .hover(|h| h.bg(theme.tokens.colors.bg.hover).text_color(theme.tokens.colors.text.primary))
        .child(label)
        .on_click(handler)
}
