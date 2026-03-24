use serde_json::Value;

pub fn extract_source_url(raw_json: Option<&str>) -> Option<String> {
    let raw = parse_payload(raw_json)?;

    first_link_href(&raw, &["description"])
        .or_else(|| string_field(&raw, "url"))
        .or_else(|| string_field(&raw, "about"))
}

pub fn extract_memory_source_url(raw_json: Option<&str>) -> Option<String> {
    let raw = parse_payload(raw_json)?;

    first_link_href(
        &raw,
        &[
            "description",
            "about",
            "memory",
            "artifact",
            "image",
            "file",
            "download",
            "original",
        ],
    )
    .or_else(|| any_link_href(&raw))
    .or_else(|| string_field(&raw, "about"))
}

fn parse_payload(raw_json: Option<&str>) -> Option<Value> {
    serde_json::from_str(raw_json.unwrap_or("{}")).ok()
}

fn first_link_href(payload: &Value, keys: &[&str]) -> Option<String> {
    let links = payload.get("links")?.as_object()?;
    for key in keys {
        if let Some(href) = links
            .get(*key)
            .and_then(|item| item.get("href"))
            .and_then(Value::as_str)
            .and_then(trim_non_empty)
        {
            return Some(href);
        }
    }
    None
}

fn any_link_href(payload: &Value) -> Option<String> {
    let links = payload.get("links")?.as_object()?;
    for item in links.values() {
        if let Some(href) = item
            .get("href")
            .and_then(Value::as_str)
            .and_then(trim_non_empty)
        {
            return Some(href);
        }
    }
    None
}

fn string_field(payload: &Value, key: &str) -> Option<String> {
    payload
        .get(key)
        .and_then(Value::as_str)
        .and_then(trim_non_empty)
}

fn trim_non_empty(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}
