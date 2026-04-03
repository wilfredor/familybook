use gpui::{Context, IntoElement, MouseButton, div, prelude::*, px};

use super::tree_types::{EdgeRole, GraphLayout, NodePoint, VisualNode};
use crate::gui::views::person_form::FormContext;
use crate::gui::{CARD_BOT_OFFSET, CARD_TOP_OFFSET, GpuiRoot, i18n};

impl GpuiRoot {
    /// Builds the ↑ (expand parents) and ↓ (expand children) overlay buttons for a node.
    /// Returns `(expand_up_element, expand_down_element)`.
    pub(crate) fn render_tree_node_expand_buttons(
        &self,
        node_idx: usize,
        node: &VisualNode,
        layout: &GraphLayout,
        center: NodePoint,
        pid: &str,
        cx: &mut Context<Self>,
    ) -> (Option<gpui::AnyElement>, Option<gpui::AnyElement>) {
        let theme = &self.theme;
        if self.tree.zoom < 0.52 {
            return (None, None);
        }

        // Round the provided scene center to integer pixels to avoid sub-pixel placement
        let sx = center.x.round();
        let sy = center.y.round();
        let zoom_scale = self.tree.zoom.max(0.01);
        let card_top_offset = CARD_TOP_OFFSET * zoom_scale;
        let card_bot_offset = CARD_BOT_OFFSET * zoom_scale;
        let button_size = (18.0 * zoom_scale).clamp(14.0, 34.0);
        let button_half = button_size * 0.5;
        let button_text = (10.0 * zoom_scale).clamp(8.0, 18.0);

        let node_has_parents = node.has_parents;
        let node_has_children = node.has_children;
        let node_y = node.center.y;
        let mut parents_in_layout = false;
        let mut children_in_layout = false;
        let mut non_root_parent_in_layout = false;
        for edge in &layout.edges {
            if !matches!(edge.role, EdgeRole::Parent | EdgeRole::Child) {
                continue;
            }
            let other_idx = if edge.from == node_idx {
                Some(edge.to)
            } else if edge.to == node_idx {
                Some(edge.from)
            } else {
                None
            };
            let Some(other_idx) = other_idx else {
                continue;
            };
            let Some(other_node) = layout.nodes.get(other_idx) else {
                continue;
            };
            if other_node.center.y < node_y - 0.1 {
                parents_in_layout = true;
                if other_node.person_id != self.explorer.root_person_id {
                    non_root_parent_in_layout = true;
                }
            } else if other_node.center.y > node_y + 0.1 {
                children_in_layout = true;
            }
        }

        let ancestors_expanded = self.tree.expanded_ancestors.contains(pid);
        let children_node_expanded = self.tree.expanded_children_nodes.contains(pid);
        let parents_collapsed = self.tree.collapsed_ancestors_nodes.contains(pid);
        let children_collapsed = self.tree.collapsed_children_nodes.contains(pid);
        let ancestors_active = ancestors_expanded || (parents_in_layout && !parents_collapsed);
        let children_active = children_node_expanded || (children_in_layout && !children_collapsed);

        // Hide ↑ when the only visible parent is the current root and there
        // is no expanded/collapsed ancestor branch to toggle.
        let show_expand_up = node_has_parents
            && (ancestors_expanded
                || parents_collapsed
                || !parents_in_layout
                || non_root_parent_in_layout);
        let show_expand_down = node_has_children;

        let expand_up_el = if show_expand_up {
            let pid_expand_up = pid.to_string();
            let exp_up_id = gpui::SharedString::from(format!("node-eu-{node_idx}"));
            let (up_bg, up_fg) = if ancestors_active {
                (
                    theme.tokens.colors.status.warning,
                    theme.tokens.colors.bg.app,
                )
            } else {
                (
                    theme.tokens.colors.bg.panel,
                    theme.tokens.colors.status.warning,
                )
            };
            // ↑ button centered on the card's top edge.
            Some(
                div()
                    .id(exp_up_id)
                    .absolute()
                    .left(px(sx - button_half))
                    .top(px(sy - card_top_offset - button_half))
                    .w(px(button_size))
                    .h(px(button_size))
                    .rounded_full()
                    .bg(up_bg)
                    .border_1()
                    .border_color(theme.tokens.colors.status.warning)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(button_text))
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(up_fg)
                    .cursor_pointer()
                    .hover(|h| h.opacity(0.8))
                    .child("↑")
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            eprintln!("[button] ↑ mouse_down for {}", pid_expand_up);
                            cx.stop_propagation();
                            this.expand_parents_from(pid_expand_up.clone(), cx);
                        }),
                    )
                    .on_click(cx.listener(|_, _, _, cx| {
                        cx.stop_propagation();
                    }))
                    .into_any_element(),
            )
        } else {
            None
        };

        let expand_dn_el = if show_expand_down {
            let pid_expand_down = pid.to_string();
            let exp_dn_id = gpui::SharedString::from(format!("node-ed-{node_idx}"));
            let (dn_bg, dn_fg) = if children_active {
                (
                    theme.tokens.colors.status.success,
                    theme.tokens.colors.bg.app,
                )
            } else {
                (
                    theme.tokens.colors.bg.panel,
                    theme.tokens.colors.status.success,
                )
            };
            // ↓ button centered on the card's bottom edge.
            Some(
                div()
                    .id(exp_dn_id)
                    .absolute()
                    .left(px(sx - button_half))
                    .top(px(sy + card_bot_offset - button_half))
                    .w(px(button_size))
                    .h(px(button_size))
                    .rounded_full()
                    .bg(dn_bg)
                    .border_1()
                    .border_color(theme.tokens.colors.status.success)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(button_text))
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(dn_fg)
                    .cursor_pointer()
                    .hover(|h| h.opacity(0.8))
                    .child("↓")
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.expand_children_from(pid_expand_down.clone(), cx);
                        }),
                    )
                    .on_click(cx.listener(|_, _, _, cx| {
                        cx.stop_propagation();
                    }))
                    .into_any_element(),
            )
        } else {
            None
        };

        (expand_up_el, expand_dn_el)
    }

    /// Builds the "+" (add member toggle), "↔" (siblings) and the standalone add-member
    /// dropdown menu as absolute-positioned scene elements (outside the card).
    /// Returns `(plus_btn, siblings_btn_opt, menu_opt)`.
    pub(crate) fn render_tree_node_action_buttons(
        &self,
        node_idx: usize,
        node: &VisualNode,
        pid: &str,
        is_menu_open: bool,
        center: NodePoint,
        card_w: f32,
        card_top_offset: f32,
        card_bot_offset: f32,
        cx: &mut Context<Self>,
    ) -> (
        gpui::AnyElement,
        Option<gpui::AnyElement>,
        Option<gpui::AnyElement>,
    ) {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let zoom_scale = self.tree.zoom.max(0.01);
        let btn_size = (16.0 * zoom_scale).clamp(12.0, 28.0);
        let btn_half = btn_size * 0.5;
        let btn_text = (9.0 * zoom_scale).clamp(8.0, 14.0);

        let sx = center.x.round();
        let sy = center.y.round();

        // "+" button: bottom-right corner of card, half-overlapping
        let plus_x = sx + card_w / 2.0 - btn_half;
        let plus_y = sy + card_bot_offset - btn_half;

        let pid_add_toggle = pid.to_string();
        let add_toggle_id = gpui::SharedString::from(format!("node-add-{node_idx}"));

        let plus_btn = {
            let d = div()
                .id(add_toggle_id)
                .absolute()
                .left(px(plus_x))
                .top(px(plus_y))
                .w(px(btn_size))
                .h(px(btn_size))
                .rounded_full()
                .border_1()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(btn_text))
                .cursor_pointer()
                .hover(|h| h.opacity(0.8));
            let d = if is_menu_open {
                d.bg(theme.tokens.colors.bg.selected)
                    .border_color(theme.tokens.colors.text.primary)
                    .text_color(theme.tokens.colors.text.primary)
            } else {
                d.bg(theme.tokens.colors.bg.panel)
                    .border_color(theme.tokens.colors.text.muted)
                    .text_color(theme.tokens.colors.text.muted)
            };
            d.child(if is_menu_open { "✕" } else { "+" })
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    if this.tree.node_add_menu_open.as_deref() == Some(pid_add_toggle.as_str()) {
                        this.tree.node_add_menu_open = None;
                    } else {
                        this.tree.node_add_menu_open = Some(pid_add_toggle.clone());
                    }
                    cx.notify();
                }))
                .into_any_element()
        };

        // "↔" siblings button: right side, vertical center of card
        let sib_btn = if node.has_parents {
            let siblings_expanded = self.tree.expanded_siblings.contains(pid);
            let pid_siblings = pid.to_string();
            let exp_sib_id = gpui::SharedString::from(format!("node-sib-{node_idx}"));
            // vertical center = sy + (card_bot_offset - card_top_offset)/2 - btn_half
            let sib_x = sx + card_w / 2.0 - btn_half;
            let sib_y = sy + (card_bot_offset - card_top_offset) / 2.0 - btn_half;
            let d = div()
                .id(exp_sib_id)
                .absolute()
                .left(px(sib_x))
                .top(px(sib_y))
                .w(px(btn_size))
                .h(px(btn_size))
                .rounded_full()
                .border_1()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(btn_text))
                .cursor_pointer()
                .hover(|h| h.opacity(0.8));
            let d = if siblings_expanded {
                d.bg(theme.tokens.colors.bg.selected)
                    .border_color(theme.tokens.colors.tech.code_inline)
                    .text_color(theme.tokens.colors.tech.code_inline)
            } else {
                d.bg(theme.tokens.colors.bg.panel)
                    .border_color(theme.tokens.colors.tech.code_inline)
                    .text_color(theme.tokens.colors.tech.code_inline)
            };
            Some(
                d.child("↔")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.toggle_siblings_for_node(pid_siblings.clone(), cx);
                    }))
                    .into_any_element(),
            )
        } else {
            None
        };

        // Inline dropdown menu — absolute, positioned to the right of the "+" button
        let menu_el = if is_menu_open {
            let pid_son = pid.to_string();
            let pid_dau = pid.to_string();
            let pid_fat = pid.to_string();
            let pid_mot = pid.to_string();
            let pid_spouse = pid.to_string();
            // Position: just to the right of the "+" button
            let menu_x = plus_x + btn_size;
            let menu_y = plus_y;

            Some(
                div()
                    .absolute()
                    .left(px(menu_x))
                    .top(px(menu_y))
                    .w(px(140.0))
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .bg(theme.tokens.colors.bg.panel)
                    .border_1()
                    .border_color(theme.tokens.colors.border.default)
                    .rounded(px(4.0))
                    .p_1()
                    // + Hijo
                    .child(
                        div()
                            .id(("node-son", node_idx))
                            .px_1()
                            .py_0p5()
                            .rounded(px(3.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.status.success)
                            .cursor_pointer()
                            .hover(|h| {
                                h.bg(theme.tokens.colors.bg.hover)
                                    .text_color(theme.tokens.colors.status.success)
                            })
                            .child(t.btn_add_son)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.tree.node_add_menu_open = None;
                                this.open_person_form(FormContext::AsSonOf(pid_son.clone()), cx);
                            })),
                    )
                    // + Hija
                    .child(
                        div()
                            .id(("node-dau", node_idx))
                            .px_1()
                            .py_0p5()
                            .rounded(px(3.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.status.success)
                            .cursor_pointer()
                            .hover(|h| {
                                h.bg(theme.tokens.colors.bg.hover)
                                    .text_color(theme.tokens.colors.status.success)
                            })
                            .child(t.btn_add_daughter)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.tree.node_add_menu_open = None;
                                this.open_person_form(
                                    FormContext::AsDaughterOf(pid_dau.clone()),
                                    cx,
                                );
                            })),
                    )
                    // + Padre
                    .child(
                        div()
                            .id(("node-fat", node_idx))
                            .px_1()
                            .py_0p5()
                            .rounded(px(3.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .cursor_pointer()
                            .hover(|h| {
                                h.bg(theme.tokens.colors.bg.selected)
                                    .text_color(theme.tokens.colors.text.primary)
                            })
                            .child(t.btn_add_father)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.tree.node_add_menu_open = None;
                                this.open_person_form(FormContext::AsFatherOf(pid_fat.clone()), cx);
                            })),
                    )
                    // + Madre
                    .child(
                        div()
                            .id(("node-mot", node_idx))
                            .px_1()
                            .py_0p5()
                            .rounded(px(3.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.tech.code_inline)
                            .cursor_pointer()
                            .hover(|h| {
                                h.bg(theme.tokens.colors.bg.selected)
                                    .text_color(theme.tokens.colors.text.primary)
                            })
                            .child(t.btn_add_mother)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.tree.node_add_menu_open = None;
                                this.open_person_form(FormContext::AsMotherOf(pid_mot.clone()), cx);
                            })),
                    )
                    // + Spouse
                    .child(
                        div()
                            .id(("node-sp", node_idx))
                            .px_1()
                            .py_0p5()
                            .rounded(px(3.0))
                            .text_xs()
                            .text_color(theme.tokens.colors.accent.default)
                            .cursor_pointer()
                            .hover(|h| {
                                h.bg(theme.tokens.colors.bg.selected)
                                    .text_color(theme.tokens.colors.accent.hover)
                            })
                            .child(t.btn_add_spouse)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.tree.node_add_menu_open = None;
                                this.open_person_form(
                                    FormContext::AsSpouseOf(pid_spouse.clone()),
                                    cx,
                                );
                            })),
                    )
                    .into_any_element(),
            )
        } else {
            None
        };

        (plus_btn, sib_btn, menu_el)
    }
}
