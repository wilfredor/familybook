use gpui::{Entity, IntoElement, Window, div, prelude::*, px};

use crate::gui::messages::AppMessage;
use crate::gui::ui::forms::toggle;
use crate::gui::ui::primitives::{ButtonVariant, ControlSize, button};
use crate::gui::{GpuiRoot, View, i18n};

impl GpuiRoot {
    pub(crate) fn render_settings_startup_panel(
        &self,
        root: &Entity<Self>,
        window: &mut Window,
        query: &str,
    ) -> Option<gpui::AnyElement> {
        let t = i18n::t(self.lang);
        let reopen = self.reopen_last_project;
        let section_hit = self.settings_matches_query(query, &[t.settings_startup]);
        let show_reopen = section_hit
            || self.settings_matches_query(
                query,
                &[t.setting_reopen_last_project, t.setting_reopen_last_project_desc],
            );

        if !show_reopen {
            return None;
        }

        let toggle = div()
            .flex()
            .justify_end()
            .child(
                div()
                    .cursor_pointer()
                    .id("reopen_last_toggle")
                    .on_click(window.listener_for(root, move |this, _, _, cx| {
                        this.handle_message(AppMessage::SetReopenLastProject(!reopen), cx);
                    }))
                    .child(toggle(&self.theme, reopen, None)),
            );

        Some(
            div()
            .flex()
            .flex_col()
            .gap_1()
            .child(self.render_settings_section_header(t.settings_startup))
            .child(self.render_settings_row(
                t.setting_reopen_last_project,
                t.setting_reopen_last_project_desc,
                toggle.into_any_element(),
                false,
            ))
            .into_any_element(),
        )
    }

    pub(crate) fn render_settings_db_panel(&self, query: &str) -> Option<gpui::AnyElement> {
        let t = i18n::t(self.lang);
        let db_path = self.db_path.display().to_string();
        let section_hit = self.settings_matches_query(query, &[t.db_config]);
        let show_db_path =
            section_hit || self.settings_matches_query(query, &[t.db_path_label, t.settings_db_path_desc]);

        if !show_db_path {
            return None;
        }

        // db_path is read-only — the project file is opened/closed via the
        // File menu, not changed from settings. Shown as informational text.
        Some(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(self.render_settings_section_header(t.db_config))
                .child(self.render_settings_row_stacked(
                    t.db_path_label,
                    t.settings_db_path_desc,
                    self.render_settings_value(db_path),
                    false,
                ))
                .into_any_element(),
        )
    }

