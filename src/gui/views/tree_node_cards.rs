use gpui::{Context, IntoElement, MouseButton, ObjectFit, div, prelude::*, px};

use super::tree_helpers::{family_level_nodes, node_fill, wrap_name_lines};
use super::tree_types::NodePoint;
use super::tree_types::initials_from_name;
use super::tree_types::{GraphLayout, NodeRole};
use crate::gui::{CARD_BOT_OFFSET, CARD_H, CARD_TOP_OFFSET, CARD_W, GpuiRoot};

impl GpuiRoot {
    /// Builds the portrait or initials circle element for a single node card.
    pub(crate) fn render_tree_node_circle(
        &self,
        radius: f32,
        border_width: f32,
        border_color: gpui::Hsla,
        role_fill: gpui::Rgba,
        initials: String,
        portrait_path: Option<&str>,
        zoom_scale: f32,
    ) -> gpui::AnyElement {
        let theme = &self.theme;
        // Round radius to nearest integer before doubling → diameter is always even,
        // so rounded_full() gets an exact integer corner radius and renders a true circle.
        // Also round border_width to integer pixels so inner_px matches the content area
        // exactly (avoids sub-pixel gaps that can deform the portrait mask).
        let outer_px = radius.round() * 2.0;
        let bw = border_width.round().max(1.0);
        let inner_px = (outer_px - 2.0 * bw).max(0.0);

        let initials_text_px = (13.0 * zoom_scale).clamp(10.0, 24.0);

        if let Some(path) = portrait_path {
            let arc_path: std::sync::Arc<std::path::Path> =
                std::sync::Arc::from(std::path::Path::new(path));
            // Outer ring: border only.
            // Image uses object_fit::Fill so new_bounds == bounds exactly,
            // allowing rounded_full on the img to produce a perfect circle mask.
            div()
                .w(px(outer_px))
                .h(px(outer_px))
                .rounded_full()
                .border(px(bw))
                .border_color(border_color)
                .flex_shrink_0()
                .flex()
                .justify_center()
                .items_center()
                .child(
                    gpui::img(arc_path)
                        .w(px(inner_px))
                        .h(px(inner_px))
                        .rounded_full()
                        .object_fit(ObjectFit::Fill),
                )
                .into_any_element()
        } else {
            div()
                .w(px(outer_px))
                .h(px(outer_px))
                .rounded_full()
                .bg(role_fill)
                .border(px(bw))
                .border_color(border_color)
                .flex_shrink_0()
                .flex()
                .justify_center()
                .items_center()
                .text_size(px(initials_text_px))
                .text_color(theme.tokens.colors.text.primary)
                .child(initials)
                .into_any_element()
        }
    }

