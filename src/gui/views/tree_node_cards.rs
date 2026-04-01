use gpui::{Context, IntoElement, MouseButton, ObjectFit, div, prelude::*, px};

use crate::gui::views::person_form::FormContext;
use crate::gui::{CARD_BOT_OFFSET, CARD_H, CARD_TOP_OFFSET, CARD_W, GpuiRoot};
use super::tree_helpers::{family_level_nodes, node_fill, wrap_name_lines};
use super::tree_types::{EdgeRole, GraphLayout, NodePoint, NodeRole, VisualNode};
use super::tree_types::initials_from_name;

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
    ) -> gpui::AnyElement {
        let theme = &self.theme;
        if let Some(path) = portrait_path {
            let arc_path: std::sync::Arc<std::path::Path> =
                std::sync::Arc::from(std::path::Path::new(path));
            // Outer ring: border only.
            // Image uses object_fit::Fill so new_bounds == bounds exactly,
            // allowing rounded_full on the img to produce a perfect circle mask.
            let inner = (radius - border_width).max(0.0);
            div()
                .w(px(radius * 2.0))
                .h(px(radius * 2.0))
                .rounded_full()
                .border(px(border_width))
                .border_color(border_color)
                .flex_shrink_0()
                .child(
                    gpui::img(arc_path)
                        .w(px(inner * 2.0))
                        .h(px(inner * 2.0))
                        .rounded_full()
                        .object_fit(ObjectFit::Fill),
                )
                .into_any_element()
        } else {
            div()
                .w(px(radius * 2.0))
                .h(px(radius * 2.0))
                .rounded_full()
                .bg(role_fill)
                .border(px(border_width))
                .border_color(border_color)
                .flex()
                .justify_center()
                .items_center()
                .text_sm()
                .text_color(theme.tokens.colors.text.primary)
                .child(initials)
                .into_any_element()
        }
    }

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
                    .left(px(center.x - 9.0))
                    .top(px(center.y - CARD_TOP_OFFSET - 9.0))
                    .w(px(18.0))
                    .h(px(18.0))
                    .rounded_full()
                    .bg(up_bg)
                    .border_1()
                    .border_color(theme.tokens.colors.status.warning)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(10.0))
                    .font_weight(gpui::FontWeight::BOLD)
                    .text_color(up_fg)
                    .cursor_pointer()
                    .hover(|h| h.opacity(0.8))
                    .child("↑")
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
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
                    .left(px(center.x - 9.0))
                    .top(px(center.y + CARD_BOT_OFFSET - 9.0))
                    .w(px(18.0))
                    .h(px(18.0))
                    .rounded_full()
                    .bg(dn_bg)
                    .border_1()
                    .border_color(theme.tokens.colors.status.success)
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(10.0))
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

    /// Builds the bottom action row ("+" toggle, "↔" siblings) and the inline add-member
    /// dropdown menu for a node card. Returns `(btn_row, Some(menu_div))` when the menu
    /// is open, or `(btn_row, None)` otherwise.
    pub(crate) fn render_tree_node_action_row(
        &self,
        node_idx: usize,
        node: &VisualNode,
        pid: &str,
        is_menu_open: bool,
        cx: &mut Context<Self>,
    ) -> (gpui::AnyElement, Option<gpui::AnyElement>) {
        let theme = &self.theme;
        let node_has_parents = node.has_parents;
        let siblings_expanded = self.tree.expanded_siblings.contains(pid);
        let pid_add_toggle = pid.to_string();
        let pid_siblings = pid.to_string();

        let add_toggle_id = gpui::SharedString::from(format!("node-add-{node_idx}"));
        let exp_sib_id = gpui::SharedString::from(format!("node-sib-{node_idx}"));

        // Bottom action row: "+" menu toggle and "↔" siblings
        let btn_row = div()
            .mt_1()
            .flex()
            .gap_1()
            .justify_center()
            .child({
                let d = div()
                    .id(add_toggle_id)
                    .px_1()
                    .py_0p5()
                    .rounded(px(3.0))
                    .text_xs()
                    .cursor_pointer()
                    .hover(|h| {
                        h.bg(theme.tokens.colors.bg.selected)
                            .text_color(theme.tokens.colors.text.primary)
                    });
                let d = if is_menu_open {
                    d.bg(theme.tokens.colors.bg.selected)
                        .text_color(theme.tokens.colors.text.primary)
                } else {
                    d.text_color(theme.tokens.colors.text.muted)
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
            })
            .when(node_has_parents, |row| {
                let d = div()
                    .id(exp_sib_id)
                    .px_1()
                    .py_0p5()
                    .rounded(px(3.0))
                    .text_xs()
                    .cursor_pointer();
                let d = if siblings_expanded {
                    d.bg(theme.tokens.colors.bg.selected)
                        .text_color(theme.tokens.colors.tech.code_inline)
                        .hover(|h| {
                            h.bg(theme.tokens.colors.bg.hover)
                                .text_color(theme.tokens.colors.tech.code_inline)
                        })
                } else {
                    d.text_color(theme.tokens.colors.tech.code_inline)
                        .hover(|h| {
                            h.bg(theme.tokens.colors.bg.selected)
                                .text_color(theme.tokens.colors.tech.code_inline)
                        })
                };
                row.child(d.child("↔").on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.toggle_siblings_for_node(pid_siblings.clone(), cx);
                })))
            })
            .into_any_element();

        // Inline dropdown menu — only rendered when open for this node
        let menu_el = if is_menu_open {
            let pid_son = pid.to_string();
            let pid_dau = pid.to_string();
            let pid_fat = pid.to_string();
            let pid_mot = pid.to_string();
            let pid_spouse = pid.to_string();

            Some(
                div()
                    .mt_0p5()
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
                            .child("↓ Add son")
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
                            .child("↓ Add daughter")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.tree.node_add_menu_open = None;
                                this.open_person_form(FormContext::AsDaughterOf(pid_dau.clone()), cx);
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
                            .child("↑ Add father")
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
                            .child("↑ Add mother")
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
                            .child("+ Add spouse")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.tree.node_add_menu_open = None;
                                this.open_person_form(FormContext::AsSpouseOf(pid_spouse.clone()), cx);
                            })),
                    )
                    .into_any_element(),
            )
        } else {
            None
        };

        (btn_row, menu_el)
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
        let mut node_elements = Vec::with_capacity(layout.nodes.len());
        let mut open_menu_element: Option<gpui::AnyElement> = None;

        for (node_idx, node) in layout.nodes.iter().enumerate() {
            let center = self.world_to_scene(node.center);
            let is_selected = selected_id
                .as_deref()
                .is_some_and(|selected| selected == node.person_id.as_str());
            let gender_border_color = match node.gender.as_deref() {
                Some("F") | Some("f") => gpui::rgb(0xe879a8),
                Some("M") | Some("m") => gpui::rgb(0x5a9fd4),
                _ => theme.tokens.colors.text.secondary.into(),
            };
            let border_color: gpui::Hsla = if is_selected {
                theme.tokens.colors.accent.default
            } else {
                gender_border_color.into()
            };
            let border_width = if is_selected { 3.0_f32 } else { 2.0_f32 };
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

            let portrait_path_str: Option<String> = node
                .portrait_url
                .as_deref()
                .filter(|p| std::path::Path::new(p).exists())
                .map(str::to_string);

            let circle = self.render_tree_node_circle(
                radius,
                border_width,
                border_color,
                role_fill,
                initials,
                portrait_path_str.as_deref(),
            );

            // Card: fixed size, accent bar at top (gender/selection color) + border.
            let accent_bar = div()
                .w_full()
                .h(px(4.0))
                .rounded_t(px(5.0))
                .bg(border_color);
            let mut card = div()
                .id(("node", node_idx))
                .absolute()
                .left(px(center.x - CARD_W * 0.5))
                .top(px(center.y - CARD_TOP_OFFSET))
                .w(px(CARD_W))
                .h(px(CARD_H))
                .flex()
                .flex_col()
                .items_center()
                .rounded(px(6.0))
                .border_1()
                .border_color(border_color)
                .bg(theme.tokens.colors.bg.panel)
                .shadow_sm()
                .child(accent_bar)
                .child(div().h(px(6.0)))
                .child(circle);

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
                            .text_xs()
                            .text_color(theme.tokens.colors.text.secondary)
                            .text_center()
                            .child(lines.first().cloned().unwrap_or_default()),
                    );
                if let Some(second) = lines.get(1) {
                    name_block = name_block.child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.secondary)
                            .text_center()
                            .child(second.clone()),
                    );
                }
                if let Some(years) = &node.years_label {
                    name_block = name_block.child(
                        div()
                            .text_xs()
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
                let all_spouses_count = self.tree.family_tree.as_ref()
                    .map(|f| family_level_nodes(f, "spouse").len())
                    .unwrap_or(0);
                let is_active_spouse = match &self.tree.active_spouse_id {
                    Some(id) => id == &node.person_id,
                    None => layout.nodes.iter()
                        .find(|n| matches!(n.role, NodeRole::Spouse))
                        .is_some_and(|first| first.person_id == node.person_id),
                };
                if all_spouses_count > 1 && is_active_spouse {
                    let menu_open_now = self.tree.spouse_menu_open;
                    let btn_x = center.x - CARD_W / 2.0 + 3.0;
                    let btn_y = center.y - CARD_TOP_OFFSET + 7.0;
                    let heart_id = gpui::SharedString::from(format!("spouse-heart-{node_idx}"));
                    let heart = div()
                        .id(heart_id)
                        .absolute()
                        .left(px(btn_x))
                        .top(px(btn_y))
                        .w(px(18.0))
                        .h(px(18.0))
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
                        .text_size(px(10.0))
                        .text_color(if menu_open_now {
                            theme.tokens.colors.text.inverse
                        } else {
                            theme.tokens.colors.accent.default
                        })
                        .cursor_pointer()
                        .hover(|h| h.opacity(0.8))
                        .child("♥")
                        .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.tree.spouse_menu_open = !this.tree.spouse_menu_open;
                            cx.notify();
                        }));
                    node_elements.push(heart.into_any_element());
                }
            }

            // Action buttons — visible at zoom >= 0.52
            let is_menu_open = self.tree.node_add_menu_open.as_deref() == Some(pid.as_str());

            // ↑ / ↓ expand buttons: built as standalone scene elements so they
            // are siblings of the card (not children), ensuring hit-testing works even
            // though they overlap the circle's edge from outside the card bounds.
            let (expand_up_el, expand_dn_el) = self.render_tree_node_expand_buttons(
                node_idx, node, layout, center, &pid, cx,
            );

            if self.tree.zoom >= 0.52 {
                let (btn_row, menu_el) =
                    self.render_tree_node_action_row(node_idx, node, &pid, is_menu_open, cx);
                card = card.child(btn_row);
                if let Some(menu) = menu_el {
                    card = card.child(menu);
                }
            }

            if is_menu_open {
                open_menu_element = Some(card.into_any_element());
            } else {
                node_elements.push(card.into_any_element());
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
        let all_spouses: Vec<_> = family_level_nodes(family, "spouse").iter().cloned().collect();
        if all_spouses.len() <= 1 {
            return None;
        }

        // Position near the active spouse node (or first spouse)
        let anchor_node = layout.nodes.iter().find(|n| matches!(n.role, NodeRole::Spouse));
        let menu_x = anchor_node
            .map(|n| self.world_to_scene(n.center).x - CARD_W / 2.0 + 3.0)
            .unwrap_or(80.0);
        let menu_y = anchor_node
            .map(|n| self.world_to_scene(n.center).y - CARD_TOP_OFFSET + 28.0)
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
                .child(if all_active { format!("✓ {}", t.all_spouses) } else { t.all_spouses.to_string() })
                .on_click(cx.listener(|this, _, _, cx| {
                    this.set_active_spouse(None, cx);
                })),
        );

        for (sp_idx, sp) in all_spouses.iter().enumerate() {
            let sp_pid = sp.person_id.clone();
            let sp_name = sp.name.as_deref()
                .map(str::trim)
                .filter(|n| !n.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| sp.person_id.clone());
            let is_active = self.tree.active_spouse_id.as_deref() == Some(sp_pid.as_str());
            let label = if is_active { format!("✓ {sp_name}") } else { sp_name };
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
