use gpui::{Context, IntoElement, Window, div, prelude::*, px};

use super::tree_types::format_zoom_percent;
use crate::gui::messages::AppMessage;
use crate::gui::{GpuiRoot, i18n};

impl GpuiRoot {
    pub(crate) fn render_tree_controls(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let fullscreen = window.is_fullscreen();
        let zoom_percent = format_zoom_percent(self.tree.zoom);
        let layout_mode = self.tree.layout_mode;

        div()
            .absolute()
            .top(px(12.0))
            .right(px(12.0))
            .p_2()
            .border_1()
            .border_color(theme.tokens.colors.border.default)
            .bg(theme.tokens.colors.bg.app)
            .shadow_sm()
            .opacity(0.18)
            .hover(|h| h.opacity(1.0))
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .flex()
                    .gap_1()
                    .items_center()
                    .child(
                        div()
                            .id("zoom_out")
                            .px_2()
                            .py_1()
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .bg(theme.tokens.colors.bg.panel)
                            .cursor_pointer()
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .text_sm()
                            .child("-")
                            .on_click(cx.listener(Self::on_zoom_out)),
                    )
                    .child(
                        div()
                            .id("zoom_in")
                            .px_2()
                            .py_1()
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .bg(theme.tokens.colors.bg.panel)
                            .cursor_pointer()
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .text_sm()
                            .child("+")
                            .on_click(cx.listener(Self::on_zoom_in)),
                    )
                    .child(
                        div()
                            .id("zoom_reset")
                            .px_2()
                            .py_1()
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .bg(theme.tokens.colors.bg.panel)
                            .cursor_pointer()
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .text_xs()
                            .child(zoom_percent)
                            .on_click(cx.listener(Self::on_zoom_reset)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_1()
                    .items_center()
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(t.tree_layout_label),
                    )
                    .child(
                        div()
                            .id("tree_layout_standard")
                            .px_2()
                            .py_1()
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .when(
                                layout_mode == crate::gui::views::tree::TreeLayoutMode::Standard,
                                |this| this.bg(theme.tokens.colors.bg.selected),
                            )
                            .when(
                                layout_mode != crate::gui::views::tree::TreeLayoutMode::Standard,
                                |this| this.bg(theme.tokens.colors.bg.panel),
                            )
                            .cursor_pointer()
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .text_xs()
                            .child(t.tree_layout_standard)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.handle_message(
                                    AppMessage::SetTreeLayoutMode(
                                        crate::gui::views::tree::TreeLayoutMode::Standard,
                                    ),
                                    cx,
                                );
                            })),
                    )
                    .child(
                        div()
                            .id("tree_layout_fan")
                            .px_2()
                            .py_1()
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .when(
                                layout_mode == crate::gui::views::tree::TreeLayoutMode::Fan,
                                |this| this.bg(theme.tokens.colors.bg.selected),
                            )
                            .when(
                                layout_mode != crate::gui::views::tree::TreeLayoutMode::Fan,
                                |this| this.bg(theme.tokens.colors.bg.panel),
                            )
                            .cursor_pointer()
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .text_xs()
                            .child(t.tree_layout_fan)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.handle_message(
                                    AppMessage::SetTreeLayoutMode(
                                        crate::gui::views::tree::TreeLayoutMode::Fan,
                                    ),
                                    cx,
                                );
                            })),
                    )
            )
            .child(
                div()
                    .flex()
                    .gap_1()
                    .items_center()
                    .child(
                        div()
                            .id("toggle_hand")
                            .px_2()
                            .py_1()
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .when(self.tree.hand_tool_enabled, |this| {
                                this.bg(theme.tokens.colors.bg.selected)
                            })
                            .when(!self.tree.hand_tool_enabled, |this| {
                                this.bg(theme.tokens.colors.bg.panel)
                            })
                            .cursor_pointer()
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .text_xs()
                            .child(t.tree_hand_tool)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.tree.hand_tool_enabled = !this.tree.hand_tool_enabled;
                                if !this.tree.hand_tool_enabled {
                                    this.tree.dragging = false;
                                    this.tree.drag_button = None;
                                    this.tree.drag_start_cursor = None;
                                }
                                cx.notify();
                            })),
                    )
                    .when(
                        layout_mode == crate::gui::views::tree::TreeLayoutMode::Standard,
                        |this| {
                            this.child(
                                div()
                                    .id("toggle_curved_edges")
                                    .px_2()
                                    .py_1()
                                    .border_1()
                                    .border_color(theme.tokens.colors.border.default)
                                    .when(self.tree.curved_edges, |this| {
                                        this.bg(theme.tokens.colors.bg.selected)
                                    })
                                    .when(!self.tree.curved_edges, |this| {
                                        this.bg(theme.tokens.colors.bg.panel)
                                    })
                                    .cursor_pointer()
                                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                    .text_xs()
                                    .child(if self.tree.curved_edges {
                                        t.tree_curves
                                    } else {
                                        t.tree_straight
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.tree.curved_edges = !this.tree.curved_edges;
                                        cx.notify();
                                    })),
                            )
                        },
                    )
                    .child(
                        div()
                            .id("toggle_fullscreen")
                            .px_2()
                            .py_1()
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .bg(theme.tokens.colors.bg.panel)
                            .cursor_pointer()
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .text_xs()
                            .child(if fullscreen {
                                t.fullscreen_exit
                            } else {
                                t.fullscreen_enter
                            })
                            .on_click(cx.listener(|_, _, window, cx| {
                                window.toggle_fullscreen();
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_1()
                    .items_center()
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(format!(
                                "{} {}",
                                t.tree_anc_prefix, self.tree.pedigree_depth
                            )),
                    )
                    .child(
                        div()
                            .id("pedigree_plus")
                            .px_2()
                            .py_1()
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .bg(theme.tokens.colors.bg.panel)
                            .cursor_pointer()
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .text_xs()
                            .child(t.tree_add_anc)
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.tree.pedigree_depth < 10 {
                                    this.tree.pedigree_depth += 1;
                                    let root = this.explorer.root_person_id.clone();
                                    if !root.is_empty() {
                                        this.load_tree_for_root_async(root, false, cx);
                                    }
                                }
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_1()
                    .items_center()
                    .child(
                        div()
                            .id("print_tree")
                            .px_2()
                            .py_1()
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .bg(theme.tokens.colors.bg.panel)
                            .cursor_pointer()
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .text_xs()
                            .child(t.print)
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Err(err) = this.print_tree() {
                                    this.set_error(format!("print tree: {err:#}"));
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .id("save_svg")
                            .px_2()
                            .py_1()
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .bg(theme.tokens.colors.bg.panel)
                            .cursor_pointer()
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .text_xs()
                            .child(t.tree_save_svg)
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Err(err) = this.export_svg() {
                                    this.set_error(format!("exportar svg: {err:#}"));
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .id("save_pdf")
                            .px_2()
                            .py_1()
                            .border_1()
                            .border_color(theme.tokens.colors.border.default)
                            .bg(theme.tokens.colors.bg.panel)
                            .cursor_pointer()
                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                            .text_xs()
                            .child(t.tree_save_pdf)
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let Err(err) = this.export_pdf() {
                                    this.set_error(format!("exportar pdf: {err:#}"));
                                }
                                cx.notify();
                            })),
                    ),
            )
            // Path highlight indicator
            .when(!self.tree.highlighted_path_ids.is_empty(), |d| {
                let count = self.tree.highlighted_path_ids.len();
                d.child(
                    div()
                        .flex()
                        .gap_1()
                        .items_center()
                        .child(
                            div()
                                .text_size(px(9.0))
                                .text_color(gpui::Hsla::from(gpui::rgb(0xF0C040)))
                                .child(format!("● {count} {}", t.tree_on_path)),
                        )
                        .child(
                            div()
                                .id("clear_path_highlight")
                                .px_2()
                                .py_1()
                                .border_1()
                                .border_color(theme.tokens.colors.border.default)
                                .bg(theme.tokens.colors.bg.panel)
                                .cursor_pointer()
                                .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                .text_xs()
                                .child(t.tree_clear)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.tree.highlighted_path_ids.clear();
                                    cx.notify();
                                })),
                        ),
                )
            })
            .into_any_element()
    }
}
