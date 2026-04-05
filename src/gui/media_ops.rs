use super::*;

impl GpuiRoot {
    /// Async file picker → insert local media item for `person_id`.
    pub(crate) fn import_local_media_file(&mut self, person_id: String, cx: &mut Context<Self>) {
        let db_path = self.db_path.clone();
        cx.spawn(move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
                let path = rfd::AsyncFileDialog::new()
                    .add_filter(
                        "Media (images, documents, audio, video)",
                        &[
                            "jpg", "jpeg", "png", "gif", "webp", "heic",
                            "pdf", "doc", "docx", "txt",
                            "mp3", "m4a", "wav", "ogg",
                            "mp4", "mov", "avi",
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

                        let (media_role, mime_type) = match ext.as_str() {
                            "jpg" | "jpeg" => ("image", "image/jpeg"),
                            "png" => ("image", "image/png"),
                            "gif" => ("image", "image/gif"),
                            "webp" => ("image", "image/webp"),
                            "heic" => ("image", "image/heic"),
                            "pdf" => ("document", "application/pdf"),
                            "doc" | "docx" => ("document", "application/msword"),
                            "txt" => ("document", "text/plain"),
                            "mp3" => ("audio", "audio/mpeg"),
                            "m4a" => ("audio", "audio/mp4"),
                            "wav" => ("audio", "audio/wav"),
                            "ogg" => ("audio", "audio/ogg"),
                            "mp4" => ("video", "video/mp4"),
                            "mov" => ("video", "video/quicktime"),
                            "avi" => ("video", "video/avi"),
                            _ => ("document", "application/octet-stream"),
                        };

                        let title = path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .map(|s| s.to_string());

                        let path_str = path.to_string_lossy().to_string();
                        let conn = familybook::db::open_connection(&db_path)?;
                        familybook::db::media::insert_local_media_item(
                            &conn,
                            &person_id,
                            &path_str,
                            title.as_deref(),
                            Some(mime_type),
                            media_role,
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
        })
        .detach();
    }

    /// Delete a locally added media item and refresh the person detail.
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
}
