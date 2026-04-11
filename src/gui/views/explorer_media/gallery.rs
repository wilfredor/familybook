use super::*;
use crate::gui::ui::buttons::{button, ButtonVariant, ControlSize};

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
        let current_profile_blob_id = self.explorer.profile_blob_id;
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

            // Colors matching notes/sources section style
            let c_border  = theme.tokens.colors.border.default;
            let c_muted   = theme.tokens.colors.text.muted;
            let c_dis     = theme.tokens.colors.text.disabled;

            let is_win95 = theme.mode == crate::gui::theme::ThemeMode::Win95;
            let bevel = &theme.tokens.colors.bevel;

            let total_media = gallery_items.len() + self.explorer.person_media_blobs.len();
            let pid_import_hdr = fs_person_id.clone();

            // ── Section container (same pattern as notes/sources) ──
            let mut section = {
                use crate::gui::theme::apply_raised_bevel_w95;
                let base = div()
                    .p_3()
                    .bg(if is_win95 { bevel.face } else { theme.tokens.colors.bg.panel })
                    .border_color(c_border)
                    .mb_2()
                    .flex()
                    .flex_col()
                    .gap_1();
                if is_win95 { apply_raised_bevel_w95(base, bevel) } else { base }
            };

            // Section header row: title + count badge + import button
            section = section.child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .mb_1()
                    .child(
                        div()
                            .flex_1()
                            .text_sm()
                            .text_color(c_muted)
                            .child(t.media_gallery),
                    )
                    .when(total_media > 0, |d| {
                        d.child(
                            div()
                                .px_1()
                                .rounded(theme.corner(3.0))
                                .bg(c_border)
                                .text_size(px(9.0))
                                .text_color(c_dis)
                                .child(format!("{total_media}")),
                        )
                    })
                    .child(
                        button(theme, t.media_import_file, ButtonVariant::Subtle, ControlSize::Xs, false)
                            .id("media_import_header_btn")
                            .cursor_pointer()
                            .on_mouse_down(
                                gpui::MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    this.handle_message(
                                        MediaMsg::ImportLocalMediaFile(pid_import_hdr.clone()),
                                        cx,
                                    );
                                }),
                            ),
                    ),
            );

            if gallery_items.is_empty() && self.explorer.person_media_blobs.is_empty() {
                section = section.child(
                    div().py_2().text_xs().text_color(c_dis).child(t.media_no_items)
                );
                return section.into_any_element();
            }

            let mut gallery = div().gap_2().flex().flex_wrap().relative();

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

            // ── Media blobs section (locally imported, stored as BLOB) ──
            for blob in &self.explorer.person_media_blobs {
                let is_profile_blob = current_profile_blob_id == Some(blob.id);
                let cached_path = self.explorer.media_blob_cache.get(&blob.id)
                    .map(|p| p.to_string_lossy().to_string());
                let mut blob_card = div()
                    .id(gpui::ElementId::Integer(blob.id as u64))
                    .w(px(IMG_TILE))
                    .h(px(IMG_TILE))
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(theme.tokens.colors.bg.panel)
                    .border_2()
                    .border_color(if is_profile_blob {
                        theme.tokens.colors.accent.default
                    } else {
                        gpui::Hsla { h: 0.0, s: 0.0, l: 0.0, a: 0.0 }
                    })
                    .rounded(theme.corner(6.0))
                    .overflow_hidden();

                if viewer::is_image_blob(&blob.filename) {
                    if let Some(ref path) = cached_path {
                        // Real image preview from extracted temp file
                        blob_card = blob_card.child(
                            gpui::img(gpui::SharedString::from(path.clone()))
                                .w(px(IMG_TILE))
                                .h(px(IMG_TILE))
                                .object_fit(gpui::ObjectFit::Cover),
                        );
                    } else {
                        blob_card = blob_card.child(
                            render_media_image_card(None, false, IMG_TILE, theme, t)
                        );
                    }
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
                let dpid_profile = fs_person_id.clone();
                let dpid_open = fs_person_id.clone();
                let dpid_meta = fs_person_id.clone();
                let dbid = blob.id;
                let is_img_blob = viewer::is_image_blob(&blob.filename);
                // Label for tile: title if set, else filename (truncated)
                let tile_label = blob.title.as_deref()
                    .unwrap_or(&blob.filename)
                    .chars().take(20).collect::<String>();

                blob_card = blob_card.child(
                    // Bottom label strip showing title/filename
                    div()
                        .absolute()
                        .bottom_0()
                        .left_0()
                        .right_0()
                        .px_1()
                        .py_0p5()
                        .bg(gpui::Hsla { h: 0.0, s: 0.0, l: 0.0, a: 0.55 })
                        .text_size(px(9.0))
                        .text_color(gpui::Hsla { h: 0.0, s: 0.0, l: 1.0, a: 1.0 })
                        .child(tile_label),
                );

                blob_card = blob_card.child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap_1()
                        .bg(gpui::Hsla { h: 0.0, s: 0.0, l: 0.0, a: 0.0 })
                        .hover(|h| h.bg(gpui::Hsla { h: 0.0, s: 0.0, l: 0.0, a: 0.55 }))
                        // "Abrir" button
                        .child(
                            div()
                                .id(gpui::ElementId::Integer(dbid as u64 + 3_000_000))
                                .bg(theme.tokens.colors.bg.panel.opacity(0.85))
                                .text_xs()
                                .text_color(theme.tokens.colors.text.primary)
                                .cursor_pointer()
                                .rounded(theme.corner(3.0))
                                .px_2().py_1()
                                .child("Abrir")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.handle_message(
                                        AppMessage::Media(MediaMsg::OpenMediaBlob {
                                            person_id: dpid_open.clone(),
                                            blob_id: dbid,
                                        }),
                                        cx,
                                    );
                                })),
                        )
                        // "Descripción" button
                        .child(
                            div()
                                .id(gpui::ElementId::Integer(dbid as u64 + 4_000_000))
                                .bg(theme.tokens.colors.bg.panel.opacity(0.85))
                                .text_xs()
                                .text_color(theme.tokens.colors.text.primary)
                                .cursor_pointer()
                                .rounded(theme.corner(3.0))
                                .px_2().py_1()
                                .child("Descripción")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.handle_message(
                                        AppMessage::Media(MediaMsg::OpenEditBlobMeta {
                                            person_id: dpid_meta.clone(),
                                            blob_id: dbid,
                                        }),
                                        cx,
                                    );
                                })),
                        )
                        // Profile button (images only)
                        .when(is_img_blob, |s| {
                            let label = if is_profile_blob { t.media_is_profile } else { t.media_set_profile };
                            s.child(
                                div()
                                    .id(gpui::ElementId::Integer(dbid as u64 + 2_000_000))
                                    .bg(if is_profile_blob {
                                        theme.tokens.colors.accent.default.opacity(0.9)
                                    } else {
                                        theme.tokens.colors.bg.panel.opacity(0.85)
                                    })
                                    .text_xs()
                                    .text_color(if is_profile_blob {
                                        theme.tokens.colors.text.inverse
                                    } else {
                                        theme.tokens.colors.text.primary
                                    })
                                    .cursor_pointer()
                                    .rounded(theme.corner(3.0))
                                    .px_2().py_1()
                                    .child(label)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if is_profile_blob {
                                            this.handle_message(
                                                AppMessage::Media(MediaMsg::ClearProfileMedia { person_id: dpid_profile.clone() }),
                                                cx,
                                            );
                                        } else {
                                            this.handle_message(
                                                AppMessage::Media(MediaMsg::SetProfileMedia {
                                                    person_id: dpid_profile.clone(),
                                                    blob_id: dbid,
                                                }),
                                                cx,
                                            );
                                        }
                                    })),
                            )
                        })
                        // "Eliminar" button
                        .child(
                            div()
                                .id(gpui::ElementId::Integer(dbid as u64 + 1_000_000))
                                .bg(theme.tokens.colors.status.error.opacity(0.9))
                                .text_xs()
                                .text_color(theme.tokens.colors.text.inverse)
                                .cursor_pointer()
                                .rounded(theme.corner(3.0))
                                .px_2().py_1()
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

            // ── Metadata editor overlay ──
            if let Some(editor) = &self.explorer.editing_blob_meta {
                let blob_name = self.explorer.person_media_blobs
                    .iter().find(|b| b.id == editor.blob_id)
                    .map(|b| b.filename.clone())
                    .unwrap_or_default();
                let epid = editor.person_id.clone();
                let ebid = editor.blob_id;
                let title_el = editor.title_input.clone();
                let desc_el  = editor.description_input.clone();
                let date_el  = editor.date_input.clone();
                let title_rd = editor.title_input.read(cx).content().to_string();
                let desc_rd  = editor.description_input.read(cx).content().to_string();
                let date_rd  = editor.date_input.read(cx).content().to_string();

                let meta_panel = div()
                    .w(px(320.0))
                    .bg(theme.tokens.colors.bg.app)
                    .border_1()
                    .border_color(theme.tokens.colors.border.default)
                    .rounded(theme.corner(8.0))
                    .p_3()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .id("blob_meta_panel")
                    .on_click(cx.listener(|_, _, _, cx| cx.stop_propagation()))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(theme.tokens.colors.text.primary)
                            .child(format!("Descripción — {blob_name}")),
                    )
                    // Title field
                    .child(
                        div().flex().flex_col().gap_1()
                            .child(div().text_xs().text_color(theme.tokens.colors.text.muted).child("Título"))
                            .child(
                                div()
                                    .border_1()
                                    .border_color(theme.tokens.colors.border.default)
                                    .rounded(theme.corner(3.0))
                                    .px_2().py_1()
                                    .bg(theme.tokens.colors.bg.panel)
                                    .child(title_el)
                            ),
                    )
                    // Date field
                    .child(
                        div().flex().flex_col().gap_1()
                            .child(div().text_xs().text_color(theme.tokens.colors.text.muted).child("Fecha"))
                            .child(
                                div()
                                    .border_1()
                                    .border_color(theme.tokens.colors.border.default)
                                    .rounded(theme.corner(3.0))
                                    .px_2().py_1()
                                    .bg(theme.tokens.colors.bg.panel)
                                    .child(date_el)
                            ),
                    )
                    // Description field
                    .child(
                        div().flex().flex_col().gap_1()
                            .child(div().text_xs().text_color(theme.tokens.colors.text.muted).child("Descripción"))
                            .child(
                                div()
                                    .border_1()
                                    .border_color(theme.tokens.colors.border.default)
                                    .rounded(theme.corner(3.0))
                                    .px_2().py_1()
                                    .bg(theme.tokens.colors.bg.panel)
                                    .h(px(72.0))
                                    .child(desc_el)
                            ),
                    )
                    // Buttons row
                    .child(
                        div().flex().gap_2().justify_end()
                            .child(
                                div()
                                    .id("blob_meta_cancel")
                                    .px_3().py_1()
                                    .border_1().border_color(theme.tokens.colors.border.default)
                                    .rounded(theme.corner(4.0))
                                    .text_xs().text_color(theme.tokens.colors.text.secondary)
                                    .cursor_pointer()
                                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                    .child(t.cancel)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.handle_message(AppMessage::Media(MediaMsg::CloseEditBlobMeta), cx);
                                    })),
                            )
                            .child(
                                div()
                                    .id("blob_meta_save")
                                    .px_3().py_1()
                                    .bg(theme.tokens.colors.accent.default)
                                    .rounded(theme.corner(4.0))
                                    .text_xs().text_color(theme.tokens.colors.text.inverse)
                                    .cursor_pointer()
                                    .hover(|h| h.bg(theme.tokens.colors.accent.default.opacity(0.8)))
                                    .child(t.save)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.handle_message(AppMessage::Media(MediaMsg::SaveBlobMeta {
                                            person_id: epid.clone(),
                                            blob_id: ebid,
                                            title: title_rd.clone(),
                                            description: desc_rd.clone(),
                                            capture_date: date_rd.clone(),
                                        }), cx);
                                    })),
                            ),
                    );

                let meta_backdrop = div()
                    .id("blob_meta_backdrop")
                    .absolute().inset_0()
                    .bg(gpui::Hsla { h: 0.0, s: 0.0, l: 0.0, a: 0.4 })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.handle_message(AppMessage::Media(MediaMsg::CloseEditBlobMeta), cx);
                    }));

                gallery = gallery.child(
                    div()
                        .absolute().inset_0()
                        .flex().items_center().justify_center()
                        .child(meta_backdrop)
                        .child(div().relative().child(meta_panel)),
                );
            }

            section.child(gallery).into_any_element()
        }
    }

    pub(crate) fn render_media_blob_delete_confirm_overlay(
        &self,
        cx: &mut gpui::Context<Self>,
    ) -> gpui::AnyElement {
        let Some((ref dpid, dbid)) = self.explorer.confirm_delete_media_blob else {
            return div().into_any_element();
        };
        let dpid = dpid.clone();
        let dbid = dbid;
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let is_win95 = theme.mode == crate::gui::theme::ThemeMode::Win95;
        let reduce_fx = theme.reduce_effects;
        let blob_name = self
            .explorer
            .person_media_blobs
            .iter()
            .find(|b| b.id == dbid)
            .map(|b| b.filename.clone())
            .unwrap_or_else(|| format!("blob {dbid}"));

        let panel = if is_win95 {
            use crate::gui::theme::w95_raised_bevel_wrap;
            use crate::gui::views::explorer_dialogs::{w95_dialog_button, w95_dialog_button_danger, w95_titlebar_close_btn};
            let bevel = &theme.tokens.colors.bevel;
            w95_raised_bevel_wrap(
                div()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .w_full()
                            .h(px(18.0))
                            .bg(theme.tokens.colors.accent.default)
                            .flex().flex_row().items_center()
                            .px(px(3.0)).gap_1()
                            .child(
                                div()
                                    .flex_1()
                                    .text_size(px(11.0))
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .text_color(theme.tokens.colors.bevel.white)
                                    .child("Eliminar archivo"),
                            )
                            .child(
                                w95_titlebar_close_btn(theme)
                                    .id("blob_del_x")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.handle_message(MediaMsg::DismissDeleteMediaBlobConfirm, cx);
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .p(px(12.0))
                            .flex().flex_col().gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.primary)
                                    .child(format!("¿Eliminar \"{}\" permanentemente?", blob_name)),
                            )
                            .child(
                                div()
                                    .flex().gap_1().justify_end()
                                    .child(
                                        w95_dialog_button_danger(theme, t.yes_delete)
                                            .id("blob_del_confirm")
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.handle_message(
                                                    MediaMsg::ExecuteDeleteMediaBlob {
                                                        person_id: dpid.clone(),
                                                        blob_id: dbid,
                                                    },
                                                    cx,
                                                );
                                            })),
                                    )
                                    .child(
                                        w95_dialog_button(theme, t.cancel)
                                            .id("blob_del_cancel")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.handle_message(MediaMsg::DismissDeleteMediaBlobConfirm, cx);
                                            })),
                                    ),
                            ),
                    ),
                bevel,
            )
            .w(px(300.0))
            .id("blob_del_panel")
            .on_click(cx.listener(|_, _, _, cx| cx.stop_propagation()))
        } else {
            div()
                .id("blob_del_panel")
                .w(px(300.0))
                .p_3()
                .bg(theme.tokens.colors.bg.app)
                .border_1()
                .border_color(theme.tokens.colors.border.default)
                .rounded(theme.corner(8.0))
                .flex().flex_col().gap_3()
                .when(!reduce_fx, |d| d.shadow_md())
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
                        .child(format!("¿Eliminar \"{}\" permanentemente?", blob_name)),
                )
                .child(
                    div()
                        .flex().gap_2().justify_end()
                        .child(
                            div()
                                .id("blob_del_cancel")
                                .px_3().py_1()
                                .border_1()
                                .border_color(theme.tokens.colors.border.default)
                                .bg(theme.tokens.colors.bg.app)
                                .text_xs()
                                .text_color(theme.tokens.colors.text.secondary)
                                .rounded(theme.corner(4.0))
                                .cursor_pointer()
                                .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                .child(t.cancel)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.handle_message(MediaMsg::DismissDeleteMediaBlobConfirm, cx);
                                })),
                        )
                        .child(
                            div()
                                .id("blob_del_confirm")
                                .px_3().py_1()
                                .bg(theme.tokens.colors.status.error)
                                .text_xs()
                                .text_color(theme.tokens.colors.text.inverse)
                                .rounded(theme.corner(4.0))
                                .cursor_pointer()
                                .hover(|h| h.bg(theme.tokens.colors.status.error.opacity(0.8)))
                                .child("Eliminar")
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.handle_message(
                                        MediaMsg::ExecuteDeleteMediaBlob {
                                            person_id: dpid.clone(),
                                            blob_id: dbid,
                                        },
                                        cx,
                                    );
                                })),
                        ),
                )
        };

        let backdrop_alpha = if is_win95 { 0.15 } else { 0.4 };
        div()
            .id("blob_del_overlay")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .id("blob_del_backdrop2")
                    .absolute()
                    .inset_0()
                    .bg(gpui::Hsla { h: 0.0, s: 0.0, l: 0.0, a: backdrop_alpha })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.handle_message(MediaMsg::DismissDeleteMediaBlobConfirm, cx);
                    })),
            )
            .child(div().relative().child(panel))
            .into_any_element()
    }
}

// Import trait needed for AppMessage wrapping
use crate::gui::messages::AppMessage;