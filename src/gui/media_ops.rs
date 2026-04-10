use super::*;

impl GpuiRoot {
    /// Async file picker → read file bytes → store as BLOB in `media_blobs`.
    pub(crate) fn import_local_media_file(&mut self, person_id: String, cx: &mut Context<Self>) {
        let db_path = self.db_path.clone();
        cx.spawn(
            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                let mut cx = cx.clone();
                async move {
                    let path = rfd::AsyncFileDialog::new()
                        .add_filter(
                            "Media (images, documents, audio)",
                            &[
                                "jpg", "jpeg", "png", "gif", "webp", "heic",
                                "pdf", "doc", "docx", "txt",
                                "mp3", "m4a", "wav", "aac",
                            ],
                        )
                        .pick_file()
                        .await
                        .map(|h| h.path().to_owned());

                    let Some(path) = path else { return };

                    let result = cx
                        .background_executor()
                        .spawn(async move {
                            let ext = path
                                .extension()
                                .and_then(|e| e.to_str())
                                .unwrap_or("")
                                .to_ascii_lowercase();

                            let mime_type = match ext.as_str() {
                                "jpg" | "jpeg" => "image/jpeg",
                                "png" => "image/png",
                                "gif" => "image/gif",
                                "webp" => "image/webp",
                                "heic" => "image/heic",
                                "pdf" => "application/pdf",
                                "doc" | "docx" => "application/msword",
                                "txt" => "text/plain",
                                "mp3" => "audio/mpeg",
                                "m4a" | "aac" => "audio/mp4",
                                "wav" => "audio/wav",
                                _ => "application/octet-stream",
                            };

                            let filename = path
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or("media")
                                .to_string();

                            let data = std::fs::read(&path)
                                .map_err(|e| anyhow::anyhow!("read file: {e}"))?;

                            let conn = familybook::db::open_connection(&db_path)?;
                            familybook::db::media_blobs::insert_media_blob(
                                &conn, &person_id, &filename, mime_type, &data,
                            )?;
                            anyhow::Ok(person_id)
                        })
                        .await;

                    let _ = this.update(&mut cx, |root, cx| match result {
                        Ok(pid) => {
                            root.mark_project_dirty();
                            root.load_person_detail_for_id(pid, cx);
                        }
                        Err(e) => {
                            root.set_error(format!("import media: {e:#}"));
                            cx.notify();
                        }
                    });
                }
            },
        )
        .detach();
    }

    /// Delete a locally added media item (legacy media_items table).
    pub(crate) fn delete_local_media_item(
        &mut self,
        person_id: String,
        media_key: String,
        cx: &mut Context<Self>,
    ) {
        match familybook::db::open_connection(&self.db_path)
            .and_then(|conn| familybook::db::media::delete_local_media_item(&conn, &media_key))
        {
            Ok(()) => {
                self.mark_project_dirty();
                self.load_person_detail_for_id(person_id, cx);
            }
            Err(e) => {
                self.set_error(format!("delete media: {e:#}"));
                cx.notify();
            }
        }
    }

    /// Execute deletion of a media blob (BLOB table) and refresh.
    pub(crate) fn execute_delete_media_blob(
        &mut self,
        person_id: String,
        blob_id: i64,
        cx: &mut Context<Self>,
    ) {
        // If this blob was the portrait, clear it first.
        if self.explorer.profile_blob_id == Some(blob_id) {
            if let Err(e) = familybook::db::open_connection(&self.db_path).and_then(|conn| {
                familybook::db::media_blobs::set_portrait_blob(&conn, &person_id, None)
            }) {
                log::warn!("failed to clear portrait blob before delete: {e:#}");
            }
        }
        self.explorer.confirm_delete_media_blob = None;
        match familybook::db::open_connection(&self.db_path)
            .and_then(|conn| familybook::db::media_blobs::delete_media_blob(&conn, blob_id))
        {
            Ok(()) => {
                self.mark_project_dirty();
                self.load_person_detail_for_id(person_id, cx);
            }
            Err(e) => {
                self.set_error(format!("delete media blob: {e:#}"));
                cx.notify();
            }
        }
    }

    /// Set a blob as the person's profile portrait.
    pub(crate) fn set_profile_media(
        &mut self,
        person_id: String,
        blob_id: i64,
        cx: &mut Context<Self>,
    ) {
        match familybook::db::open_connection(&self.db_path).and_then(|conn| {
            familybook::db::media_blobs::set_portrait_blob(&conn, &person_id, Some(blob_id))
        }) {
            Ok(()) => {
                self.mark_project_dirty();
                self.load_person_detail_for_id(person_id, cx);
            }
            Err(e) => {
                self.set_error(format!("set profile media: {e:#}"));
                cx.notify();
            }
        }
    }

    /// Clear the person's profile portrait blob.
    pub(crate) fn clear_profile_media(&mut self, person_id: String, cx: &mut Context<Self>) {
        match familybook::db::open_connection(&self.db_path).and_then(|conn| {
            familybook::db::media_blobs::set_portrait_blob(&conn, &person_id, None)
        }) {
            Ok(()) => {
                self.mark_project_dirty();
                self.load_person_detail_for_id(person_id, cx);
            }
            Err(e) => {
                self.set_error(format!("clear profile media: {e:#}"));
                cx.notify();
            }
        }
    }

    /// Create a source_library entry from a media blob.
    pub(crate) fn promote_media_to_source(
        &mut self,
        person_id: String,
        blob_id: i64,
        cx: &mut Context<Self>,
    ) {
        let blob = self
            .explorer
            .person_media_blobs
            .iter()
            .find(|b| b.id == blob_id)
            .cloned();
        let Some(blob) = blob else { return };

        let db_path = self.db_path.clone();
        let now = familybook::db::events::utc_now();
        let library_key = format!(
            "media-blob-{blob_id}-{}",
            now.replace([':', '-', 'T', 'Z', '.'], "")
        );
        let title = blob.filename.clone();

        match familybook::db::open_connection(&db_path).and_then(|conn| {
            conn.execute(
                "INSERT OR IGNORE INTO source_library
                    (library_key, title, source_type, created_at, updated_at)
                 VALUES (?1, ?2, 'media', ?3, ?3)",
                rusqlite::params![library_key, title, now],
            )?;
            // Link to person
            let source_key = format!("src-{}", library_key);
            conn.execute(
                "INSERT OR IGNORE INTO person_sources
                    (person_id, source_key, title, source_type, updated_at)
                 VALUES (?1, ?2, ?3, 'media', ?4)",
                rusqlite::params![person_id, source_key, title, now],
            )?;
            anyhow::Ok(())
        }) {
            Ok(()) => {
                self.mark_project_dirty();
                self.load_person_detail_for_id(person_id, cx);
            }
            Err(e) => {
                self.set_error(format!("promote media to source: {e:#}"));
                cx.notify();
            }
        }
    }

    /// Extract a blob to temp and open with the system default app.
    pub(crate) fn open_media_blob(
        &mut self,
        _person_id: String,
        blob_id: i64,
        cx: &mut Context<Self>,
    ) {
        // Check if already in cache
        if let Some(path) = self.explorer.media_blob_cache.get(&blob_id) {
            if let Err(e) = open::that_detached(path) {
                log::warn!("failed to open media blob in OS: {e:#}");
            }
            return;
        }
        // Need to extract
        let blob = self
            .explorer
            .person_media_blobs
            .iter()
            .find(|b| b.id == blob_id)
            .cloned();
        let Some(blob) = blob else { return };
        match familybook::db::open_connection(&self.db_path).and_then(|conn| {
            familybook::db::media_blobs::extract_blob_to_temp(
                &conn,
                blob_id,
                &blob.filename,
                &self.db_path,
            )
        }) {
            Ok(path) => {
                self.explorer.media_blob_cache.insert(blob_id, path.clone());
                cx.notify();
                if let Err(e) = open::that_detached(&path) {
                    log::warn!("failed to open extracted media blob in OS: {e:#}");
                }
            }
            Err(e) => {
                self.set_error(format!("open media blob: {e:#}"));
                cx.notify();
            }
        }
    }

    /// Open the blob metadata editor for a given blob.
    pub(crate) fn open_edit_blob_meta(
        &mut self,
        person_id: String,
        blob_id: i64,
        cx: &mut Context<Self>,
    ) {
        let blob = self.explorer.person_media_blobs.iter().find(|b| b.id == blob_id).cloned();
        let Some(blob) = blob else { return };

        let title_val = blob.title.clone().unwrap_or_default();
        let desc_val = blob.description.clone().unwrap_or_default();
        let date_val = blob.capture_date.clone().unwrap_or_default();
        let title_input = cx.new(|cx| GpuiTextInput::new(cx, &title_val));
        let description_input = cx.new(|cx| GpuiTextInput::new(cx, &desc_val));
        let date_input = cx.new(|cx| GpuiTextInput::new(cx, &date_val));

        self.explorer.editing_blob_meta = Some(
            crate::gui::state::explorer_state::BlobMetaEditor {
                person_id,
                blob_id,
                title_input,
                description_input,
                date_input,
            },
        );
        cx.notify();
    }

    /// Persist blob metadata edits to DB.
    pub(crate) fn save_blob_meta(
        &mut self,
        person_id: String,
        blob_id: i64,
        title: String,
        description: String,
        capture_date: String,
        cx: &mut Context<Self>,
    ) {
        let db_path = self.db_path.clone();
        let t = if title.trim().is_empty() { None } else { Some(title.trim().to_string()) };
        let d = if description.trim().is_empty() { None } else { Some(description.trim().to_string()) };
        let dt = if capture_date.trim().is_empty() { None } else { Some(capture_date.trim().to_string()) };

        match familybook::db::open_connection(&db_path).and_then(|conn| {
            familybook::db::media_blobs::update_media_blob_meta(
                &conn, blob_id,
                t.as_deref(), d.as_deref(), dt.as_deref(),
            )
        }) {
            Ok(()) => {
                self.mark_project_dirty();
                self.explorer.editing_blob_meta = None;
                self.load_person_detail_for_id(person_id, cx);
            }
            Err(e) => {
                self.set_error(format!("save blob meta: {e:#}"));
                cx.notify();
            }
        }
    }

    /// Pre-extract image blobs to temp files for gallery previews.
    pub(crate) fn warm_image_blob_previews(&mut self, cx: &mut Context<Self>) {
        let image_blobs: Vec<(i64, String)> = self.explorer.person_media_blobs
            .iter()
            .filter(|b| b.is_image())
            .filter(|b| !self.explorer.media_blob_cache.contains_key(&b.id))
            .map(|b| (b.id, b.filename.clone()))
            .collect();

        if image_blobs.is_empty() { return; }

        let db_path = self.db_path.clone();
        cx.spawn(move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
                let results = cx.background_executor().spawn(async move {
                    let conn = familybook::db::open_connection(&db_path)?;
                    let mut out = Vec::new();
                    for (id, filename) in image_blobs {
                        if let Ok(path) = familybook::db::media_blobs::extract_blob_to_temp(
                            &conn, id, &filename, db_path.as_path(),
                        ) {
                            out.push((id, path));
                        }
                    }
                    anyhow::Ok(out)
                }).await;

                if let Ok(paths) = results {
                    let _ = this.update(&mut cx, |root, cx| {
                        for (id, path) in paths {
                            root.explorer.media_blob_cache.insert(id, path);
                        }
                        cx.notify();
                    });
                }
            }
        }).detach();
    }
}