    /// Iterates over all layout nodes and builds the full list of card + overlay elements.
    pub(crate) fn render_tree_node_cards(
        &self,
        layout: &GraphLayout,
        selected_id: &Option<String>,
        node_stub_color: gpui::Rgba,
        radius: f32,
        cx: &mut Context<Self>,
    ) -> Vec<gpui::AnyElement> {
        let theme = &self.theme;
        let zoom_scale = self.tree.zoom.max(0.01);
        let card_w = CARD_W * zoom_scale;
        let card_h = CARD_H * zoom_scale;
        let card_top_offset = CARD_TOP_OFFSET * zoom_scale;
        let accent_h = (4.0 * zoom_scale).clamp(2.0, 10.0);
        let spacer_h = (6.0 * zoom_scale).clamp(3.0, 14.0);
        let card_corner = (6.0 * zoom_scale).clamp(4.0, 14.0);
        let name_text_px = (11.0 * zoom_scale).clamp(9.0, 20.0);
        let years_text_px = (10.0 * zoom_scale).clamp(8.0, 18.0);

        let mut node_elements = Vec::with_capacity(layout.nodes.len());
        let mut open_menu_element: Option<gpui::AnyElement> = None;

        for (node_idx, node) in layout.nodes.iter().enumerate() {
            let scene_center = self.world_to_scene(node.center);
            // Round to integer pixel positions to avoid sub-pixel aliasing/deformation
            let sx = scene_center.x.round();
            let sy = scene_center.y.round();
            let center = NodePoint::new(sx, sy);
            let is_selected = selected_id
                .as_deref()
                .is_some_and(|selected| selected == node.person_id.as_str());
            let is_path_highlighted = !self.tree.highlighted_path_ids.is_empty()
                && self.tree.highlighted_path_ids.contains(&node.person_id);
            let gender_border_color = match node.gender.as_deref() {
                Some("F") | Some("f") => gpui::rgb(0xe879a8),
                Some("M") | Some("m") => gpui::rgb(0x5a9fd4),
                _ => theme.tokens.colors.text.secondary.into(),
            };
            let is_root = matches!(node.role, NodeRole::Root);
            let border_color: gpui::Hsla = if is_selected {
                theme.tokens.colors.accent.default
            } else if is_path_highlighted {
                gpui::rgb(0xF0C040).into()
            } else {
                gender_border_color.into()
            };
            let base_border_width = if is_selected || is_path_highlighted {
                3.0_f32
            } else {
                2.0_f32
            };
            let border_width = (base_border_width * zoom_scale).clamp(1.0, 4.0);
            let initials = initials_from_name(&node.name);
            let lines = wrap_name_lines(&node.name);
            let role_fill = node_fill(
                node.role,
                node.is_stub,
                node.gender.as_deref(),
                node.has_portrait,
                node_stub_color,
            );
            let pid = node.person_id.clone();

            let portrait_path = if node.has_portrait {
                node.portrait_url.as_deref()
            } else {
                None
            };

            let circle = self.render_tree_node_circle(
                radius,
                border_width,
                border_color,
                role_fill,
                initials,
                portrait_path,
                zoom_scale,
            );

            // Card: screen-scaled with zoom, with accent bar at top.
            let card_border_color: gpui::Hsla = if is_root {
                gpui::rgb(0xC8A84B).into()
            } else if is_path_highlighted {
                gpui::rgb(0xF0C040).into()
            } else {
                border_color
            };
            let accent_bar = div()
                .w_full()
                .h(px(accent_h))
                .rounded_t(px((card_corner - 1.0).max(2.0)))
                .bg(card_border_color);
            let card = div()
                .id(("node", node_idx))
                .absolute()
                .left(px(center.x - card_w * 0.5))
                .top(px(center.y - card_top_offset))
                .w(px(card_w))
                .h(px(card_h))
                .flex()
                .flex_col()
                .items_center()
                .rounded(px(card_corner))
                .border_color(card_border_color)
                .bg(theme.tokens.colors.bg.panel)
                .shadow_sm()
                .overflow_hidden()
                .child(accent_bar)
                .child(div().h(px(spacer_h)))
                .child(circle);
            let mut card = if is_root {
                card.border_2()
            } else {
                card.border_1()
            };

            if self.tree.zoom >= 0.52 {
                let mut name_block = div()
                    .mt_1()
                    .px_2()
                    .py_0p5()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_0p5()
                    .child(
                        div()
                            .text_size(px(name_text_px))
                            .text_color(theme.tokens.colors.text.secondary)
                            .text_center()
                            .child(lines.first().cloned().unwrap_or_default()),
                    );
                if let Some(second) = lines.get(1) {
                    name_block = name_block.child(
                        div()
                            .text_size(px(name_text_px))
                            .text_color(theme.tokens.colors.text.secondary)
                            .text_center()
                            .child(second.clone()),
                    );
                }
                if let Some(years) = &node.years_label {
                    name_block = name_block.child(
                        div()
                            .text_size(px(years_text_px))
                            .text_color(theme.tokens.colors.text.muted)
                            .text_center()
                            .child(years.clone()),
                    );
                }
                card = card.child(name_block);
            }

            {
                let pid_click = pid.clone();
                card = card.on_click(cx.listener(move |this, _, _, cx| {
                    if !this.tree.drag_moved {
                        this.select_root_from_node(pid_click.clone(), cx);
                    }
                }));
            }

            // ♥ button in top-left corner — only on the ACTIVE spouse's card
            // (or the first visible spouse when showing all), and only when
            // there are multiple possible spouses to choose from.
            if matches!(node.role, NodeRole::Spouse) {
                let all_spouses_count = self
                    .tree
                    .family_tree
                    .as_ref()
                    .map(|f| family_level_nodes(f, "spouse").len())
                    .unwrap_or(0);
                let is_active_spouse = match &self.tree.active_spouse_id {
                    Some(id) => id == &node.person_id,
                    None => layout
                        .nodes
                        .iter()
                        .find(|n| matches!(n.role, NodeRole::Spouse))
                        .is_some_and(|first| first.person_id == node.person_id),
                };
                if all_spouses_count > 1 && is_active_spouse {
                    let menu_open_now = self.tree.spouse_menu_open;
                    let heart_size = (18.0 * zoom_scale).clamp(14.0, 34.0);
                    let btn_x = center.x - card_w / 2.0 + (3.0 * zoom_scale).clamp(2.0, 8.0);
                    let btn_y = center.y - card_top_offset + (7.0 * zoom_scale).clamp(3.0, 14.0);
                    let heart_id = gpui::SharedString::from(format!("spouse-heart-{node_idx}"));
                    let heart = div()
                        .id(heart_id)
                        .absolute()
                        .left(px(btn_x))
                        .top(px(btn_y))
                        .w(px(heart_size))
                        .h(px(heart_size))
                        .rounded_full()
                        .border_1()
                        .border_color(theme.tokens.colors.accent.default)
                        .bg(if menu_open_now {
                            theme.tokens.colors.accent.default
                        } else {
                            theme.tokens.colors.bg.panel
                        })
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px((10.0 * zoom_scale).clamp(8.0, 18.0)))
                        .text_color(if menu_open_now {
                            theme.tokens.colors.text.inverse
                        } else {
                            theme.tokens.colors.accent.default
                        })
                        .cursor_pointer()
                        .hover(|h| h.opacity(0.8))
                        .child("♥")
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.tree.spouse_menu_open = !this.tree.spouse_menu_open;
                                cx.notify();
                            }),
                        );
                    node_elements.push(heart.into_any_element());
                }
            }

            // ♥ on root card — shows when there are multiple spouses
            if is_root {
                let all_spouses_count = self
                    .tree
                    .family_tree
                    .as_ref()
                    .map(|f| family_level_nodes(f, "spouse").len())
                    .unwrap_or(0);
                if all_spouses_count > 1 {
                    let menu_open_now = self.tree.spouse_menu_open;
                    let heart_size = (18.0 * zoom_scale).clamp(14.0, 34.0);
                    let btn_x = center.x + card_w / 2.0 - heart_size / 2.0;
                    let btn_y = center.y - card_top_offset + (7.0 * zoom_scale).clamp(3.0, 14.0);
                    let heart_id = gpui::SharedString::from(format!("root-heart-{node_idx}"));
                    let heart = div()
                        .id(heart_id)
                        .absolute()
                        .left(px(btn_x))
                        .top(px(btn_y))
                        .w(px(heart_size))
                        .h(px(heart_size))
                        .rounded_full()
                        .border_1()
                        .border_color(theme.tokens.colors.accent.default)
                        .bg(if menu_open_now {
                            theme.tokens.colors.accent.default
                        } else {
                            theme.tokens.colors.bg.panel
                        })
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px((10.0 * zoom_scale).clamp(8.0, 18.0)))
                        .text_color(if menu_open_now {
                            theme.tokens.colors.text.inverse
                        } else {
                            theme.tokens.colors.accent.default
                        })
                        .cursor_pointer()
                        .hover(|h| h.opacity(0.8))
                        .child("♥")
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.tree.spouse_menu_open = !this.tree.spouse_menu_open;
                                cx.notify();
                            }),
                        );
                    node_elements.push(heart.into_any_element());
                }
            }

            // Action buttons — visible at zoom >= 0.52
            let is_menu_open = self.tree.node_add_menu_open.as_deref() == Some(pid.as_str());

            // ↑ / ↓ expand buttons: built as standalone scene elements so they
            // are siblings of the card (not children), ensuring hit-testing works even
            // though they overlap the circle's edge from outside the card bounds.
            let (expand_up_el, expand_dn_el) =
                self.render_tree_node_expand_buttons(node_idx, node, layout, center, &pid, cx);

            // Always push the card to node_elements (no special z-ordering needed since menu is standalone)
            node_elements.push(card.into_any_element());

            // Standalone action buttons and menu (outside the card, as absolute scene elements)
            if self.tree.zoom >= 0.52 {
                let (plus_el, sib_el, menu_el) = self.render_tree_node_action_buttons(
                    node_idx,
                    node,
                    &pid,
                    is_menu_open,
                    center,
                    card_w,
                    card_top_offset,
                    CARD_BOT_OFFSET * zoom_scale,
                    cx,
                );
                node_elements.push(plus_el);
                if let Some(el) = sib_el {
                    node_elements.push(el);
                }
                if let Some(el) = menu_el {
                    open_menu_element = Some(el);
                }
            }

            // Push expand buttons as independent scene elements so they are not
            // clipped by the card's hit-test bounds.
            if let Some(el) = expand_up_el {
                node_elements.push(el);
            }
            if let Some(el) = expand_dn_el {
                node_elements.push(el);
            }
        }
        // Render the node with an open menu last so it appears on top of all other nodes.
        if let Some(el) = open_menu_element {
            node_elements.push(el);
        }

        node_elements
    }

    /// Builds the spouse picker context menu popup, or returns `None` when it should not be shown.
    pub(crate) fn render_tree_spouse_picker(
        &self,
        layout: &GraphLayout,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        use crate::gui::i18n;
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        if !self.tree.spouse_menu_open {
            return None;
        }
        let family = self.tree.family_tree.as_ref()?;
        let all_spouses = family_level_nodes(family, "spouse").to_vec();
        if all_spouses.len() <= 1 {
            return None;
        }

        // Position near the active spouse node (or first spouse)
        let zoom_scale = self.tree.zoom.max(0.01);
        let card_w = CARD_W * zoom_scale;
        let card_top_offset = CARD_TOP_OFFSET * zoom_scale;
        let anchor_node = layout
            .nodes
            .iter()
            .find(|n| matches!(n.role, NodeRole::Spouse));
        let menu_x = anchor_node
            .map(|n| {
                self.world_to_scene(n.center).x.round() - card_w / 2.0
                    + (3.0 * zoom_scale).clamp(2.0, 8.0)
            })
            .unwrap_or(80.0);
        let menu_y = anchor_node
            .map(|n| {
                self.world_to_scene(n.center).y.round() - card_top_offset
                    + (28.0 * zoom_scale).clamp(14.0, 56.0)
            })
            .unwrap_or(100.0);

        let mut menu = div()
            .absolute()
            .left(px(menu_x))
            .top(px(menu_y))
            .w(px(180.0))
            .flex()
            .flex_col()
            .bg(theme.tokens.colors.bg.app)
            .border_1()
            .border_color(theme.tokens.colors.border.default)
            .rounded(px(5.0))
            .shadow_md()
            .py_1();

        // "All spouses" option
        let all_active = self.tree.active_spouse_id.is_none();
        menu = menu.child(
            div()
                .id("spouse-menu-all")
                .px_2()
                .py_1()
                .text_xs()
                .cursor_pointer()
                .text_color(if all_active {
                    theme.tokens.colors.accent.default
                } else {
                    theme.tokens.colors.text.secondary
                })
                .when(all_active, |d| d.bg(theme.tokens.colors.bg.selected))
                .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                .child(if all_active {
                    format!("✓ {}", t.all_spouses)
                } else {
                    t.all_spouses.to_string()
                })
                .on_click(cx.listener(|this, _, _, cx| {
                    this.set_active_spouse(None, cx);
                })),
        );

        for (sp_idx, sp) in all_spouses.iter().enumerate() {
            let sp_pid = sp.person_id.clone();
            let sp_name = sp
                .name
                .as_deref()
                .map(str::trim)
                .filter(|n| !n.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| sp.person_id.clone());
            let is_active = self.tree.active_spouse_id.as_deref() == Some(sp_pid.as_str());
            let label = if is_active {
                format!("✓ {sp_name}")
            } else {
                sp_name
            };
            menu = menu.child(
                div()
                    .id(("spouse-menu-item", sp_idx))
                    .px_2()
                    .py_1()
                    .text_xs()
                    .cursor_pointer()
                    .text_color(if is_active {
                        theme.tokens.colors.accent.default
                    } else {
                        theme.tokens.colors.text.secondary
                    })
                    .when(is_active, |d| d.bg(theme.tokens.colors.bg.selected))
                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                    .child(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.set_active_spouse(Some(sp_pid.clone()), cx);
                    })),
            );
        }

        Some(menu.into_any_element())
    }
}
