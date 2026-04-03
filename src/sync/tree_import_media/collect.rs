// Media item collection from FamilySearch person data.

use anyhow::{Context, Result};
use serde_json::Value;

use crate::sync::familysearch::{MemoryData, SourceData};
use crate::sync::tree_import::PersistMediaItem;
use crate::sync::tree_import_utils::extract_title;

use super::CollectedMediaLink;
use super::classify::{
    infer_familysearch_role, infer_mime_type_from_url, is_media_relation, is_supported_media_url,
    normalized_media_token, short_hash, url_looks_like_media,
};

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
