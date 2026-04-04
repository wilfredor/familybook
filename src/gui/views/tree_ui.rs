use gpui::{Context, IntoElement, MouseButton, Window, div, prelude::*, px};

use super::tree_helpers::find_person_lookup_matches;
use super::tree_types::TreeLayoutMode;
use crate::gui::{GpuiRoot, NODE_RADIUS, SIDEBAR_WIDTH, i18n};

impl GpuiRoot {
    pub(crate) fn render_tree_view(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = &self.theme;
        let _t = i18n::t(self.lang);
        let vp = window.viewport_size();
        self.tree.tree_w = (f32::from(vp.width) - SIDEBAR_WIDTH).max(100.0);
        self.tree.tree_h = f32::from(vp.height).max(100.0);

        let scene = match self.tree.layout_mode {
            TreeLayoutMode::Fan => self.render_tree_fan_scene(cx),
            TreeLayoutMode::Symbols => self.render_tree_symbol_scene(cx),
            TreeLayoutMode::Landscape => self.render_tree_landscape_scene(cx),
            TreeLayoutMode::Standard => {
                // Zoom should scale the full tree scene (cards, avatars and connectors),
                // not only edge strokes.
                let radius = (NODE_RADIUS * self.tree.zoom).clamp(14.0, 120.0);
                let selected_id = self.explorer.selected_person_id.clone();
                let node_stub_color: gpui::Rgba = theme.tokens.colors.bg.hover.into();
                let layout = self.visible_layout();
                let tree_w = self.tree.tree_w;
                let tree_h = self.tree.tree_h;
                let canvas_layer = self.render_tree_canvas_layer(&layout);

                let mut scene = div()
                    .id("tree-scene")
                    .relative()
                    .w(px(tree_w))
                    .h(px(tree_h))
                    .overflow_hidden()
                    .track_scroll(&self.scroll_handle)
                    .bg(theme.tokens.colors.bg.panel)
                    .child(
                        div()
                            .id((
                                "tree_canvas_mode",
                                if self.tree.curved_edges {
                                    1usize
                                } else {
                                    0usize
                                },
                            ))
                            .absolute()
                            .top(px(0.0))
                            .left(px(0.0))
                            .size_full()
                            .child(canvas_layer),
                    )
                    .on_scroll_wheel(cx.listener(Self::on_tree_scroll))
                    .on_mouse_down(MouseButton::Left, cx.listener(Self::on_tree_mouse_down))
                    .on_mouse_down(MouseButton::Middle, cx.listener(Self::on_tree_mouse_down))
                    .on_mouse_down(MouseButton::Right, cx.listener(Self::on_tree_mouse_down))
                    .on_mouse_move(cx.listener(Self::on_tree_mouse_move))
                    .on_mouse_up(MouseButton::Left, cx.listener(Self::on_tree_mouse_up))
                    .on_mouse_up(MouseButton::Middle, cx.listener(Self::on_tree_mouse_up))
                    .on_mouse_up(MouseButton::Right, cx.listener(Self::on_tree_mouse_up));

                if let Some(layout) = layout.as_ref() {
                    let node_elements = self.render_tree_node_cards(
                        layout,
                        &selected_id,
                        node_stub_color,
                        radius,
                        cx,
                    );
                    scene = scene.children(node_elements);

                    if let Some(picker) = self.render_tree_spouse_picker(layout, cx) {
                        scene = scene.child(picker);
                    }
                    if let Some(picker) = self.render_tree_node_spouse_picker(layout, cx) {
                        scene = scene.child(picker);
                    }
                } else {
                    scene = scene.child(self.render_tree_empty_placeholder(tree_w, tree_h));
                }

                scene.into_any_element()
            }
        };

        let controls = self.render_tree_controls(window, cx);
        let header = self.render_tree_search_header(cx);
        let selected_info = self.render_tree_selected_info();

        div()
            .size_full()
            .relative()
            .bg(theme.tokens.colors.text.inverse)
            .child(scene)
            .child(header)
            .child(controls)
            .child(selected_info)
    }

