// Classification helpers: media relation detection, role inference, MIME type inference,
// URL normalisation and hashing utilities.

use sha2::{Digest, Sha256};

pub(super) fn is_media_relation(relation: &str) -> bool {
    let rel = relation.to_ascii_lowercase();
    [
        "artifact",
        "image",
        "document",
        "download",
        "file",
        "text",
        "image-thumbnail",
        "image-icon",
        "thumbnail",
        "icon",
        "preview",
        "original",
        "audio",
        "video",
        "description",
    ]
    .iter()
    .any(|hint| rel.contains(hint))
}

pub(super) fn is_supported_media_url(url: &str) -> bool {
    url.starts_with("http://") || url.starts_with("https://")
}

pub(super) fn infer_familysearch_role(scope: &str, relation: &str, url: &str) -> String {
    let rel = relation.to_ascii_lowercase();
    let url_lower = url.to_ascii_lowercase();

    let kind = if rel.contains("image")
        || rel.contains("thumbnail")
        || rel.contains("icon")
        || has_any_suffix(
            &url_lower,
            &[
                ".jpg", ".jpeg", ".png", ".gif", ".webp", ".bmp", ".tif", ".tiff",
            ],
        ) {
        "image"
    } else if rel.contains("audio")
        || has_any_suffix(
            &url_lower,
            &[".mp3", ".wav", ".m4a", ".ogg", ".flac", ".aac"],
        )
    {
        "audio"
    } else if rel.contains("video")
        || has_any_suffix(&url_lower, &[".mp4", ".mov", ".avi", ".mkv", ".webm"])
    {
        "video"
    } else if rel.contains("document")
        || rel.contains("file")
        || rel.contains("download")
        || rel.contains("artifact")
        || rel.contains("description")
        || rel.contains("text")
        || has_any_suffix(
            &url_lower,
            &[
                ".pdf", ".txt", ".doc", ".docx", ".xls", ".xlsx", ".ppt", ".pptx", ".html", ".htm",
                ".xml", ".json",
            ],
        )
    {
        "document"
    } else {
        "attachment"
    };

    format!("{scope}_{kind}")
}

pub(super) fn infer_mime_type_from_url(url: &str) -> Option<String> {
    let lower = url.to_ascii_lowercase();
    if has_any_suffix(&lower, &[".jpg", ".jpeg"]) {
        Some("image/jpeg".to_string())
    } else if has_any_suffix(&lower, &[".png"]) {
        Some("image/png".to_string())
    } else if has_any_suffix(&lower, &[".gif"]) {
        Some("image/gif".to_string())
    } else if has_any_suffix(&lower, &[".webp"]) {
        Some("image/webp".to_string())
    } else if has_any_suffix(&lower, &[".pdf"]) {
        Some("application/pdf".to_string())
    } else if has_any_suffix(&lower, &[".txt"]) {
        Some("text/plain".to_string())
    } else if has_any_suffix(&lower, &[".json"]) {
        Some("application/json".to_string())
    } else if has_any_suffix(&lower, &[".xml"]) {
        Some("application/xml".to_string())
    } else if has_any_suffix(&lower, &[".mp3"]) {
        Some("audio/mpeg".to_string())
    } else if has_any_suffix(&lower, &[".wav"]) {
        Some("audio/wav".to_string())
    } else if has_any_suffix(&lower, &[".ogg"]) {
        Some("audio/ogg".to_string())
    } else if has_any_suffix(&lower, &[".mp4"]) {
        Some("video/mp4".to_string())
    } else if has_any_suffix(&lower, &[".webm"]) {
        Some("video/webm".to_string())
    } else {
        None
    }
}

pub(super) fn normalized_media_token(value: &str) -> String {
    let mut compact = String::new();
    for ch in value.chars() {
        if ch.is_ascii_alphanumeric() {
            compact.push(ch.to_ascii_lowercase());
        } else {
            compact.push('_');
        }
    }

    let collapsed = compact
        .split('_')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("_");
    if collapsed.is_empty() {
        short_hash(value)
    } else {
        collapsed
    }
}

pub(super) fn short_hash(value: &str) -> String {
    let digest = Sha256::digest(value.as_bytes());
    let mut out = String::with_capacity(12);
    for byte in digest.iter().take(6) {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

pub(super) fn url_looks_like_media(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    has_any_suffix(
        &lower,
        &[
            ".jpg", ".jpeg", ".png", ".gif", ".webp", ".bmp", ".tif", ".tiff", ".pdf", ".txt",
            ".json", ".xml", ".mp3", ".wav", ".ogg", ".flac", ".aac", ".mp4", ".mov", ".avi",
            ".mkv", ".webm", ".doc", ".docx", ".xls", ".xlsx", ".ppt", ".pptx",
        ],
    )
}

pub(super) fn has_any_suffix(value: &str, suffixes: &[&str]) -> bool {
    let base = value
        .split('?')
        .next()
        .unwrap_or(value)
        .split('#')
        .next()
        .unwrap_or(value);
    suffixes.iter().any(|suffix| base.ends_with(suffix))
}
