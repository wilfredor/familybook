use gpui::{IntoElement, SharedString, div, img, prelude::*, px};

use crate::gui::{GpuiRoot, i18n};

impl GpuiRoot {
    pub(crate) fn render_media_gallery(
        &self,
        detail: &familybook::db::person_detail::PersonDetail,
        cx: &mut gpui::Context<Self>,
    ) -> gpui::AnyElement {
        let theme = &self.theme;
        let t = i18n::t(self.lang);
        let fs_person_id = detail.person.person_id.clone();
        let is_local_person = crate::gui::is_local_person(&fs_person_id);
        let fs_connected = self.fs.fs_connected;
        let syncing_ids = &self.sync.syncing_person_ids;
        if !self.explorer.person_media.is_empty() {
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

            const IMG_COLS: usize = 3;
            const IMG_TILE: f32 = 130.0;
            const TILE_GAP: f32 = 6.0;
            const IMG_PAGE: usize = IMG_COLS * 4; // 12 per page

            // Deduplication: build ALL possible identity keys for each item and
            // skip the item if ANY key was already seen.  This prevents the same
            // asset from appearing twice when it has both a remote_url and a
            // local_path, or when it's referenced from both a memory and a source.
            let mut seen_media = std::collections::HashSet::<String>::new();
            let mut gallery_items: Vec<&familybook::db::media::MediaItemRow> = Vec::new();
            for m in self
                .explorer.person_media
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
                if keys.is_empty() {
                    keys.push(format!("media:{}", m.media_key));
                }

                // Skip if ANY key was already seen (= this asset appeared before)
                let already_seen = keys.iter().any(|k| seen_media.contains(k));
                if already_seen {
                    continue;
                }
                // Mark ALL keys as seen so future items with overlapping keys are caught
                for k in keys {
                    seen_media.insert(k);
                }

                let has_local = m
                    .local_path
                    .as_deref()
                    .map(|p| std::path::Path::new(p).exists())
                    .unwrap_or(false);
                let has_remote = m
                    .remote_url
                    .as_deref()
                    .map(|url| !url.trim().is_empty())
                    .unwrap_or(false);
                if has_local || has_remote {
                    gallery_items.push(m);
                }
            }

            let total_media = gallery_items.len();

            let selected_media_filter = self.explorer.person_media_filter;
            let filtered_items: Vec<&familybook::db::media::MediaItemRow> = gallery_items
                .iter()
                .copied()
                .filter(|m| {
                    // Only show items that have either a valid local file or a remote URL
                    let has_local = m
                        .local_path
                        .as_deref()
                        .map(|p| std::path::Path::new(p).exists())
                        .unwrap_or(false);
                    let has_remote = m
                        .remote_url
                        .as_deref()
                        .map(|url| !url.trim().is_empty())
                        .unwrap_or(false);

                    if !has_local && !has_remote {
                        return false; // Skip items with no accessible source
                    }

                    // Apply type filter
                    match selected_media_filter {
                        1 => is_img(m),
                        2 => !is_img(m) && !is_audio(m) && !is_video(m),
                        3 => is_audio(m),
                        4 => is_video(m),
                        _ => true,
                    }
                })
                .collect();

            let pending_count = gallery_items
                .iter()
                .filter(|m| {
                    let has_local = m
                        .local_path
                        .as_deref()
                        .map(|p| std::path::Path::new(p).exists())
                        .unwrap_or(false);
                    let has_remote = m
                        .remote_url
                        .as_deref()
                        .map(|url| !url.trim().is_empty())
                        .unwrap_or(false);
                    !has_local && has_remote // Remote-only items
                })
                .count();

            let total_img_pages = filtered_items.len().div_ceil(IMG_PAGE).max(1);
            let cur_img_page = self
                .explorer.person_media_page
                .min(total_img_pages.saturating_sub(1));

            let mut gallery = div()
                .p_3()
                .bg(theme.tokens.colors.bg.panel)
                .mb_2()
                .flex()
                .flex_col()
                .gap(px(TILE_GAP))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .text_sm()
                                .text_color(theme.tokens.colors.text.muted)
                                .child(t.media_gallery),
                        )
                        .child(
                            div()
                                .px_1()
                                .rounded(px(3.0))
                                .bg(theme.tokens.colors.bg.panel)
                                .text_xs()
                                .text_color(theme.tokens.colors.text.disabled)
                                .child(format!("{}/{}", filtered_items.len(), total_media)),
                        ),
                );

            if !is_local_person {
                if fs_connected {
                    let pid_for_media_refresh = fs_person_id.clone();
                    let is_syncing_this_person = syncing_ids.contains(&fs_person_id);
                    gallery = gallery.child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .id("media_refresh_from_fs_btn")
                                    .px_2()
                                    .py_0p5()
                                    .rounded(px(4.0))
                                    .border_1()
                                    .border_color(theme.tokens.colors.border.default)
                                    .bg(theme.tokens.colors.status.warning.opacity(0.1))
                                    .text_xs()
                                    .text_color(theme.tokens.colors.status.warning)
                                    .cursor_pointer()
                                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                    .when(self.sync.running || is_syncing_this_person, |d| {
                                        d.bg(theme.tokens.colors.bg.app)
                                            .border_color(theme.tokens.colors.border.default)
                                            .text_color(theme.tokens.colors.text.disabled)
                                    })
                                    .child(if is_syncing_this_person {
                                        "Revisando FamilySearch..."
                                    } else {
                                        "Check missing items in FamilySearch"
                                    })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if this.sync.running {
                                            return;
                                        }
                                        this.sync_single_person(pid_for_media_refresh.clone(), cx);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.muted)
                                    .child("Find new media/documents and download pending items"),
                            ),
                    );
                } else {
                    gallery = gallery.child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child("Connect FamilySearch to check and fetch missing media"),
                    );
                }
            }

            if pending_count > 0 {
                gallery = gallery.child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.muted)
                        .child(format!(
                            "{pending_count} remote pending item(s) to download"
                        )),
                );
            }

            let filter_buttons = [
                (0u8, "All"),
                (1u8, "Images"),
                (2u8, "Documents"),
                (3u8, "Audio"),
                (4u8, "Video"),
            ];
            let mut filter_row = div().flex().flex_row().gap_1().flex_wrap();
            for (value, label) in filter_buttons {
                let active = selected_media_filter == value;
                filter_row = filter_row.child(
                    div()
                        .id(SharedString::from(format!("mfilter_{value}")))
                        .px_2()
                        .py_0p5()
                        .rounded(px(3.0))
                        .border_1()
                        .border_color(theme.tokens.colors.border.default)
                        .bg(if active {
                            theme.tokens.colors.border.default
                        } else {
                            theme.tokens.colors.bg.panel
                        })
                        .cursor_pointer()
                        .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                        .text_xs()
                        .text_color(if active {
                            theme.tokens.colors.text.secondary
                        } else {
                            theme.tokens.colors.text.muted
                        })
                        .child(label)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.explorer.person_media_filter = value;
                            this.explorer.person_media_page = 0;
                            cx.notify();
                        })),
                );
            }
            gallery = gallery.child(filter_row);

            // Unified gallery grid — v2 rewrite: clean tiles, no raw paths
            if !filtered_items.is_empty() {
                let page_items: Vec<_> = filtered_items
                    .iter()
                    .skip(cur_img_page * IMG_PAGE)
                    .take(IMG_PAGE)
                    .collect();

                let mut rows: Vec<gpui::AnyElement> = Vec::new();
                for row_items in page_items.chunks(IMG_COLS) {
                    let mut row = div().flex().flex_row().gap(px(TILE_GAP));
                    for m in row_items {
                        let media_key = m.media_key.clone();
                        let is_selected =
                            self.explorer.person_media_selected_key.as_deref() == Some(media_key.as_str());
                        let role = m.media_role.as_deref().unwrap_or("");
                        let mime = m.mime_type.as_deref().unwrap_or("");
                        let remote_url = m.remote_url.clone();
                        let has_local = m
                            .local_path
                            .as_deref()
                            .map(|p| std::path::Path::new(p).exists())
                            .unwrap_or(false);
                        let is_image = is_img(m);
                        let is_audio = is_audio(m);
                        let is_video = is_video(m);
                        let local_path = m.local_path.clone();
                        let title = clean_media_title(
                            m.title.as_deref(),
                            m.media_role.as_deref(),
                            m.mime_type.as_deref(),
                        );
                        let open_target = if has_local {
                            local_path.clone()
                        } else {
                            remote_url.clone()
                        };
                        let open_target_for_button = open_target.clone();
                        let open_target_for_audio = open_target.clone();
                        let can_open = open_target.is_some();

                        // File extension hint (short, e.g. "PDF", "MP3")
                        let file_hint = local_path
                            .as_deref()
                            .or(remote_url.as_deref())
                            .and_then(|value| {
                                let base = value
                                    .split('?')
                                    .next()
                                    .unwrap_or(value)
                                    .split('#')
                                    .next()
                                    .unwrap_or(value);
                                let ext = base.rsplit('.').next().unwrap_or("").trim();
                                if ext.is_empty() || ext == base {
                                    None
                                } else {
                                    Some(ext.to_ascii_uppercase())
                                }
                            })
                            .unwrap_or_else(|| {
                                if is_audio {
                                    "AUDIO".to_string()
                                } else if is_video {
                                    "VIDEO".to_string()
                                } else if mime.contains("pdf") || role.contains("pdf") {
                                    "PDF".to_string()
                                } else {
                                    "".to_string()
                                }
                            });

                        // Icon, short type label, accent color
                        let (icon, type_label, type_color) =
                            if mime.contains("pdf") || role.contains("pdf") {
                                ("📄", "PDF", theme.tokens.colors.status.warning)
                            } else if is_audio {
                                ("🎵", "Audio", theme.tokens.colors.tech.code_inline)
                            } else if is_video {
                                ("🎬", "Video", theme.tokens.colors.tech.code_inline)
                            } else if role.contains("attachment") {
                                ("🔗", "Enlace", theme.tokens.colors.tech.code_inline)
                            } else if is_image {
                                ("🖼", "Imagen", theme.tokens.colors.status.success)
                            } else {
                                ("📄", "Documento", theme.tokens.colors.text.muted)
                            };

                        // ── Thumbnail area ──
                        let thumb: gpui::AnyElement = if is_image && has_local {
                            // Real image preview from local file
                            if let Some(path) = local_path.as_ref() {
                                let arc_path: std::sync::Arc<std::path::Path> =
                                    std::sync::Arc::from(std::path::Path::new(path));
                                div()
                                    .w(px(IMG_TILE))
                                    .h(px(IMG_TILE))
                                    .overflow_hidden()
                                    .rounded(px(4.0))
                                    .flex_shrink_0()
                                    .child(
                                        img(arc_path)
                                            .w(px(IMG_TILE))
                                            .h(px(IMG_TILE))
                                            .object_fit(gpui::ObjectFit::Cover),
                                    )
                                    .into_any_element()
                            } else {
                                // Placeholder when local_path is empty
                                div()
                                    .w(px(IMG_TILE))
                                    .h(px(IMG_TILE))
                                    .rounded(px(4.0))
                                    .bg(theme.tokens.colors.bg.panel)
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(div().text_xl().child("🖼"))
                                    .into_any_element()
                            }
                        } else if is_image && !has_local {
                            // Remote image not yet downloaded - show thumbnail placeholder
                            div()
                                .w(px(IMG_TILE))
                                .h(px(IMG_TILE))
                                .rounded(px(4.0))
                                .bg(theme.tokens.colors.bg.panel_muted)
                                .flex()
                                .flex_col()
                                .items_center()
                                .justify_center()
                                .gap_1()
                                .child(
                                    div()
                                        .text_xl()
                                        .text_color(theme.tokens.colors.status.success.opacity(0.3))
                                        .child("🖼"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.tokens.colors.text.muted)
                                        .child(t.remote_label),
                                )
                                .into_any_element()
                        } else if is_audio {
                            // Audio: large icon + ▶ Reproducir button
                            let mut audio_thumb = div()
                                .w(px(IMG_TILE))
                                .h(px(IMG_TILE))
                                .rounded(px(4.0))
                                .bg(theme.tokens.colors.bg.selected)
                                .flex()
                                .flex_col()
                                .items_center()
                                .justify_center()
                                .gap_2()
                                .child(
                                    div()
                                        .text_size(px(36.0))
                                        .text_color(theme.tokens.colors.tech.code_inline)
                                        .child("🎵"),
                                );
                            if can_open {
                                // Improved audio player with better UX
                                audio_thumb = audio_thumb.child(
                                    div()
                                        .id(SharedString::from(format!("play-{}", m.media_key)))
                                        .px_2()
                                        .py_1()
                                        .rounded(px(4.0))
                                        .bg(theme.tokens.colors.accent.active)
                                        .text_xs()
                                        .text_color(theme.tokens.colors.text.primary)
                                        .cursor_pointer()
                                        .hover(|h| h.bg(theme.tokens.colors.accent.hover))
                                        .child(t.play_media)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if let Some(target) = open_target_for_audio.as_deref() {
                                                // Try to open with default player
                                                if let Err(err) = open::that_detached(target) {
                                                    this.set_error(format!(
                                                        "Error playing audio: {err:#}"
                                                    ));
                                                    cx.notify();
                                                }
                                            }
                                        })),
                                );
                            }
                            if !file_hint.is_empty() {
                                audio_thumb = audio_thumb.child(
                                    div()
                                        .px_1()
                                        .rounded(px(2.0))
                                        .bg(theme.tokens.colors.bg.selected)
                                        .text_xs()
                                        .text_color(theme.tokens.colors.text.secondary)
                                        .child(file_hint.clone()),
                                );
                            }
                            audio_thumb.into_any_element()
                        } else if is_video {
                            // Video: large icon + ▶ Reproducir button
                            let mut video_thumb = div()
                                .w(px(IMG_TILE))
                                .h(px(IMG_TILE))
                                .rounded(px(4.0))
                                .bg(theme.tokens.colors.bg.selected)
                                .flex()
                                .flex_col()
                                .items_center()
                                .justify_center()
                                .gap_2()
                                .child(
                                    div()
                                        .text_size(px(36.0))
                                        .text_color(theme.tokens.colors.tech.code_inline)
                                        .child("🎬"),
                                );
                            if can_open {
                                let open_target_for_video = open_target.clone();
                                video_thumb = video_thumb.child(
                                    div()
                                        .id(SharedString::from(format!("play-{}", m.media_key)))
                                        .px_2()
                                        .py_1()
                                        .rounded(px(4.0))
                                        .bg(theme.tokens.colors.accent.active)
                                        .text_xs()
                                        .text_color(theme.tokens.colors.tech.code_inline)
                                        .cursor_pointer()
                                        .hover(|h| h.bg(theme.tokens.colors.accent.hover))
                                        .child(t.play_media)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if let Some(target) = open_target_for_video.as_deref()
                                                && let Err(err) = open::that_detached(target)
                                            {
                                                this.set_error(format!("abrir video: {err:#}"));
                                                cx.notify();
                                            }
                                        })),
                                );
                            }
                            if !file_hint.is_empty() {
                                video_thumb = video_thumb.child(
                                    div()
                                        .px_1()
                                        .rounded(px(2.0))
                                        .bg(theme.tokens.colors.bg.surface)
                                        .text_xs()
                                        .text_color(theme.tokens.colors.text.secondary)
                                        .child(file_hint.clone()),
                                );
                            }
                            video_thumb.into_any_element()
                        } else {
                            // Document / other: large icon + extension badge only
                            let mut doc_thumb = div()
                                .w(px(IMG_TILE))
                                .h(px(IMG_TILE))
                                .rounded(px(4.0))
                                .bg(theme.tokens.colors.bg.panel)
                                .flex()
                                .flex_col()
                                .items_center()
                                .justify_center()
                                .gap_2()
                                .child(
                                    div()
                                        .text_size(px(36.0))
                                        .text_color(theme.tokens.colors.text.secondary)
                                        .child(icon),
                                )
                                .child(
                                    div()
                                        .px_2()
                                        .py_0p5()
                                        .rounded(px(3.0))
                                        .bg(theme.tokens.colors.bg.panel_muted)
                                        .text_xs()
                                        .text_color(type_color)
                                        .child(type_label),
                                );
                            if !file_hint.is_empty() {
                                doc_thumb = doc_thumb.child(
                                    div()
                                        .px_1()
                                        .rounded(px(2.0))
                                        .bg(theme.tokens.colors.bg.panel_muted)
                                        .text_xs()
                                        .text_color(theme.tokens.colors.text.muted)
                                        .child(file_hint.clone()),
                                );
                            }
                            doc_thumb.into_any_element()
                        };

                        // ── Footer: clean title + open button ──
                        let title_short: String = title.chars().take(30).collect();
                        let location_label = if has_local {
                            t.local_label
                        } else {
                            t.remote_label
                        };

                        let mut footer = div()
                            .w(px(IMG_TILE))
                            .overflow_hidden()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.secondary)
                                    .overflow_hidden()
                                    .child(title_short),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap_1()
                                    .items_center()
                                    .child(
                                        div()
                                            .px_1()
                                            .rounded(px(3.0))
                                            .bg(theme.tokens.colors.bg.panel_muted)
                                            .text_xs()
                                            .text_color(type_color)
                                            .child(type_label),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.tokens.colors.text.muted)
                                            .child(location_label),
                                    ),
                            );

                        if can_open && !is_audio && !is_video {
                            footer = footer.child(
                                div()
                                    .id(SharedString::from(format!(
                                        "open-btn-{}",
                                        open_target_for_button.as_deref().unwrap_or("x")
                                    )))
                                    .mt_0p5()
                                    .px_2()
                                    .py_0p5()
                                    .rounded(px(3.0))
                                    .bg(theme.tokens.colors.border.default)
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.secondary)
                                    .cursor_pointer()
                                    .hover(|h| h.bg(theme.tokens.colors.border.strong))
                                    .child(t.open_file)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(target) = open_target_for_button.as_deref()
                                            && let Err(err) = open::that_detached(target)
                                        {
                                            this.set_error(format!("abrir media: {err:#}"));
                                            cx.notify();
                                        }
                                    })),
                            );
                        }

                        // ── Assemble tile ──
                        let tile = div()
                            .id(SharedString::from(media_key.clone()))
                            .w(px(IMG_TILE + 4.0))
                            .flex()
                            .flex_col()
                            .gap(px(3.0))
                            .p_0p5()
                            .rounded(px(4.0))
                            .cursor_pointer()
                            .overflow_hidden()
                            .when(is_selected, |d| {
                                d.bg(theme.tokens.colors.bg.selected)
                                    .border_1()
                                    .border_color(theme.tokens.colors.accent.default)
                            })
                            .when(!is_selected, |d| {
                                d.hover(|h| h.bg(theme.tokens.colors.bg.panel))
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.explorer.person_media_selected_key = Some(media_key.clone());
                                cx.notify();
                            }))
                            .child(thumb)
                            .child(footer);
                        row = row.child(tile);
                    }
                    rows.push(row.into_any_element());
                }
                for row_el in rows {
                    gallery = gallery.child(row_el);
                }

                if pending_count > 0 {
                    gallery = gallery.child(
                        div()
                            .text_xs()
                            .text_color(theme.tokens.colors.text.muted)
                            .child(format!(
                                "+ {pending_count} pending item(s) or without local file"
                            )),
                    );
                }

                if total_img_pages > 1 {
                    gallery = gallery.child(
                        div()
                            .flex()
                            .gap_1()
                            .items_center()
                            .justify_center()
                            .mt_1()
                            .child(
                                div()
                                    .id("mgal_prev")
                                    .px_2()
                                    .py_0p5()
                                    .rounded(px(3.0))
                                    .border_1()
                                    .border_color(theme.tokens.colors.border.default)
                                    .cursor_pointer()
                                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.secondary)
                                    .child("‹")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if this.explorer.person_media_page > 0 {
                                            this.explorer.person_media_page -= 1;
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.disabled)
                                    .child(format!("{}/{}", cur_img_page + 1, total_img_pages)),
                            )
                            .child(
                                div()
                                    .id("mgal_next")
                                    .px_2()
                                    .py_0p5()
                                    .rounded(px(3.0))
                                    .border_1()
                                    .border_color(theme.tokens.colors.border.default)
                                    .cursor_pointer()
                                    .hover(|h| h.bg(theme.tokens.colors.bg.hover))
                                    .text_xs()
                                    .text_color(theme.tokens.colors.text.secondary)
                                    .child("›")
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if this.explorer.person_media_page + 1 < total_img_pages {
                                            this.explorer.person_media_page += 1;
                                        }
                                        cx.notify();
                                    })),
                            ),
                    );
                }
            } else {
                gallery = gallery.child(
                    div()
                        .text_xs()
                        .text_color(theme.tokens.colors.text.muted)
                        .child(t.no_items_filter),
                );
            }

            gallery.into_any_element()
        } else {
            div().into_any_element()
        }
    }
}

