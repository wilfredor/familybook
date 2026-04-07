//! Async handlers for person-sources CRUD (Fase 17).

use gpui::Context;

use super::GpuiRoot;
use super::messages::SourcesMsg;
use familybook::db;
use familybook::db::sources::SourceFormData;

impl GpuiRoot {
    /// Upsert a source and reload the person's source list.
    pub(crate) fn save_person_source(
        &mut self,
        person_id: String,
        source_key: String,
        form: SourceFormData,
        cx: &mut Context<Self>,
    ) {
        self.explorer.source_editor.error = None;
        let db_path = self.db_path.clone();
        let pid = person_id.clone();
        let sk = source_key.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = db::open_connection(&db_path)?;
                            db::sources::upsert_source(&conn, &pid, &sk, &form)?;
                            db::sources::list_sources(&conn, &pid)
                        })
                        .await;

                    this.update(&mut cx, |this, cx| match result {
                        Ok(sources) => {
                            this.explorer.person_sources = sources;
                            this.explorer.source_editor.open = false;
                            this.explorer.source_editor.editing_key = None;
                            this.mark_project_dirty();
                            cx.notify();
                        }
                        Err(e) => {
                            this.explorer.source_editor.error = Some(format!("{e:#}"));
                            cx.notify();
                        }
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    /// Delete a source and reload the list.
    pub(crate) fn delete_person_source(
        &mut self,
        person_id: String,
        source_key: String,
        cx: &mut Context<Self>,
    ) {
        let db_path = self.db_path.clone();
        let pid = person_id.clone();
        let sk = source_key.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = db::open_connection(&db_path)?;
                            db::sources::delete_source(&conn, &pid, &sk)?;
                            db::sources::list_sources(&conn, &pid)
                        })
                        .await;

                    this.update(&mut cx, |this, cx| match result {
                        Ok(sources) => {
                            this.explorer.person_sources = sources;
                            this.explorer.source_delete_confirm = None;
                            this.mark_project_dirty();
                            cx.notify();
                        }
                        Err(err) => {
                            this.set_error(format!("delete source: {err:#}"));
                            this.explorer.source_delete_confirm = None;
                            cx.notify();
                        }
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    /// Search the global source library.
    pub(crate) fn search_source_library(&mut self, query: String, cx: &mut Context<Self>) {
        let db_path = self.db_path.clone();
        let q = query.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = db::open_connection(&db_path)?;
                            db::sources::search_source_library(&conn, &q)
                        })
                        .await;

                    this.update(&mut cx, |this, cx| match result {
                        Ok(results) => {
                            this.handle_message(SourcesMsg::SourceLibraryResults(results), cx);
                        }
                        Err(e) => log::error!("search_source_library: {e:#}"),
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    /// Save the current source editor form to the global library.
    pub(crate) fn save_source_to_library(&mut self, cx: &mut Context<Self>) {
        let db_path = self.db_path.clone();
        let source_key = self
            .explorer
            .source_editor
            .editing_key
            .clone()
            .unwrap_or_else(|| {
                format!(
                    "lib-{}",
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_millis())
                        .unwrap_or(0)
                )
            });
        let form = self.collect_source_form(cx);
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = db::open_connection(&db_path)?;
                            db::sources::save_to_library(&conn, &source_key, &form)
                        })
                        .await;

                    this.update(&mut cx, |this, cx| {
                        this.explorer.source_editor.save_to_library_pending = false;
                        if let Err(e) = result {
                            this.explorer.source_editor.error = Some(format!("{e:#}"));
                        }
                        cx.notify();
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    /// Import a library entry's data into the source editor fields.
    pub(crate) fn import_library_entry(&mut self, library_key: String, cx: &mut Context<Self>) {
        let db_path = self.db_path.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let conn = db::open_connection(&db_path)?;
                            db::sources::load_library_entry(&conn, &library_key)
                        })
                        .await;

                    this.update(&mut cx, |this, cx| {
                        if let Ok(Some(form)) = result {
                            this.explorer
                                .source_editor
                                .title_input
                                .update(cx, |inp, _| inp.set_content(&form.title));
                            this.explorer
                                .source_editor
                                .author_input
                                .update(cx, |inp, _| inp.set_content(&form.author));
                            this.explorer
                                .source_editor
                                .publisher_input
                                .update(cx, |inp, _| inp.set_content(&form.publisher));
                            this.explorer
                                .source_editor
                                .url_input
                                .update(cx, |inp, _| inp.set_content(&form.url));
                            this.explorer
                                .source_editor
                                .repository_input
                                .update(cx, |inp, _| inp.set_content(&form.repository));
                            if !form.source_type.is_empty() {
                                this.explorer.source_editor.source_type = form.source_type;
                            }
                            if let Some(y) = form.year_published {
                                this.explorer
                                    .source_editor
                                    .year_input
                                    .update(cx, |inp, _| inp.set_content(&y.to_string()));
                            }
                        }
                        cx.notify();
                    })
                    .ok();
                }
            },
        )
        .detach();
    }

    /// Collect the current source editor form into a `SourceFormData`.
    pub(crate) fn collect_source_form(&self, cx: &mut Context<Self>) -> SourceFormData {
        let ed = &self.explorer.source_editor;
        let year: Option<i64> = ed.year_input.read(cx).content().parse().ok();
        SourceFormData {
            title: ed.title_input.read(cx).content().to_string(),
            source_type: ed.source_type.clone(),
            author: ed.author_input.read(cx).content().to_string(),
            publisher: ed.publisher_input.read(cx).content().to_string(),
            year_published: year,
            url: ed.url_input.read(cx).content().to_string(),
            page_reference: ed.page_input.read(cx).content().to_string(),
            repository: ed.repository_input.read(cx).content().to_string(),
            date_accessed: ed.date_accessed_input.read(cx).content().to_string(),
            confidence: ed.confidence.clone(),
            notes: ed.notes_input.read(cx).content().to_string(),
            citation: String::new(),
        }
    }
}
