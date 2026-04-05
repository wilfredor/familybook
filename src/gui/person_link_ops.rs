use super::*;

impl GpuiRoot {
    pub(crate) fn do_link_existing_person(&mut self, related_pid: String, cx: &mut Context<Self>) {
        let Some(mode) = self.rel_link.mode.take() else {
            return;
        };

        let draft = match mode.link_type.as_str() {
            "parent" => RelationshipDraft {
                // parent → child: person1=parent, person2=child actual
                relationship_type: RelationshipType::ParentChild,
                person1_id: related_pid.clone(),
                person2_id: mode.current_pid.clone(),
                facts: vec![],
                notes: vec![],
                source_keys: vec![],
            },
            "child" => RelationshipDraft {
                // parent → child: person1=actual, person2=child
                relationship_type: RelationshipType::ParentChild,
                person1_id: mode.current_pid.clone(),
                person2_id: related_pid.clone(),
                facts: vec![],
                notes: vec![],
                source_keys: vec![],
            },
            _ => RelationshipDraft {
                // spouse (bidireccional)
                relationship_type: RelationshipType::Couple,
                person1_id: mode.current_pid.clone(),
                person2_id: related_pid.clone(),
                facts: vec![],
                notes: vec![],
                source_keys: vec![],
            },
        };

        let current_pid = mode.current_pid.clone();
        let result = (|| -> anyhow::Result<()> {
            let conn = db::open_connection(&self.db_path)?;
            db::relationships::create_relationship_typed(&conn, &draft)
        })();

        self.rel_link.input.update(cx, |i, _| i.clear());

        match result {
            Ok(()) => {
                self.mark_project_dirty();
                self.set_info(format!(
                    "Link from {} created with {}",
                    mode.link_type_label, related_pid
                ));
                self.load_person_detail_for_id(current_pid, cx);
            }
            Err(err) => {
                self.set_error(format!("Error linking: {err:#}"));
                cx.notify();
            }
        }
    }

    pub(crate) fn open_rel_link_mode(
        &mut self,
        current_pid: String,
        link_type: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.rel_link.mode = Some(crate::gui::RelLinkMode {
            current_pid,
            link_type: link_type.to_string(),
            link_type_label: link_type.to_string(),
        });
        let fh = self.rel_link.input.read(cx).focus_handle.clone();
        window.focus(&fh);
        cx.notify();
    }

    /// Returns the filtered list of link candidates for relationship linking.
    ///
    /// Excludes the current person, already-linked relatives, and applies a
    /// case-insensitive text search over name and person_id.
    pub(crate) fn link_candidates_for(
        &self,
        current_pid: &str,
        detail: &familybook::db::person_detail::PersonDetail,
        search: &str,
    ) -> Vec<familybook::db::people::PersonLookupRow> {
        if search.is_empty() {
            return vec![];
        }
        let already_linked_ids: std::collections::HashSet<String> = detail
            .grouped_relationships
            .values()
            .flat_map(|v| v.iter().map(|r| r.related_person_id.clone()))
            .collect();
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
                    .contains(search)
                    || p.person_id.to_lowercase().contains(search)
            })
            .take(8)
            .cloned()
            .collect()
    }
}
