use super::*;

impl GpuiRoot {
    pub(crate) fn render_media_gallery(
        &self,
        detail: &familybook::db::person_detail::PersonDetail,
        cx: &mut gpui::Context<Self>,
    ) -> gpui::AnyElement {
        let theme = &self.theme;
        let reduce_fx = theme.reduce_effects;
        let t = i18n::t(self.lang);
        let fs_person_id = detail.person.person_id.clone();
        let is_local_person = crate::gui::is_local_person(&fs_person_id);
        let _fs_connected = self.fs.fs_connected;
        let syncing_ids = &self.sync.syncing_person_ids;
        {
            fn is_img(m: &familybook::db::media::MediaItemRow) -> bool {
                // Primary: role is the most reliable signal — set during sync from media type
                let role = m.media_role.as_deref().unwrap_or("");
                if role.contains("image") {
                    return true;
                }
                // Fallback: mime type or downloaded file extension
                let mime = m.mime_type.as_deref().unwrap_or("");
                if mime.starts_with("image/") {
                    return true;
                }
                if let Some(p) = m.local_path.as_deref() {
                    let lp: String = p.to_ascii_lowercase();
                    return lp.ends_with(".jpg")
                        || lp.ends_with(".jpeg")
                        || lp.ends_with(".png")
                        || lp.ends_with(".gif")
                        || lp.ends_with(".webp");
                }
                false
            }

            fn is_audio(m: &familybook::db::media::MediaItemRow) -> bool {
                let role = m.media_role.as_deref().unwrap_or("");
                let mime = m.mime_type.as_deref().unwrap_or("");
                role.contains("audio") || mime.starts_with("audio/")
            }

            fn is_video(m: &familybook::db::media::MediaItemRow) -> bool {
                let role = m.media_role.as_deref().unwrap_or("");
                let mime = m.mime_type.as_deref().unwrap_or("");
                role.contains("video") || mime.starts_with("video/")
            }

            #[allow(dead_code)]
            const IMG_COLS: usize = 3;
            const IMG_TILE: f32 = 130.0;
            #[allow(dead_code)]
            const TILE_GAP: f32 = 6.0;
            #[allow(dead_code)]
            const IMG_PAGE: usize = IMG_COLS * 4; // 12 per page

            // Deduplication: build ALL possible identity keys for each item and
            // skip the item if ANY key was already seen.  This prevents the same
            // asset from appearing twice when it has both a remote_url and a
            // local_path, or when it's referenced from both a memory and a source.
            let mut seen_media = std::collections::HashSet::<String>::new();
            let mut gallery_items: Vec<&familybook::db::media::MediaItemRow> = Vec::new();
            for m in self
                .explorer
                .person_media
                .iter()
                .filter(|m| m.media_role.as_deref().unwrap_or("") != "source_attachment")
            {
                let mut keys: Vec<String> = Vec::new();
                if let Some(s) = m
                    .remote_url
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    keys.push(format!("remote:{s}"));
                }
                if let Some(s) = m
                    .local_path
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    keys.push(format!("local:{s}"));
                }
                if let Some(s) = m
                    .memory_key
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    keys.push(format!("memory:{s}"));
                }
                if let Some(s) = m
                    .source_key
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    keys.push(format!("source:{s}"));
                }

                let new = keys
                    .iter()
                    .all(|k| !seen_media.contains(k));
                if new && !keys.is_empty() {
                    // New media: record ALL keys and add to gallery
                    for k in keys {
                        seen_media.insert(k);
                    }
                    gallery_items.push(m);
                }
            }

            let mut gallery = div().gap_2().flex().flex_wrap();

            if gallery_items.is_empty() {
                // Empty state: No gallery items found, show import button
                gallery = gallery
                    .h_full()
                    .w_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_4();

                let pid_import = fs_person_id.clone();

                gallery = gallery.child(
                    div()
                        .text_center()
                        .child(
                            div()
                                .text_lg()
                                .font_weight(gpui::FontWeight::BOLD)
                                .text_color(theme.tokens.colors.text.primary)
                                .child(t.media_no_items),
                        )
                        .child(
                            div()
                                .text_sm()
                                .text_color(theme.tokens.colors.text.secondary)
                                .child(t.media_import_file),
                        ),
                );

                if is_local_person {
                    gallery = gallery.child(
                        div()
                            .id("media_import_empty_btn")
                            .px_3()
                            .py_2()
                            .bg(theme.tokens.colors.status.info)
                            .text_sm()
                            .text_color(theme.tokens.colors.text.inverse)
                            .cursor_pointer()
                            .rounded(theme.corner(4.0))
                            .hover(|h| h.bg(theme.tokens.colors.status.info.opacity(0.8)))
                            .child(t.media_import_file)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.handle_message(
                                    MediaMsg::ImportLocalMediaFile(pid_import.clone()),
                                    cx,
                                );
                            })),
                    );
                }

                return gallery.into_any_element();
            }

            // Process gallery items
            for (idx, item) in gallery_items.iter().enumerate() {
                let _syncing = syncing_ids.contains(&fs_person_id);
                let mid = item.media_key.clone();
                let mid_select = mid.clone();
                let _mid_detail = mid.clone();
                let _pid = fs_person_id.clone();

                let mut card = div()
                    .id(gpui::ElementId::Name(format!("gallery_item_{idx}").into()))
                    .w(px(IMG_TILE))
                    .h(px(IMG_TILE))
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(theme.tokens.colors.bg.panel)
                    .rounded(theme.corner(6.0))
                    .overflow_hidden()
                    .cursor_pointer();

                if is_img(item) {
                    if let Some(remote) = item.remote_url.as_deref().filter(|s| !s.is_empty()) {
                        card = card.child(
                            img(SharedString::from(remote.to_string()))
                                .w(px(IMG_TILE))
                                .h(px(IMG_TILE))
                                .object_fit(gpui::ObjectFit::Cover),
                        );
                    } else if let Some(local) = item.local_path.as_deref().filter(|s| !s.is_empty())
                    {
                        card = card.child(
                            img(SharedString::from(local.to_string()))
                                .w(px(IMG_TILE))
                                .h(px(IMG_TILE))
                                .object_fit(gpui::ObjectFit::Cover),
                        );
                    } else {
                        card = card.child(
                            render_media_image_card(None, false, IMG_TILE, theme, t)
                        );
                    }
                } else if is_audio(item) {
                    card = card.child(
                        render_media_audio_card(
                            &item.media_key,
                            item.mime_type.as_deref().unwrap_or(""),
                            IMG_TILE,
                            theme,
                            None,
                        )
                    );
                } else if is_video(item) {
                    card = card.child(
                        render_media_video_card(
                            &item.media_key,
                            item.mime_type.as_deref().unwrap_or(""),
                            IMG_TILE,
                            theme,
                            None,
                        )
                    );
                } else {
                    card = card.child(
                        render_media_doc_card(
                            "📄",
                            "Doc",
                            theme.tokens.colors.bg.selected,
                            item.mime_type.as_deref().unwrap_or(""),
                            IMG_TILE,
                            theme,
                        )
                    );
                }

                // Delete button for locally imported items
                if item.local_path.is_some() && is_local_person {
                    let dpid = fs_person_id.clone();
                    let mkey_del = item.media_key.clone();

                    card = card.child(
                        div()
                            .absolute()
                            .inset_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(gpui::Hsla {
                                h: 0.0,
                                s: 0.0,
                                l: 0.0,
                                a: 0.0,
                            })
                            .hover(|h| {
                                h.bg(gpui::Hsla {
                                    h: 0.0,
                                    s: 0.0,
                                    l: 0.0,
                                    a: 0.5,
                                })
                            })
                            .child(
                                div()
                                    .id(gpui::ElementId::Name(format!("del_media_{}", mkey_del).into()))
                                    .bg(theme.tokens.colors.status.error)
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.inverse)
                                    .cursor_pointer()
                                    .rounded(theme.corner(3.0))
                                    .px_2()
                                    .py_1()
                                    .child("Eliminar")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.handle_message(
                                            MediaMsg::DeleteLocalMediaItem(
                                                dpid.clone(),
                                                mkey_del.clone(),
                                            ),
                                            cx,
                                        );
                                    })),
                            ),
                    );
                }

                card = card
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.handle_message(
                            AppMessage::SelectMedia(Some(mid_select.clone())),
                            cx,
                        );
                    }))
                    .hover(|h| h.bg(theme.tokens.colors.bg.hover));

                gallery = gallery.child(card);
            }

            // Add upload button if local person
            if is_local_person {
                let pid_import = fs_person_id.clone();

                let upload_btn = div()
                    .id("media_import_btn")
                    .w(px(IMG_TILE))
                    .h(px(IMG_TILE))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_2()
                    .bg(theme.tokens.colors.bg.panel)
                    .rounded(theme.corner(6.0))
                    .cursor_pointer()
                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                    .child(
                        div()
                            .text_2xl()
                            .text_color(theme.tokens.colors.text.secondary)
                            .child("⬆"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.secondary)
                            .child(t.media_import_file),
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.handle_message(
                            MediaMsg::ImportLocalMediaFile(pid_import.clone()),
                            cx,
                        );
                    }));

                gallery = gallery.child(upload_btn);
            }

            // ── Media blobs section (locally imported, stored as BLOB) ──
            for blob in &self.explorer.person_media_blobs {
                let mut blob_card = div()
                    .id(gpui::ElementId::Integer(blob.id as u64))
                    .w(px(IMG_TILE))
                    .h(px(IMG_TILE))
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(theme.tokens.colors.bg.panel)
                    .rounded(theme.corner(6.0))
                    .overflow_hidden();

                if viewer::is_image_blob(&blob.filename) {
                    blob_card = blob_card.child(
                        render_media_image_card(None, false, IMG_TILE, theme, t)
                    );
                } else if viewer::is_audio_blob(&blob.filename) {
                    blob_card = blob_card.child(
                        render_media_audio_card(
                            &blob.filename,
                            &blob.mime_type,
                            IMG_TILE,
                            theme,
                            None,
                        )
                    );
                } else if viewer::is_video_blob(&blob.filename) {
                    blob_card = blob_card.child(
                        render_media_video_card(
                            &blob.filename,
                            &blob.mime_type,
                            IMG_TILE,
                            theme,
                            None,
                        )
                    );
                } else {
                    blob_card = blob_card.child(
                        render_media_doc_card(
                            "📄",
                            "Doc",
                            theme.tokens.colors.bg.selected,
                            &blob.mime_type,
                            IMG_TILE,
                            theme,
                        )
                    );
                }

                let dpid = fs_person_id.clone();
                let dbid = blob.id;

                blob_card = blob_card.child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(gpui::Hsla {
                            h: 0.0,
                            s: 0.0,
                            l: 0.0,
                            a: 0.0,
                        })
                        .hover(|h| {
                            h.bg(gpui::Hsla {
                                h: 0.0,
                                s: 0.0,
                                l: 0.0,
                                a: 0.5,
                            })
                        })
                        .child(
                            div()
                                .id(gpui::ElementId::Integer(dbid as u64 + 1_000_000))
                                .bg(theme.tokens.colors.status.error)
                                .text_xs()
                                .text_color(theme.tokens.colors.text.inverse)
                                .cursor_pointer()
                                .rounded(theme.corner(3.0))
                                .px_2()
                                .py_1()
                                .child("Eliminar")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.handle_message(
                                        MediaMsg::ConfirmDeleteMediaBlob {
                                            person_id: dpid.clone(),
                                            blob_id: dbid,
                                        },
                                        cx,
                                    );
                                })),
                        ),
                );

                gallery = gallery.child(blob_card);
            }

            // ── Delete confirmation modal ──
            if let Some((dpid, dbid)) = &self.explorer.confirm_delete_media_blob {
                let dpid = dpid.clone();
                let dbid = *dbid;
                let blob_name = self
                    .explorer
                    .person_media_blobs
                    .iter()
                    .find(|b| b.id == dbid)
                    .map(|b| b.filename.clone())
                    .unwrap_or_else(|| format!("blob {dbid}"));
                let mut panel = div()
                    .absolute()
                    .bg(theme.tokens.colors.bg.app)
                    .border_1()
                    .border_color(theme.tokens.colors.border.default)
                    .rounded(theme.corner(8.0))
                    .p_3()
                    .gap_3()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .when(!reduce_fx, |d| d.shadow_md());

                panel = panel
                    .child(
                        div()
                            .id("blob_del_panel_inner")
                            .gap_3()
                            .on_click(cx.listener(|_, _, _, cx| cx.stop_propagation()))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(gpui::FontWeight::MEDIUM)
                                    .text_color(theme.tokens.colors.text.primary)
                                    .child("Eliminar archivo"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.secondary)
                                    .child(format!("¿Eliminar \"{blob_name}\" permanentemente?")),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap_2()
                                    .justify_end()
                                    .child(
                                        div()
                                            .id("blob_del_cancel")
                                            .px_3()
                                            .py_1()
                                            .border_1()
                                            .border_color(theme.tokens.colors.border.default)
                                            .bg(theme.tokens.colors.bg.app)
                                            .text_xs()
                                            .text_color(theme.tokens.colors.text.secondary)
                                            .cursor_pointer()
                                            .rounded(theme.corner(4.0))
                                            .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                            .child(t.cancel)
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.handle_message(
                                                    MediaMsg::DismissDeleteMediaBlobConfirm,
                                                    cx,
                                                );
                                            })),
                                    )
                                    .child(
                                        div()
                                            .id("blob_del_confirm")
                                            .px_3()
                                            .py_1()
                                            .bg(theme.tokens.colors.status.error)
                                            .text_xs()
                                            .text_color(theme.tokens.colors.text.inverse)
                                            .cursor_pointer()
                                            .rounded(theme.corner(4.0))
                                            .hover(|h| {
                                                h.bg(theme.tokens.colors.status.error.opacity(0.8))
                                            })
                                            .child("Eliminar")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.handle_message(
                                                    MediaMsg::ExecuteDeleteMediaBlob {
                                                        person_id: dpid.clone(),
                                                        blob_id: dbid.clone(),
                                                    },
                                                    cx,
                                                );
                                            })),
                                    ),
                            )
                    );

                    let backdrop = div()
                        .id("blob_del_backdrop")
                        .absolute()
                        .inset_0()
                        .bg(gpui::Hsla {
                            h: 0.0,
                            s: 0.0,
                            l: 0.0,
                            a: 0.4,
                        })
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.handle_message(MediaMsg::DismissDeleteMediaBlobConfirm, cx);
                        }));

                    // Append overlay to gallery (gallery has .relative() from its parent)
                    gallery = gallery.child(
                        div()
                            .absolute()
                            .inset_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(backdrop)
                            .child(div().relative().child(panel)),
                    );
                }

            gallery.into_any_element()
        }
    }
}
