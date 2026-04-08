use super::*;

impl GpuiRoot {
    pub(crate) fn render_person_rels_col(
        &self,
        detail: &familybook::db::person_detail::PersonDetail,
        cx: &mut gpui::Context<Self>,
    ) -> gpui::Div {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let fs_person_id = detail.person.person_id.clone();
        let is_local_person = crate::gui::is_local_person(&fs_person_id);
        let _fs_connected = self.fs.fs_connected;
        let _is_stub = !is_local_person
            && (detail.person.is_stub == 1 || detail.person.last_fetched_at.is_none());
        let _name = detail
            .person
            .name
            .clone()
            .unwrap_or_else(|| fs_person_id.clone());
        let _spinner_frame = crate::gui::SPINNER_FRAMES
            [(self.sync.progress_completed as usize) % crate::gui::SPINNER_FRAMES.len()];
        let _syncing_ids = &self.sync.syncing_person_ids;
        // ── Relationship ──────────────────────────────────────────────────────
        let current_pid = fs_person_id.clone();

        // Estado de autocomplete "Vincular existente"
        let _rel_link_mode_clone = self.rel_link.mode.clone();
        let link_search = self.rel_link.input.read(cx).content().to_lowercase();
        let _rel_link_input_entity = self.rel_link.input.clone();
        // IDs ya vinculados (excluidos de candidatos)
        let already_linked_ids: std::collections::HashSet<String> = detail
            .grouped_relationships
            .values()
            .flat_map(|v| v.iter().map(|r| r.related_person_id.clone()))
            .collect();
        // Candidatos filtrados del lookup (solo si hay texto buscado)
        let _link_candidates: Vec<familybook::db::people::PersonLookupRow> =
            if link_search.is_empty() {
                vec![]
            } else {
                self.explorer
                    .person_lookup
                    .iter()
                    .filter(|p| p.person_id != current_pid)
                    .filter(|p| !already_linked_ids.contains(&p.person_id))
                    .filter(|p| {
                        p.name
                            .as_deref()
                            .unwrap_or("")
                            .to_lowercase()
                            .contains(&link_search)
                            || p.person_id.to_lowercase().contains(&link_search)
                    })
                    .take(8)
                    .cloned()
                    .collect()
            };

        let mut rels_col = div()
            .p_3()
            .bg(theme.tokens.colors.bg.panel)
            .border_color(theme.tokens.colors.border.default)
            .mb_2()
            .flex()
            .flex_col()
            .gap_2();

        // Section header
        rels_col = rels_col.child(
            div().flex().items_center().justify_between().child(
                div()
                    .text_sm()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(theme.tokens.colors.text.secondary)
                    .child(t.relationship_label),
            ),
        );

        rels_col = rels_col.child(self.render_rels_mini_graph(detail, cx));
        rels_col = rels_col.child(self.render_rels_parents_section(detail, cx));
        rels_col = rels_col.child(self.render_rels_siblings_section(cx));
        rels_col = rels_col.child(self.render_rels_spouses_section(detail, cx));
        rels_col = rels_col.child(self.render_rels_children_section(detail, cx));
        rels_col
    }
}
