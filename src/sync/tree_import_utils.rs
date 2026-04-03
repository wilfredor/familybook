use serde_json::Value;
use tokio::sync::mpsc;

use crate::sync::queue::SyncProgressEvent;
use crate::sync::tree_import::RelationIndex;

pub(crate) fn relation_entries(index: &RelationIndex) -> Vec<(&'static str, String)> {
    let mut out = Vec::new();
    if let Some(father) = index.father.clone() {
        out.push(("father", father));
    }
    if let Some(mother) = index.mother.clone() {
        out.push(("mother", mother));
    }
    for spouse in &index.spouses {
        out.push(("spouses", spouse.clone()));
    }
    for child in &index.children {
        out.push(("children", child.clone()));
    }
    out
}

pub(crate) fn extract_title(value: &Value) -> Option<String> {
    value
        .get("titles")
        .and_then(Value::as_array)
        .and_then(|items| items.first())
        .and_then(|title| title.get("value"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(ToString::to_string)
}

pub(crate) fn extract_citation(value: &Value) -> Option<String> {
    value
        .get("citations")
        .and_then(Value::as_array)
        .and_then(|items| items.first())
        .and_then(|citation| citation.get("value"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(ToString::to_string)
}

pub(crate) fn read_string(value: &Value, pointer: &str) -> Option<String> {
    value
        .pointer(pointer)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(ToString::to_string)
}

pub(crate) fn send_line(
    progress_tx: &mpsc::UnboundedSender<SyncProgressEvent>,
    line: impl Into<String>,
) {
    let _ = progress_tx.send(SyncProgressEvent::Line(line.into()));
}

pub(crate) fn send_progress(
    progress_tx: &mpsc::UnboundedSender<SyncProgressEvent>,
    completed: u32,
    total: u32,
    detail: String,
) {
    let _ = progress_tx.send(SyncProgressEvent::Progress {
        completed,
        total,
        detail,
    });
}