    /// Builds the centered placeholder shown when there is no tree data to display.
    pub(crate) fn render_tree_empty_placeholder(
        &self,
        tree_w: f32,
        tree_h: f32,
    ) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        div()
            .absolute()
            .top(px(tree_h * 0.5 - 14.0))
            .left(px(tree_w * 0.5 - 180.0))
            .w(px(360.0))
            .text_center()
            .text_sm()
            .text_color(theme.tokens.colors.text.muted)
            .child(t.tree_no_data)
            .into_any_element()
    }

    pub(crate) fn render_tree_search_header(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let tree_search_query = self.tree_search_input.read(cx).content().trim().to_string();
        let tree_search_matches =
            find_person_lookup_matches(&self.explorer.person_lookup, &tree_search_query, 6);
        let tree_search_input = self.tree_search_input.clone();
        // Minimal search panel — just the input and autocomplete results.
        // The container is nearly transparent; fully opaque when hovered or
        // when results are open (so the dropdown remains readable).
        let has_results = !tree_search_matches.is_empty();
        let search_open = !tree_search_query.is_empty();
        let search_opacity: f32 = if search_open { 1.0 } else { 0.35 };
        let mut header = div()
            .absolute()
            .top(px(12.0))
            .left(px(12.0))
            .w(px(220.0))
            .flex()
            .flex_col()
            .gap_0p5()
            .opacity(search_opacity)
            .hover(|h| h.opacity(1.0))
            .child(tree_search_input.clone());

        if self.tree.tree_loading {
            header = header.child(
                div()
                    .px_1()
                    .text_xs()
                    .text_color(theme.tokens.colors.status.warning)
                    .child(t.loading),
            );
        }

        if has_results {
            let mut matches_list = div()
                .mt_0p5()
                .flex()
                .flex_col()
                .border_1()
                .border_color(theme.tokens.colors.border.default)
                .bg(theme.tokens.colors.bg.app)
                .shadow_sm()
                .rounded(px(4.0));
            for (idx, person) in tree_search_matches.iter().enumerate() {
                let pid = person.person_id.clone();
                let label = person
                    .name
                    .clone()
                    .filter(|name| !name.trim().is_empty())
                    .unwrap_or_else(|| pid.clone());
                matches_list = matches_list.child(
                    div()
                        .id(("tree_search_match", idx))
                        .px_2()
                        .py_1()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.secondary)
                        .cursor_pointer()
                        .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                        .child(label)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.select_root_from_node(pid.clone(), cx);
                        })),
                );
            }
            header = header.child(matches_list);
        }
        header.into_any_element()
    }

    pub(crate) fn render_tree_selected_info(&self) -> gpui::AnyElement {
        let theme = &self.theme;
        // Selected person info panel (bottom left)
        if let Some(pid) = &self.explorer.selected_person_id {
            let person_name = self
                .explorer
                .person_detail
                .as_ref()
                .filter(|d| &d.person.person_id == pid)
                .and_then(|d| d.person.name.clone())
                .or_else(|| {
                    self.explorer
                        .person_lookup
                        .iter()
                        .find(|p| &p.person_id == pid)
                        .and_then(|p| p.name.clone())
                })
                .unwrap_or_else(|| pid.clone());
            let lifespan = self
                .explorer
                .person_detail
                .as_ref()
                .filter(|d| &d.person.person_id == pid)
                .and_then(|d| d.person.lifespan.clone())
                .unwrap_or_default();
            div()
                .absolute()
                .bottom(px(12.0))
                .left(px(12.0))
                .p_2()
                .border_1()
                .border_color(theme.tokens.colors.accent.default)
                .bg(theme.tokens.colors.bg.selected)
                .text_xs()
                .text_color(theme.tokens.colors.text.inverse)
                .flex()
                .flex_col()
                .gap_0p5()
                .child(
                    div()
                        .text_sm()
                        .text_color(theme.tokens.colors.text.primary)
                        .child(person_name),
                )
                .when(!lifespan.is_empty(), |d| {
                    d.child(
                        div()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(lifespan),
                    )
                })
                .into_any_element()
        } else {
            div().into_any_element()
        }
    }
}
