use gpui::{Context, IntoElement, MouseButton, ObjectFit, div, prelude::*, px};

use super::tree_helpers::{family_level_nodes, node_fill, wrap_name_lines};
use super::tree_types::NodePoint;
use super::tree_types::initials_from_name;
use super::tree_types::{GraphLayout, NodeRole};
use crate::gui::{CARD_BOT_OFFSET, CARD_H, CARD_TOP_OFFSET, CARD_W, GpuiRoot, V_SPACING};
use gpui::rgb;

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
                .rounded(theme.corner(999.0))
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
                        .rounded(theme.corner(999.0))
                        .object_fit(ObjectFit::Cover),
                )
                .into_any_element()
        } else {
            div()
                .w(px(outer_px))
                .h(px(outer_px))
                .rounded(theme.corner(999.0))
                .bg(role_fill)
                .border(px(bw))
                .border_color(border_color)
                .flex_shrink_0()
                .flex()
                .justify_center()
                .items_center()
                .text_size(px(initials_text_px))
                .text_color(theme.tokens.colors.text.inverse)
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
        let accent_h = (4.0 * zoom_scale).clamp(3.0, 10.0);
        let spacer_h = (6.0 * zoom_scale).clamp(3.0, 14.0);
        let card_corner = (6.0 * zoom_scale).clamp(6.0, 16.0);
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
            // Compute hover state early so card background and shadow can use it.
            let node_menu_open_early =
                self.tree.node_spouse_menu_open.as_deref() == Some(node.person_id.as_str());
            let is_hovered = self.tree.hovered_node_idx == Some(node_idx) || node_menu_open_early;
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
            // Stub nodes show "?" in the circle and no name lines — they are
            // placeholder persons whose data has not been fetched yet.
            let initials = if node.is_stub {
                "?".to_string()
            } else {
                initials_from_name(&node.name)
            };
            let lines = if node.is_stub {
                vec![]
            } else {
                wrap_name_lines(&node.name)
            };
            let mut role_fill = node_fill(
                node.role,
                node.is_stub,
                node.gender.as_deref(),
                node.has_portrait,
                node_stub_color,
            );
            // Root circle uses a distinct amber tint so it stands out from ancestors.
            if is_root && !node.has_portrait {
                role_fill = rgb(0x4A3208);
            }
            // Ancestor circles lighten subtly with each generation for visual depth.
            if matches!(node.role, NodeRole::Ancestor) && !node.has_portrait && !node.is_stub {
                let gen_depth = (-node.center.y / V_SPACING).round().max(0.0);
                let boost = (gen_depth * 0.09).min(0.55);
                role_fill = gpui::Rgba {
                    r: (role_fill.r + boost * (1.0 - role_fill.r)).min(0.6),
                    g: (role_fill.g + boost * (1.0 - role_fill.g)).min(0.6),
                    b: (role_fill.b + boost * (1.0 - role_fill.b)).min(0.6),
                    a: 1.0,
                };
            }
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
            // Accent bar is taller for selected/root cards to reinforce prominence.
            let effective_accent_h = if is_selected || is_root || is_path_highlighted {
                (accent_h * 1.6).clamp(4.0, 14.0)
            } else {
                accent_h
            };
            let accent_bar = div()
                .w_full()
                .h(px(effective_accent_h))
                .rounded_t(px((card_corner - 1.0).max(2.0)))
                .bg(card_border_color);
            // Background and shadow vary with interaction state.
            let card_bg = if is_hovered && !is_selected {
                theme.tokens.colors.bg.hover
            } else {
                theme.tokens.colors.bg.panel
            };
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
                .rounded(theme.corner(card_corner))
                .border_color(card_border_color)
                .bg(card_bg)
                .overflow_hidden()
                .child(accent_bar)
                .child(div().h(px(spacer_h)))
                .child(circle);
            let mut card = if is_root || is_selected || is_path_highlighted {
                theme.apply_shadow_lg(card.border_2())
            } else if is_hovered {
                theme.apply_shadow_md(card.border_1())
            } else {
                theme.apply_shadow_sm(card.border_1())
            };
            // Stub nodes (placeholder persons without data) render at reduced opacity.
            if node.is_stub {
                card = card.opacity(0.62);
            }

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
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(theme.tokens.colors.text.primary)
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
                        if is_root {
                            this.select_root_from_node(pid_click.clone(), cx);
                        } else {
                            this.select_person_for_view(pid_click.clone(), cx);
                        }
                    }
                }));
            }

            // Transparent hover zone: covers the card + the surrounding button area so that
            // moving the cursor from the card edge to an overlay button keeps `is_hovered` true
            // (no flicker). Inserted BEFORE the card so it sits beneath everything and never
            // intercepts clicks meant for the card or buttons.
            let btn_pad = (18.0 * zoom_scale).clamp(14.0, 34.0); // matches expand button size
            let zone_left = center.x - card_w * 0.5 - btn_pad * 0.5;
            let zone_top = center.y - card_top_offset - btn_pad * 0.5;
            let zone_w = card_w + btn_pad;
            let zone_h = card_top_offset + CARD_BOT_OFFSET * zoom_scale + btn_pad;
            let zone_id = gpui::SharedString::from(format!("node-zone-{node_idx}"));
            let hover_zone = div()
                .id(zone_id)
                .absolute()
                .left(px(zone_left))
                .top(px(zone_top))
                .w(px(zone_w))
                .h(px(zone_h))
                .on_hover(cx.listener(move |this, hovered, _, cx| {
                    let new = if *hovered { Some(node_idx) } else { None };
                    if this.tree.hovered_node_idx != new {
                        this.tree.hovered_node_idx = new;
                        cx.notify();
                    }
                }));

            // ⚭ button — built now but pushed AFTER the card so it renders on top.
            let mut heart_element: Option<gpui::AnyElement> = None;

            let spouse_menu_open = self.tree.spouse_menu_open;
            let heart_size = (18.0 * zoom_scale).clamp(14.0, 34.0);
            let btn_x = center.x + card_w / 2.0 - heart_size / 2.0;
            let btn_y = center.y - card_top_offset + (7.0 * zoom_scale).clamp(3.0, 14.0);

            if is_root {
                // ⚭ on root card — opens multi-spouse picker (only when >1 spouse)
                let all_spouses_count = self
                    .tree
                    .family_tree
                    .as_ref()
                    .map(|f| family_level_nodes(f, "spouse").len())
                    .unwrap_or(0);
                if (is_hovered || spouse_menu_open) && all_spouses_count > 1 {
                    let menu_open_now = self.tree.spouse_menu_open;
                    let heart_id = gpui::SharedString::from(format!("root-heart-{node_idx}"));
                    let heart = div()
                        .id(heart_id)
                        .absolute()
                        .left(px(btn_x))
                        .top(px(btn_y))
                        .w(px(heart_size))
                        .h(px(heart_size))
                        .rounded(theme.corner(999.0))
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
                        .child("⚭")
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.tree.spouse_menu_open = !this.tree.spouse_menu_open;
                                cx.notify();
                            }),
                        );
                    heart_element = Some(heart.into_any_element());
                }
            } else if is_hovered && node.has_spouse {
                // ⚭ on non-root card — opens spouse picker or toggles directly.
                let spouse_active = self.tree.expanded_spouses.contains(&pid)
                    || self.tree.node_spouse_menu_open.as_deref() == Some(pid.as_str());
                let heart_id = gpui::SharedString::from(format!("node-heart-{node_idx}"));
                let pid_heart = pid.clone();
                let heart = div()
                    .id(heart_id)
                    .absolute()
                    .left(px(btn_x))
                    .top(px(btn_y))
                    .w(px(heart_size))
                    .h(px(heart_size))
                    .rounded(theme.corner(999.0))
                    .border_1()
                    .border_color(theme.tokens.colors.accent.default)
                    .bg(if spouse_active {
                        theme.tokens.colors.accent.default
                    } else {
                        theme.tokens.colors.bg.panel
                    })
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px((10.0 * zoom_scale).clamp(8.0, 18.0)))
                    .text_color(if spouse_active {
                        theme.tokens.colors.text.inverse
                    } else {
                        theme.tokens.colors.accent.default
                    })
                    .cursor_pointer()
                    .hover(|h| h.opacity(0.8))
                    .child("⚭")
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.toggle_spouse_for_node(pid_heart.clone(), cx);
                        }),
                    );
                heart_element = Some(heart.into_any_element());
            }

            // Action buttons — visible at zoom >= 0.52
            let is_menu_open = self.tree.node_add_menu_open.as_deref() == Some(pid.as_str());

            // ↑ / ↓ expand buttons: always visible at zoom >= 0.52 so they are
            // discoverable without hover. Opacity is reduced when not hovered so they
            // don't compete visually with the cards themselves.
            let (expand_up_el, expand_dn_el) = self.render_tree_node_expand_buttons(
                node_idx, node, layout, center, &pid, is_hovered, cx,
            );

            // Hover zone goes first (lowest z-order) so it doesn't block clicks.
            node_elements.push(hover_zone.into_any_element());
            // Card next, then heart on top.
            node_elements.push(card.into_any_element());
            if let Some(h) = heart_element {
                node_elements.push(h);
            }

            // Standalone action buttons and menu (outside the card, as absolute scene elements).
            // Always render when menu is open; otherwise only when hovered.
            if self.tree.zoom >= 0.52 && (is_hovered || is_menu_open) {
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
            .id("spouse-picker-menu")
            .absolute()
            .left(px(menu_x))
            .top(px(menu_y))
            .w(px(180.0))
            .flex()
            .flex_col()
            .bg(theme.tokens.colors.bg.app)
            .border_1()
            .border_color(theme.tokens.colors.border.default)
            .rounded(theme.corner(5.0))
            .py_1()
            // Stop mouse_down from reaching the tree scene so it doesn't close
            // the menu before the picker item's on_click handler fires.
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_, _, _, cx| {
                    cx.stop_propagation();
                }),
            );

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
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.set_active_spouse(None, cx);
                    }),
                ),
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
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.set_active_spouse(Some(sp_pid.clone()), cx);
                        }),
                    ),
            );
        }

        Some(menu.into_any_element())
    }

    /// Builds the spouse picker for a non-root node (opened by ⚭ on any non-root card).
    pub(crate) fn render_tree_node_spouse_picker(
        &self,
        layout: &GraphLayout,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        use crate::gui::i18n;
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let person_id = self.tree.node_spouse_menu_open.as_ref()?;
        let available = self.tree.node_spouses_available.get(person_id)?;
        if available.is_empty() {
            return None;
        }

        let zoom_scale = self.tree.zoom.max(0.01);
        let card_w = CARD_W * zoom_scale;
        let card_top_offset = CARD_TOP_OFFSET * zoom_scale;
        let heart_size = (18.0 * zoom_scale).clamp(14.0, 34.0);

        // Anchor below the ⚭ button of the matching card.
        let anchor_node = layout.nodes.iter().find(|n| n.person_id == *person_id);
        let (menu_x, menu_y) = if let Some(node) = anchor_node {
            let sc = self.world_to_scene(node.center);
            let btn_x = sc.x.round() + card_w / 2.0 - heart_size / 2.0;
            let btn_y = sc.y.round() - card_top_offset + (7.0 * zoom_scale).clamp(3.0, 14.0);
            (btn_x - 80.0, btn_y + heart_size + 4.0)
        } else {
            (80.0, 100.0)
        };

        let pid_outer = person_id.clone();
        let mut menu = div()
            .id("node-spouse-picker-menu")
            .absolute()
            .left(px(menu_x))
            .top(px(menu_y))
            .min_w(px(160.0))
            .flex()
            .flex_col()
            .bg(theme.tokens.colors.bg.app)
            .border_1()
            .border_color(theme.tokens.colors.border.default)
            .rounded(theme.corner(5.0))
            .py_1()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_, _, _, cx| {
                    cx.stop_propagation();
                }),
            );

        let current_shown = self.tree.spouses_cache.get(person_id).and_then(|v| {
            if v.len() == 1 {
                Some(v[0].person_id.clone())
            } else {
                None
            }
        });

        // "All" option (only shown when there are multiple spouses already loaded and
        // the user might want to switch from "one" to "all").
        if available.len() > 1 {
            let all_active = self
                .tree
                .spouses_cache
                .get(person_id)
                .map(|v| v.len() > 1)
                .unwrap_or(false);
            let pid_all = pid_outer.clone();
            menu = menu.child(
                div()
                    .id("node-spouse-menu-all")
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
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.set_node_active_spouse(pid_all.clone(), None, cx);
                        }),
                    ),
            );
        }

        for (i, sp) in available.iter().enumerate() {
            let sp_pid = sp.person_id.clone();
            let sp_name = sp
                .name
                .as_deref()
                .map(str::trim)
                .filter(|n| !n.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| sp.person_id.clone());
            let is_active = current_shown.as_deref() == Some(sp_pid.as_str());
            let label = if is_active {
                format!("✓ {sp_name}")
            } else {
                sp_name
            };
            let pid_item = pid_outer.clone();
            menu = menu.child(
                div()
                    .id(("node-spouse-menu-item", i))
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
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.set_node_active_spouse(pid_item.clone(), Some(sp_pid.clone()), cx);
                        }),
                    ),
            );
        }

        Some(menu.into_any_element())
    }
}
