// Async portrait and media download logic.

use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::sync::provider::PersonDataProvider;
use crate::sync::queue::SyncProgressEvent;
use crate::sync::tree_import_utils::send_line;

use super::classify::short_hash;

/// Download all pending image media (portraits + memory images) for the given persons.
/// - Portraits go to `assets_path/portraits/portrait_{person_id}.{ext}`
/// - Memory images go to `assets_path/media/{safe_media_key}.{ext}`
pub(super) async fn download_pending_portraits(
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