    pub(crate) fn render_settings_tree_panel(
        &self,
        root: &Entity<Self>,
        window: &mut Window,
        query: &str,
    ) -> Option<gpui::AnyElement> {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let settings_root_input = self.fs.settings_root_input.clone();
        let tree_loading = self.tree.tree_loading;
        let people_lookup_loading = self.explorer.people_lookup_loading;
        let section_hit = self.settings_matches_query(query, &[t.family_tree]);
        let show_depth =
            section_hit || self.settings_matches_query(query, &[t.pedigree_depth, t.settings_pedigree_depth_desc]);
        let show_root =
            section_hit || self.settings_matches_query(query, &[t.root_person_id_label, t.settings_root_person_desc]);

        if !show_depth && !show_root {
            return None;
        }

        let depth_control = div()
            .flex()
            .justify_end()
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(
                        button(theme, "−", ButtonVariant::Subtle, ControlSize::Xs, false)
                            .id("depth_minus")
                            .on_click(window.listener_for(root, |this, _, _, cx| {
                                if this.tree.pedigree_depth > 3 {
                                    this.tree.pedigree_depth -= 1;
                                    let root = this.explorer.root_person_id.clone();
                                    if !root.is_empty() {
                                        this.load_tree_for_root_async(root, false, cx);
                                    }
                                    cx.notify();
                                }
                            })),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.tokens.colors.text.primary)
                            .w(px(24.0))
                            .text_center()
                            .child(format!("{}", self.tree.pedigree_depth)),
                    )
                    .child(
                        button(theme, "+", ButtonVariant::Subtle, ControlSize::Xs, false)
                            .id("depth_plus")
                            .on_click(window.listener_for(root, |this, _, _, cx| {
                                if this.tree.pedigree_depth < 10 {
                                    this.tree.pedigree_depth += 1;
                                    let root = this.explorer.root_person_id.clone();
                                    if !root.is_empty() {
                                        this.load_tree_for_root_async(root, false, cx);
                                    }
                                    cx.notify();
                                }
                            })),
                    ),
            );

        let root_control = div()
            .flex()
            .flex_col()
            .gap_2()
            .child(self.render_settings_input_control_full(settings_root_input.clone()))
            .child(
                div().flex().justify_end().child(
                    button(
                        theme,
                        if tree_loading {
                            t.applying_root
                        } else {
                            t.apply_root
                        },
                        ButtonVariant::Primary,
                        ControlSize::Sm,
                        tree_loading || people_lookup_loading,
                    )
                    .id("apply_root_btn")
                    .on_click(window.listener_for(root, |this, _, _, cx| {
                        if this.tree.tree_loading || this.explorer.people_lookup_loading {
                            return;
                        }
                        this.apply_root_from_settings(cx);
                    })),
                ),
            );

        let mut section = div()
            .flex()
            .flex_col()
            .gap_1()
            .child(self.render_settings_section_header(t.family_tree));

        if show_depth {
            section = section.child(self.render_settings_row(
                t.pedigree_depth,
                t.settings_pedigree_depth_desc,
                depth_control.into_any_element(),
                show_root,
            ));
        }

        if show_root {
            section = section.child(self.render_settings_row_stacked(
                t.root_person_id_label,
                t.settings_root_person_desc,
                root_control.into_any_element(),
                false,
            ));
        }

        Some(section.into_any_element())
    }

    pub(crate) fn render_settings_actions_panel(
        &self,
        root: &Entity<Self>,
        window: &mut Window,
        query: &str,
    ) -> Option<gpui::AnyElement> {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let people_lookup_loading = self.explorer.people_lookup_loading;
        let section_hit = self.settings_matches_query(query, &[t.section_actions]);
        let show_reload =
            section_hit || self.settings_matches_query(query, &[t.reload_people_list, t.settings_reload_people_desc]);
        let show_open_db = section_hit
            || self.settings_matches_query(
                query,
                &[t.settings_open_db_in_finder, t.settings_open_db_in_finder_desc],
            );
        let show_go_tree =
            section_hit || self.settings_matches_query(query, &[t.settings_go_to_tree, t.settings_go_to_tree_desc]);

        if !show_reload && !show_open_db && !show_go_tree {
            return None;
        }

        let reload_btn = div().flex().justify_end().child(
            button(
                theme,
                if people_lookup_loading {
                    t.reloading_people
                } else {
                    t.reload_people_list
                },
                ButtonVariant::Secondary,
                ControlSize::Sm,
                people_lookup_loading,
            )
            .id("reload_people_btn")
            .on_click(window.listener_for(root, |this, _, _, cx| {
                if this.explorer.people_lookup_loading {
                    return;
                }
                this.load_people_lookup_async(false, cx);
                let t2 = crate::gui::i18n::t(this.lang);
                this.set_info(t2.reloading_people);
                cx.notify();
            })),
        );

        let open_db_btn = div().flex().justify_end().child(
            button(
                theme,
                t.settings_open_db_in_finder,
                ButtonVariant::Secondary,
                ControlSize::Sm,
                false,
            )
            .id("open_db_finder_btn")
            .on_click(window.listener_for(root, |this, _, _, cx| {
                if let Some(parent) = this.db_path.parent() {
                    let _ = open::that_detached(parent);
                }
                cx.notify();
            })),
        );

        let go_tree_btn = div().flex().justify_end().child(
            button(
                theme,
                t.settings_go_to_tree,
                ButtonVariant::Primary,
                ControlSize::Sm,
                false,
            )
            .id("go_tree_btn")
            .on_click(window.listener_for(root, |this, _, _, cx| {
                this.handle_message(AppMessage::NavigateTo(View::Tree), cx);
            })),
        );

        let mut section = div()
            .flex()
            .flex_col()
            .gap_1()
            .child(self.render_settings_section_header(t.section_actions));

        if show_reload {
            section = section.child(self.render_settings_row(
                t.reload_people_list,
                t.settings_reload_people_desc,
                reload_btn.into_any_element(),
                show_open_db || show_go_tree,
            ));
        }

        if show_open_db {
            section = section.child(self.render_settings_row(
                t.settings_open_db_in_finder,
                t.settings_open_db_in_finder_desc,
                open_db_btn.into_any_element(),
                show_go_tree,
            ));
        }

        if show_go_tree {
            section = section.child(self.render_settings_row(
                t.settings_go_to_tree,
                t.settings_go_to_tree_desc,
                go_tree_btn.into_any_element(),
                false,
            ));
        }

        Some(section.into_any_element())
    }
}
