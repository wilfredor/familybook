use gpui::{Context, IntoElement, MouseButton, div, prelude::*, px};

use crate::gui::{
    GpuiRoot,
    messages::{ExplorerMsg, TreeMsg},
};

impl GpuiRoot {
    pub(crate) fn render_descendants_section(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let c_bg = theme.tokens.colors.bg.panel;
        let c_border = theme.tokens.colors.border.default;
        let c_muted = theme.tokens.colors.text.muted;
        let c_dim = theme.tokens.colors.text.disabled;
        let c_primary = theme.tokens.colors.text.primary;
        let c_secondary = theme.tokens.colors.text.secondary;
        let c_accent = theme.tokens.colors.accent.default;
        let _c_success = theme.tokens.colors.status.success;
        let c_warn = theme.tokens.colors.status.warning;

        // Only show if the current person has children
        let has_children = self
            .explorer
            .person_detail
            .as_ref()
            .map(|d| d.stats.children > 0)
            .unwrap_or(false);

        if !has_children {
            return div().into_any_element();
        }

        let loading = self.explorer.descendants_loading;
        let expanded = self.explorer.descendants_expanded;
        let desc_tree = self.explorer.person_descendants.clone();

        let toggle_icon = if expanded { "−" } else { "+" };
        let header_label = if loading {
            "Descendientes (cargando…)".to_string()
        } else if let Some(ref tree) = desc_tree {
            let total = tree.nodes.len().saturating_sub(1); // exclude root
            let gens = tree.nodes.iter().map(|n| n.generation).max().unwrap_or(0);
            format!("Descendientes — {total} personas · {gens} generaciones")
        } else {
            "Descendientes".to_string()
        };

        let mut col = div()
            .p_3()
            .bg(c_bg)
            .border_color(c_border)
            .mb_2()
            .flex()
            .flex_col()
            .gap_1();

        // Toggle header
        col = col.child(
            div()
                .id(gpui::SharedString::from("desc_section_toggle"))
                .flex()
                .items_center()
                .gap_2()
                .cursor_pointer()
                .hover(|h| h.bg(c_dim.opacity(0.05)))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.handle_message(TreeMsg::ToggleDescendantsSection, cx);
                    }),
                )
                .child(
                    div()
                        .w(px(12.0))
                        .text_size(px(10.0))
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(c_muted)
                        .child(toggle_icon),
                )
                .child(div().text_sm().text_color(c_muted).child(header_label)),
        );

        if !expanded {
            return col.into_any_element();
        }

        let Some(tree) = desc_tree else {
            return col.into_any_element();
        };

        // Group nodes by generation (skip gen 0 = root)
        let max_generation = tree.nodes.iter().map(|n| n.generation).max().unwrap_or(0);

        for depth in 1..=max_generation {
            let depth_nodes: Vec<&familybook::db::tree::DescendantNode> = tree
                .nodes
                .iter()
                .filter(|n| n.generation == depth)
                .collect();

            if depth_nodes.is_empty() {
                continue;
            }

            let depth_label = match depth {
                1 => "Hijos".to_string(),
                2 => "Nietos".to_string(),
                3 => "Bisnietos".to_string(),
                4 => "Tataranietos".to_string(),
                5 => "Choznos".to_string(),
                n => format!("Generación {n}"),
            };

            col = col.child(
                div()
                    .mt_1()
                    .mb_0p5()
                    .text_size(px(9.0))
                    .text_color(c_dim)
                    .font_weight(gpui::FontWeight::BOLD)
                    .child(format!("── {} ({})", depth_label, depth_nodes.len())),
            );

            for (i, node) in depth_nodes.iter().enumerate() {
                let person = &node.person;
                let display_name = person
                    .name
                    .clone()
                    .unwrap_or_else(|| person.person_id.clone());
                let lifespan = person.lifespan.clone().unwrap_or_default();
                let (gender_char, gender_color) = match person.gender.as_deref() {
                    Some("M") => ("♂", c_accent),
                    Some("F") => ("♀", c_warn),
                    _ => ("·", c_dim),
                };
                let has_children_marker = person.has_children;
                let pid = person.person_id.clone();
                let indent = px((depth as f32 - 1.0) * 12.0 + 4.0);

                col = col.child(
                    div()
                        .id(gpui::SharedString::from(format!("desc_node_{depth}_{i}")))
                        .flex()
                        .items_center()
                        .gap_2()
                        .py_0p5()
                        .pl(indent)
                        .rounded(theme.corner(3.0))
                        .cursor_pointer()
                        .hover(|h| h.bg(c_dim.opacity(0.06)))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.handle_message(ExplorerMsg::NavigateToPerson(pid.clone()), cx);
                            }),
                        )
                        .child(
                            div()
                                .text_size(px(9.0))
                                .text_color(gender_color)
                                .child(gender_char),
                        )
                        .child(
                            div()
                                .flex_1()
                                .text_xs()
                                .text_color(c_primary)
                                .child(display_name),
                        )
                        .when(!lifespan.is_empty(), |d| {
                            d.child(div().text_size(px(9.0)).text_color(c_dim).child(lifespan))
                        })
                        .when(has_children_marker, |d| {
                            d.child(div().text_size(px(9.0)).text_color(c_secondary).child("▸"))
                        }),
                );
            }
        }

        col.into_any_element()
    }
}