fn clean_media_title(title: Option<&str>, role: Option<&str>, mime: Option<&str>) -> String {
    if let Some(t) = title.map(str::trim).filter(|s| !s.is_empty()) {
        // Pattern 1: "PersonName in RecordTitle" — take everything after first " in "
        if let Some(pos) = t.find(" in ") {
            let after = t[pos + 4..].trim();
            if !after.is_empty() {
                return after.to_string();
            }
        }
        // Pattern 2: `PersonName, "Collection Name"` — extract quoted collection name
        if let Some(pos) = t.find(", \"") {
            let inner = t[pos + 3..].trim_end_matches('"').trim();
            if !inner.is_empty() {
                return inner.to_string();
            }
        }
        let compact = compact_path_like_title(t);
        return compact;
    }
    let role = role.unwrap_or("");
    let mime = mime.unwrap_or("");
    if mime.contains("pdf") || role.contains("pdf") {
        "PDF".to_string()
    } else if mime.starts_with("image/") || role.contains("image") {
        "Imagen".to_string()
    } else if mime.starts_with("video/") || role.contains("video") {
        "Video".to_string()
    } else if mime.starts_with("audio/") || role.contains("audio") {
        "Audio".to_string()
    } else if role.contains("document") {
        "Documento".to_string()
    } else {
        "(Untitled)".to_string()
    }
}

fn compact_path_like_title(raw: &str) -> String {
    let t = raw.trim();
    if t.is_empty() {
        return "(Untitled)".to_string();
    }

    let normalized = t.replace('\\', "/");
    let segments: Vec<&str> = normalized
        .split('/')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();

    if segments.len() >= 2 {
        let tail = segments
            .iter()
            .rev()
            .take(2)
            .copied()
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join(" / ");
        return tail;
    }

    t.to_string()

}
