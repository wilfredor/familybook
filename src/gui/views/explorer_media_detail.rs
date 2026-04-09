/// Media card thumbnail renderers extracted from `explorer_media.rs`.
///
/// Each function builds the thumbnail `div` for a specific media type.
/// They are pure UI helpers — no `&self`, no `cx` — so they stay simple
/// and testable.  The gallery assembles these into tiles with footers and
/// click listeners.
use gpui::{IntoElement, div, img, prelude::*, px};

use crate::gui::i18n::Translations;
use crate::gui::theme::AppTheme;

/// Clean a raw media title for display.
///
/// Applies heuristics to strip boilerplate prefixes like
/// `"PersonName in RecordTitle"` and returns a compact, human-readable
/// label. Falls back to a type-derived label when the title is absent.
#[allow(dead_code)]
pub(crate) fn clean_media_title(
    title: Option<&str>,
    role: Option<&str>,
    mime: Option<&str>,
) -> String {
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
        return compact_path_like_title(t);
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

/// Shorten a path-like title to at most the last two segments.
#[allow(dead_code)]
pub(crate) fn compact_path_like_title(raw: &str) -> String {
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

/// Thumbnail for a locally-available image, or a "remote pending" placeholder.
pub(crate) fn render_media_image_card(
    local_path: Option<&str>,
    has_local: bool,
    tile_size: f32,
    theme: &AppTheme,
    t: &Translations,
) -> gpui::AnyElement {
    if has_local {
        if let Some(path) = local_path {
            let arc_path: std::sync::Arc<std::path::Path> =
                std::sync::Arc::from(std::path::Path::new(path));
            return div()
                .w(px(tile_size))
                .h(px(tile_size))
                .overflow_hidden()
                .rounded(theme.corner(4.0))
                .flex_shrink_0()
                .child(
                    img(arc_path)
                        .w(px(tile_size))
                        .h(px(tile_size))
                        .object_fit(gpui::ObjectFit::Cover),
                )
                .into_any_element();
        }
        // local_path is None despite has_local=true — show placeholder
        return div()
            .w(px(tile_size))
            .h(px(tile_size))
            .rounded(theme.corner(4.0))
            .bg(theme.tokens.colors.bg.panel)
            .flex()
            .items_center()
            .justify_center()
            .child(div().text_xl().child("🖼"))
            .into_any_element();
    }
    // Remote image not yet downloaded
    div()
        .w(px(tile_size))
        .h(px(tile_size))
        .rounded(theme.corner(4.0))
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
}

/// Thumbnail for an audio item.
///
/// `play_button` is an optional pre-built "▶ Play" button element that the
/// caller constructs (because it needs `cx` for the click listener).
pub(crate) fn render_media_audio_card(
    media_key: &str,
    file_hint: &str,
    tile_size: f32,
    theme: &AppTheme,
    play_button: Option<gpui::AnyElement>,
) -> gpui::AnyElement {
    let _ = media_key; // kept for symmetry / future use
    let mut audio_thumb = div()
        .w(px(tile_size))
        .h(px(tile_size))
        .rounded(theme.corner(4.0))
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
    if let Some(btn) = play_button {
        audio_thumb = audio_thumb.child(btn);
    }
    if !file_hint.is_empty() {
        audio_thumb = audio_thumb.child(
            div()
                .px_1()
                .rounded(theme.corner(2.0))
                .bg(theme.tokens.colors.bg.selected)
                .text_xs()
                .text_color(theme.tokens.colors.text.secondary)
                .child(file_hint.to_string()),
        );
    }
    audio_thumb.into_any_element()
}

/// Thumbnail for a video item.
///
/// `play_button` is an optional pre-built "▶ Play" element from the caller.
pub(crate) fn render_media_video_card(
    media_key: &str,
    file_hint: &str,
    tile_size: f32,
    theme: &AppTheme,
    play_button: Option<gpui::AnyElement>,
) -> gpui::AnyElement {
    let _ = media_key;
    let mut video_thumb = div()
        .w(px(tile_size))
        .h(px(tile_size))
        .rounded(theme.corner(4.0))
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
    if let Some(btn) = play_button {
        video_thumb = video_thumb.child(btn);
    }
    if !file_hint.is_empty() {
        video_thumb = video_thumb.child(
            div()
                .px_1()
                .rounded(theme.corner(2.0))
                .bg(theme.tokens.colors.bg.surface)
                .text_xs()
                .text_color(theme.tokens.colors.text.secondary)
                .child(file_hint.to_string()),
        );
    }
    video_thumb.into_any_element()
}

/// Thumbnail for a document / other media item.
pub(crate) fn render_media_doc_card(
    icon: &'static str,
    type_label: &'static str,
    type_color: gpui::Hsla,
    file_hint: &str,
    tile_size: f32,
    theme: &AppTheme,
) -> gpui::AnyElement {
    let mut doc_thumb = div()
        .w(px(tile_size))
        .h(px(tile_size))
        .rounded(theme.corner(4.0))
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
                .rounded(theme.corner(3.0))
                .bg(theme.tokens.colors.bg.panel_muted)
                .text_xs()
                .text_color(type_color)
                .child(type_label),
        );
    if !file_hint.is_empty() {
        doc_thumb = doc_thumb.child(
            div()
                .px_1()
                .rounded(theme.corner(2.0))
                .bg(theme.tokens.colors.bg.panel_muted)
                .text_xs()
                .text_color(theme.tokens.colors.text.muted)
                .child(file_hint.to_string()),
        );
    }
    doc_thumb.into_any_element()
}
