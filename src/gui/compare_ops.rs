use gpui::Context;

use familybook::db;

use crate::gui::state::dna_state::CompareSegmentRow;
use crate::gui::{GpuiRoot, messages::AppMessage};

impl GpuiRoot {
    /// Reload segments for all kits currently in `compare_ui.kits`.
    pub(crate) fn reload_compare_segments(&mut self, cx: &mut Context<Self>) {
        if self.dna.compare_ui.kits.is_empty() {
            self.dna.compare_ui.segments.clear();
            cx.notify();
            return;
        }

        self.dna.compare_ui.loading = true;
        cx.notify();

        let db_path = self.db_path.clone();
        let person_ids = self.dna.compare_ui.kits.clone();

        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = db::open_connection(&db_path)?;
                            // Build IN (?,?,…) placeholder
                            let placeholders: String = person_ids
                                .iter()
                                .enumerate()
                                .map(|(i, _)| format!("?{}", i + 1))
                                .collect::<Vec<_>>()
                                .join(", ");
                            let sql = format!(
                                "SELECT person_id, chromosome, start_pos, end_pos,
                                        COALESCE(centimorgans, 0.0), match_name, branch_side
                                   FROM dna_segments
                                  WHERE person_id IN ({placeholders})
                               ORDER BY chromosome, start_pos"
                            );
                            let mut stmt = conn.prepare(&sql)?;
                            let params: Vec<Box<dyn rusqlite::types::ToSql>> = person_ids
                                .iter()
                                .map(|s| Box::new(s.clone()) as Box<dyn rusqlite::types::ToSql>)
                                .collect();
                            let params_refs: Vec<&dyn rusqlite::types::ToSql> =
                                params.iter().map(|b| b.as_ref()).collect();
                            let rows = stmt.query_map(params_refs.as_slice(), |row| {
                                Ok(CompareSegmentRow {
                                    person_id: row.get(0)?,
                                    chromosome: row.get(1)?,
                                    start_pos: row.get(2)?,
                                    end_pos: row.get(3)?,
                                    centimorgans: row.get(4)?,
                                    match_name: row.get(5)?,
                                    branch_side: row.get(6)?,
                                })
                            })?;
                            rows.collect::<Result<Vec<_>, _>>()
                                .map_err(anyhow::Error::from)
                        })
                        .await;

                    this.update(&mut cx, |root, cx| match result {
                        Ok(segs) => root.handle_message(AppMessage::CompareKitsLoaded(segs), cx),
                        Err(e) => {
                            root.dna.compare_ui.loading = false;
                            root.set_error(format!("compare segments: {e:#}"));
                            cx.notify();
                        }
                    })
                    .ok();
                }
            },
        )
        .detach();
    }
}
