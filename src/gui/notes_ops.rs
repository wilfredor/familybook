//! Async handlers for person-notes CRUD (Fase 16).

use gpui::Context;

use super::GpuiRoot;
use familybook::db;

impl GpuiRoot {
    /// Save (upsert) a note and reload the person's note list.
    pub(crate) fn save_person_note(
        &mut self,
        person_id: String,
        note_key: String,
        subject: String,
        body: String,
        note_type: String,
        cx: &mut Context<Self>,
    ) {
        // Clear any previous editor error.
        self.explorer.note_editor.error = None;
        let db_path = self.db_path.clone();
        let pid = person_id.clone();
        let nk = note_key.clone();
        let subj = subject.clone();
        let bd = body.clone();
        let nt = note_type.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = db::open_connection(&db_path)?;
                            db::notes::upsert_note(&conn, &pid, &nk, &subj, &bd, &nt)?;
                            // Reload notes for the person.
                            db::notes::list_notes(&conn, &pid)
                        })
                        .await;

                    this.update(&mut cx, |this, cx| match result {
                        Ok(notes) => {
                            this.explorer.person_notes = notes;
                            this.explorer.note_editor.open = false;
                            this.explorer.note_editor.editing_key = None;
                            this.mark_project_dirty();
                            cx.notify();
                        }
                        Err(e) => {
                            this.explorer.note_editor.error = Some(format!("{e:#}"));
                            cx.notify();
                        }
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    /// Delete a note and reload the person's note list.
    pub(crate) fn delete_person_note(
        &mut self,
        person_id: String,
        note_key: String,
        cx: &mut Context<Self>,
    ) {
        let db_path = self.db_path.clone();
        let pid = person_id.clone();
        let nk = note_key.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = db::open_connection(&db_path)?;
                            db::notes::delete_note(&conn, &pid, &nk)?;
                            db::notes::list_notes(&conn, &pid)
                        })
                        .await;

                    this.update(&mut cx, |this, cx| match result {
                        Ok(notes) => {
                            this.explorer.person_notes = notes;
                            this.explorer.note_delete_confirm = None;
                            this.mark_project_dirty();
                            cx.notify();
                        }
                        Err(err) => {
                            this.set_error(format!("delete note: {err:#}"));
                            this.explorer.note_delete_confirm = None;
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
