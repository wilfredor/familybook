use anyhow::{Context, Result};
use serde_json::Value;
use sha2::{Digest, Sha256};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::sync::familysearch::{MemoryData, SourceData};
use crate::sync::provider::PersonDataProvider;
use crate::sync::queue::SyncProgressEvent;
use crate::sync::tree_import::PersistMediaItem;
use crate::sync::tree_import_utils::{extract_title, send_line};

// ---------------------------------------------------------------------------
// Collected media link (internal to media collection)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub(crate) struct CollectedMediaLink {
    pub(crate) relation: String,
    pub(crate) href: String,
}

// ---------------------------------------------------------------------------
// Media item collection from FamilySearch person data
// ---------------------------------------------------------------------------

pub(crate) fn collect_familysearch_media_items(
    person_id: &str,
    person_raw: &Value,
    sources: &[SourceData],
    memories: &[MemoryData],
) -> Result<Vec<PersistMediaItem>> {
    let mut items = Vec::<PersistMediaItem>::new();

    if let Some(portrait_url) = person_raw
        .get("links")
        .and_then(|value| value.get("portrait"))
        .and_then(|value| value.get("href"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        let media_key = format!("fs:portrait:{person_id}");
        items.push(PersistMediaItem {
            media_key,
            media_role: "portrait".to_string(),
            title: Some("Portrait".to_string()),
            remote_url: Some(portrait_url.to_string()),
            mime_type: infer_mime_type_from_url(portrait_url),
            status: "indexed".to_string(),
            raw_json: serde_json::to_string(&serde_json::json!({
                "source": "familysearch",
                "kind": "portrait",
                "url": portrait_url,
            }))
            .context("serialize portrait media payload")?,
            memory_key: None,
            source_key: None,
        });
    }

    collect_source_media_items(person_id, sources, &mut items)?;
    collect_memory_media_items(person_id, memories, &mut items)?;

    Ok(items)
}

fn collect_source_media_items(
    person_id: &str,
    sources: &[SourceData],
    items: &mut Vec<PersistMediaItem>,
) -> Result<()> {
    for (idx, source) in sources.iter().enumerate() {
        let source_key = source
            .source_key
            .clone()
            .unwrap_or_else(|| format!("source:{idx}"));
        let source_title = extract_title(&source.raw);

        let mut links = collect_media_links(&source.raw);
        if let Some(description_url) = source
            .raw
            .get("links")
            .and_then(|value| value.get("description"))
            .and_then(|value| value.get("href"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            links.push(CollectedMediaLink {
                relation: "description".to_string(),
                href: description_url.to_string(),
            });
        }
        if let Some(about_url) = source
            .raw
            .get("about")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            links.push(CollectedMediaLink {
                relation: "about".to_string(),
                href: about_url.to_string(),
            });
        }

        for link in links {
            if !is_supported_media_url(&link.href) {
                continue;
            }
            let media_key = format!(
                "fs:source:{person_id}:{}:{}",
                normalized_media_token(&source_key),
                short_hash(&link.href)
            );
            let media_role = infer_familysearch_role("source", &link.relation, &link.href);
            items.push(PersistMediaItem {
                media_key,
                media_role,
                title: source_title.clone(),
                remote_url: Some(link.href.clone()),
                mime_type: infer_mime_type_from_url(&link.href),
                status: "indexed".to_string(),
                raw_json: serde_json::to_string(&serde_json::json!({
                    "source": "familysearch",
                    "kind": "source",
                    "source_key": source_key,
                    "relation": link.relation,
                    "href": link.href,
                    "raw": &source.raw,
                }))
                .context("serialize source media payload")?,
                memory_key: None,
                source_key: Some(source_key.clone()),
            });
        }
    }
    Ok(())
}

fn collect_memory_media_items(
    person_id: &str,
    memories: &[MemoryData],
    items: &mut Vec<PersistMediaItem>,
) -> Result<()> {
    for (idx, memory) in memories.iter().enumerate() {
        let memory_key = memory
            .memory_key
            .clone()
            .unwrap_or_else(|| format!("memory:{idx}"));
        let memory_title = extract_title(&memory.raw).or_else(|| {
            memory
                .raw
                .get("title")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(ToString::to_string)
        });

        let mut links = collect_media_links(&memory.raw);
        if let Some(about_url) = memory
            .raw
            .get("about")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            links.push(CollectedMediaLink {
                relation: "about".to_string(),
                href: about_url.to_string(),
            });
        }

        for link in links {
            if !is_supported_media_url(&link.href) {
                continue;
            }
            let media_key = format!(
                "fs:memory:{person_id}:{}:{}",
                normalized_media_token(&memory_key),
                short_hash(&link.href)
            );
            let media_role = infer_familysearch_role("memory", &link.relation, &link.href);
            items.push(PersistMediaItem {
                media_key,
                media_role,
                title: memory_title.clone(),
                remote_url: Some(link.href.clone()),
                mime_type: infer_mime_type_from_url(&link.href),
                status: "indexed".to_string(),
                raw_json: serde_json::to_string(&serde_json::json!({
                    "source": "familysearch",
                    "kind": "memory",
                    "memory_key": memory_key,
                    "relation": link.relation,
                    "href": link.href,
                    "raw": &memory.raw,
                }))
                .context("serialize memory media payload")?,
                memory_key: Some(memory_key.clone()),
                source_key: None,
            });
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Media link collection helpers
// ---------------------------------------------------------------------------

fn collect_media_links(value: &Value) -> Vec<CollectedMediaLink> {
    fn walk(node: &Value, out: &mut Vec<CollectedMediaLink>) {
        match node {
            Value::Object(map) => {
                if let Some(Value::Object(links)) = map.get("links") {
                    for (relation, payload) in links {
                        let Some(href) = payload
                            .get("href")
                            .and_then(Value::as_str)
                            .map(str::trim)
                            .filter(|value| !value.is_empty())
                        else {
                            continue;
                        };

                        if is_media_relation(relation) || url_looks_like_media(href) {
                            out.push(CollectedMediaLink {
                                relation: relation.to_ascii_lowercase(),
                                href: href.to_string(),
                            });
                        }
                    }
                }
                for child in map.values() {
                    walk(child, out);
                }
            }
            Value::Array(items) => {
                for child in items {
                    walk(child, out);
                }
            }
            _ => {}
        }
    }

    let mut out = Vec::new();
    walk(value, &mut out);
    out
}

fn is_media_relation(relation: &str) -> bool {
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

fn is_supported_media_url(url: &str) -> bool {
    url.starts_with("http://") || url.starts_with("https://")
}

fn infer_familysearch_role(scope: &str, relation: &str, url: &str) -> String {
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

fn infer_mime_type_from_url(url: &str) -> Option<String> {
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

fn normalized_media_token(value: &str) -> String {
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

fn short_hash(value: &str) -> String {
    let digest = Sha256::digest(value.as_bytes());
    let mut out = String::with_capacity(12);
    for byte in digest.iter().take(6) {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

fn url_looks_like_media(url: &str) -> bool {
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

fn has_any_suffix(value: &str, suffixes: &[&str]) -> bool {
    let base = value
        .split('?')
        .next()
        .unwrap_or(value)
        .split('#')
        .next()
        .unwrap_or(value);
    suffixes.iter().any(|suffix| base.ends_with(suffix))
}

// ---------------------------------------------------------------------------
// Portrait and media download
// ---------------------------------------------------------------------------

/// Download all pending image media (portraits + memory images) for the given persons.
/// - Portraits go to `assets_path/portraits/portrait_{person_id}.{ext}`
/// - Memory images go to `assets_path/media/{safe_media_key}.{ext}`
pub async fn download_pending_portraits(
    client: &dyn PersonDataProvider,
    db_path: &std::path::Path,
    assets_path: &std::path::Path,
    person_ids: &[String],
    progress_tx: &mpsc::UnboundedSender<SyncProgressEvent>,
    cancellation: &CancellationToken,
) {
    // Ensure output directories exist
    let portraits_dir = assets_path.join("portraits");
    let media_dir = assets_path.join("media");
    for dir in [&portraits_dir, &media_dir] {
        if let Err(err) = std::fs::create_dir_all(dir) {
            send_line(
                progress_tx,
                format!("Could not create directory {}: {err}", dir.display()),
            );
            return;
        }
    }

    // Collect media items that need downloading (portraits + image memories)
    let db_path_owned = db_path.to_path_buf();
    let person_ids_owned = person_ids.to_vec();
    let query_result =
        tokio::task::spawn_blocking(move || -> anyhow::Result<Vec<(String, String, String, String)>> {
            let conn = crate::db::open_connection(&db_path_owned)?;
            let mut all = Vec::new();
            for pid in &person_ids_owned {
                let mut stmt = conn.prepare(
                    "SELECT media_key, person_id, remote_url, media_role FROM media_items
                 WHERE person_id = ?1
                   AND status = 'indexed'
                   AND remote_url IS NOT NULL
                   AND local_path IS NULL",
                )?;
                let rows = stmt.query_map(rusqlite::params![pid], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                    ))
                })?;
                for row in rows {
                    all.push(row?);
                }
            }
            Ok(all)
        })
        .await;

    let items_to_download = match query_result {
        Ok(Ok(items)) => items,
        Ok(Err(err)) => {
            send_line(
                progress_tx,
                format!("Error checking pending media: {err}"),
            );
            return;
        }
        Err(err) => {
            send_line(
                progress_tx,
                format!("Error checking pending media (join): {err}"),
            );
            return;
        }
    };

    if items_to_download.is_empty() {
        return;
    }

    let portrait_count = items_to_download
        .iter()
        .filter(|(_, _, _, role)| role == "portrait")
        .count();
    let other_count = items_to_download.len() - portrait_count;
    send_line(
        progress_tx,
        format!(
            "Downloading media: {} retrato(s), {} archivo(s)...",
            portrait_count, other_count
        ),
    );

    for (media_key, person_id, remote_url, media_role) in &items_to_download {
        if cancellation.is_cancelled() {
            break;
        }

        let (bytes, content_type) = match client.fetch_bytes(remote_url).await {
            Ok(pair) => pair,
            Err(err) => {
                send_line(
                    progress_tx,
                    format!("Error descargando {media_role} para {person_id}: {err}"),
                );
                let db_path_owned = db_path.to_path_buf();
                let media_key_owned = media_key.clone();
                let now = crate::db::events::utc_now();
                let _ = tokio::task::spawn_blocking(move || -> anyhow::Result<()> {
                    let conn = crate::db::open_connection(&db_path_owned)?;
                    conn.execute(
                        "UPDATE media_items SET status = 'error', updated_at = ?1 WHERE media_key = ?2",
                        rusqlite::params![now, media_key_owned],
                    )?;
                    Ok(())
                }).await;
                continue;
            }
        };

        // Determine extension: prefer URL, fall back to Content-Type
        let ext = infer_extension_from_url(remote_url)
            .or_else(|| infer_extension_from_content_type(content_type.as_deref()))
            .unwrap_or_else(|| "jpg".to_string());

        let safe_person_id = person_id
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect::<String>();

        let (local_path, filename) = if media_role == "portrait" {
            let filename = format!("portrait_{safe_person_id}.{ext}");
            (portraits_dir.join(&filename), filename)
        } else {
            let safe_key = short_hash(media_key);
            let filename = format!("{safe_person_id}_{safe_key}.{ext}");
            (media_dir.join(&filename), filename)
        };

        let local_path_str = local_path.to_string_lossy().to_string();

        if let Err(err) = std::fs::write(&local_path, &bytes) {
            send_line(progress_tx, format!("Error guardando {filename}: {err}"));
            continue;
        }

        let db_path_owned = db_path.to_path_buf();
        let media_key_owned = media_key.clone();
        let now = crate::db::events::utc_now();
        let _ = tokio::task::spawn_blocking(move || -> anyhow::Result<()> {
            let conn = crate::db::open_connection(&db_path_owned)?;
            conn.execute(
                "UPDATE media_items SET local_path = ?1, status = 'downloaded', updated_at = ?2 WHERE media_key = ?3",
                rusqlite::params![local_path_str, now, media_key_owned],
            )?;
            Ok(())
        }).await;
    }
}

fn infer_extension_from_content_type(content_type: Option<&str>) -> Option<String> {
    let ct = content_type?.to_ascii_lowercase();
    match ct.as_str() {
        ct if ct.contains("jpeg") || ct.contains("jpg") => Some("jpg".to_string()),
        ct if ct.contains("png") => Some("png".to_string()),
        ct if ct.contains("gif") => Some("gif".to_string()),
        ct if ct.contains("webp") => Some("webp".to_string()),
        ct if ct.contains("bmp") => Some("bmp".to_string()),
        ct if ct.contains("tiff") => Some("tif".to_string()),
        ct if ct.contains("pdf") => Some("pdf".to_string()),
        ct if ct.contains("msword") => Some("doc".to_string()),
        ct if ct.contains("officedocument.wordprocessingml") => Some("docx".to_string()),
        ct if ct.contains("officedocument.spreadsheetml") => Some("xlsx".to_string()),
        ct if ct.contains("officedocument.presentationml") => Some("pptx".to_string()),
        ct if ct.contains("excel") => Some("xls".to_string()),
        ct if ct.contains("powerpoint") => Some("ppt".to_string()),
        ct if ct.contains("text/plain") => Some("txt".to_string()),
        ct if ct.contains("json") => Some("json".to_string()),
        ct if ct.contains("xml") => Some("xml".to_string()),
        ct if ct.contains("mpeg") || ct.contains("mp3") => Some("mp3".to_string()),
        ct if ct.contains("wav") => Some("wav".to_string()),
        ct if ct.contains("ogg") => Some("ogg".to_string()),
        ct if ct.contains("aac") => Some("aac".to_string()),
        ct if ct.contains("flac") => Some("flac".to_string()),
        ct if ct.contains("mp4") => Some("mp4".to_string()),
        ct if ct.contains("webm") => Some("webm".to_string()),
        ct if ct.contains("quicktime") => Some("mov".to_string()),
        ct if ct.contains("x-msvideo") => Some("avi".to_string()),
        ct if ct.contains("x-matroska") => Some("mkv".to_string()),
        _ => None,
    }
}

fn infer_extension_from_url(url: &str) -> Option<String> {
    let base = url
        .split('?')
        .next()
        .unwrap_or(url)
        .split('#')
        .next()
        .unwrap_or(url);
    let lower = base.to_ascii_lowercase();
    if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        Some("jpg".to_string())
    } else if lower.ends_with(".png") {
        Some("png".to_string())
    } else if lower.ends_with(".gif") {
        Some("gif".to_string())
    } else if lower.ends_with(".webp") {
        Some("webp".to_string())
    } else if lower.ends_with(".bmp") {
        Some("bmp".to_string())
    } else if lower.ends_with(".tif") || lower.ends_with(".tiff") {
        Some("tif".to_string())
    } else if lower.ends_with(".pdf") {
        Some("pdf".to_string())
    } else if lower.ends_with(".txt") {
        Some("txt".to_string())
    } else if lower.ends_with(".json") {
        Some("json".to_string())
    } else if lower.ends_with(".xml") {
        Some("xml".to_string())
    } else if lower.ends_with(".doc") {
        Some("doc".to_string())
    } else if lower.ends_with(".docx") {
        Some("docx".to_string())
    } else if lower.ends_with(".xls") {
        Some("xls".to_string())
    } else if lower.ends_with(".xlsx") {
        Some("xlsx".to_string())
    } else if lower.ends_with(".ppt") {
        Some("ppt".to_string())
    } else if lower.ends_with(".pptx") {
        Some("pptx".to_string())
    } else if lower.ends_with(".mp3") {
        Some("mp3".to_string())
    } else if lower.ends_with(".wav") {
        Some("wav".to_string())
    } else if lower.ends_with(".ogg") {
        Some("ogg".to_string())
    } else if lower.ends_with(".aac") {
        Some("aac".to_string())
    } else if lower.ends_with(".flac") {
        Some("flac".to_string())
    } else if lower.ends_with(".mp4") {
        Some("mp4".to_string())
    } else if lower.ends_with(".webm") {
        Some("webm".to_string())
    } else if lower.ends_with(".mov") {
        Some("mov".to_string())
    } else if lower.ends_with(".avi") {
        Some("avi".to_string())
    } else if lower.ends_with(".mkv") {
        Some("mkv".to_string())
    } else {
        None
    }
}
