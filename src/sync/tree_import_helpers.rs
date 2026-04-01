use std::collections::{HashMap, HashSet};

use anyhow::{Context, Result};
use serde_json::Value;
use tokio::sync::mpsc;

use crate::sync::familysearch::{PersonData, SourceData};
use crate::sync::provider::PersonDataProvider;
use crate::sync::queue::SyncProgressEvent;
use crate::sync::tree_import::{CachedRelations, RelationIndex, send_line};

// ---------------------------------------------------------------------------
// Person discovery and relation helpers
// ---------------------------------------------------------------------------


#[allow(clippy::needless_pass_by_value)]
pub(crate) fn add_discovered_person(
    target_ids: &mut Vec<String>,
    target_set: &mut HashSet<String>,
    person_id: String,
) {
    let normalized = person_id.trim().to_uppercase();
    if normalized.is_empty() {
        return;
    }
    if target_set.insert(normalized.clone()) {
        target_ids.push(normalized);
    }
}

pub(crate) async fn get_or_fetch_relations(
    client: &dyn PersonDataProvider,
    person_id: &str,
    cache: &mut HashMap<String, CachedRelations>,
) -> Result<CachedRelations> {
    if let Some(existing) = cache.get(person_id) {
        return Ok(existing.clone());
    }

    let payload = client.get_person_relationships_payload(person_id).await?;
    let index = parse_relation_index(&payload, person_id);
    let cached = CachedRelations { payload, index };
    cache.insert(person_id.to_string(), cached.clone());
    Ok(cached)
}

pub(crate) fn relation_neighbors(index: &RelationIndex) -> Vec<String> {
    let mut out = Vec::new();
    push_unique_relation(&mut out, index.father.clone());
    push_unique_relation(&mut out, index.mother.clone());
    for spouse in &index.spouses {
        push_unique_relation(&mut out, Some(spouse.clone()));
    }
    for child in &index.children {
        push_unique_relation(&mut out, Some(child.clone()));
    }
    out
}

pub(crate) fn push_unique_relation(target: &mut Vec<String>, value: Option<String>) {
    let Some(value) = value else { return };
    if value.trim().is_empty() {
        return;
    }
    if !target.iter().any(|current| current == &value) {
        target.push(value);
    }
}

pub(crate) fn parse_relation_index(payload: &Value, person_id: &str) -> RelationIndex {
    let mut index = RelationIndex::default();
    let person_id_upper = person_id.trim().to_uppercase();
    let person_id = person_id_upper.as_str();

    if let Some(items) = payload
        .get("childAndParentsRelationships")
        .and_then(Value::as_array)
    {
        for item in items {
            let child_id = resource_id(item, "child");
            let father_id = resource_id(item, "father").or_else(|| resource_id(item, "parent1"));
            let mother_id = resource_id(item, "mother").or_else(|| resource_id(item, "parent2"));

            if child_id.as_deref() == Some(person_id) {
                if let Some(father) = father_id.clone() {
                    index.father = Some(father);
                }
                if let Some(mother) = mother_id.clone() {
                    index.mother = Some(mother);
                }
            }

            if father_id.as_deref() == Some(person_id) {
                push_unique_relation(&mut index.children, child_id.clone());
            }
            if mother_id.as_deref() == Some(person_id) {
                push_unique_relation(&mut index.children, child_id.clone());
            }
        }
    }

    if let Some(items) = payload.get("coupleRelationships").and_then(Value::as_array) {
        for item in items {
            let person1 = resource_id(item, "person1");
            let person2 = resource_id(item, "person2");
            if person1.as_deref() == Some(person_id) {
                push_unique_relation(&mut index.spouses, person2.clone());
            }
            if person2.as_deref() == Some(person_id) {
                push_unique_relation(&mut index.spouses, person1.clone());
            }
        }
    }

    if let Some(items) = payload
        .get("parentChildRelationships")
        .and_then(Value::as_array)
    {
        for item in items {
            let parent = resource_id(item, "parent");
            let child = resource_id(item, "child");

            if parent.as_deref() == Some(person_id) {
                push_unique_relation(&mut index.children, child.clone());
            }
            if child.as_deref() == Some(person_id) {
                assign_parent_candidate(&mut index, parent);
            }
        }
    }

    if let Some(items) = payload.get("relationships").and_then(Value::as_array) {
        for item in items {
            let person1 = resource_id(item, "person1");
            let person2 = resource_id(item, "person2");
            let relation_type = item
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_lowercase();

            let (Some(person1), Some(person2)) = (person1, person2) else {
                continue;
            };

            if relation_type.ends_with("parentchild") {
                if person1 == person_id {
                    push_unique_relation(&mut index.children, Some(person2.clone()));
                }
                if person2 == person_id {
                    assign_parent_candidate(&mut index, Some(person1.clone()));
                }
                continue;
            }

            if person1 == person_id {
                push_unique_relation(&mut index.spouses, Some(person2.clone()));
            }
            if person2 == person_id {
                push_unique_relation(&mut index.spouses, Some(person1.clone()));
            }
        }
    }

    index
}

pub(crate) fn assign_parent_candidate(index: &mut RelationIndex, parent: Option<String>) {
    let Some(parent_id) = parent else {
        return;
    };
    if parent_id.trim().is_empty() {
        return;
    }
    if index.father.as_deref() == Some(parent_id.as_str())
        || index.mother.as_deref() == Some(parent_id.as_str())
    {
        return;
    }

    if index.father.is_none() {
        index.father = Some(parent_id);
    } else if index.mother.is_none() {
        index.mother = Some(parent_id);
    }
}

pub(crate) fn resource_id(item: &Value, key: &str) -> Option<String> {
    item.get(key)
        .and_then(|value| value.get("resourceId"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|s| s.to_uppercase())
}

pub(crate) fn build_fs_rel_id_lookup(person_id: &str, payload: &Value) -> HashMap<(String, String), String> {
    let mut lookup = HashMap::new();
    let person_id = person_id.trim().to_uppercase();
    let person_id = person_id.as_str();

    if let Some(items) = payload
        .get("childAndParentsRelationships")
        .and_then(Value::as_array)
    {
        for item in items {
            let rel_id = item
                .get("id")
                .and_then(Value::as_str)
                .map(ToString::to_string);
            let Some(rel_id) = rel_id else { continue };

            let child_id = resource_id(item, "child");
            let father_id = resource_id(item, "father").or_else(|| resource_id(item, "parent1"));
            let mother_id = resource_id(item, "mother").or_else(|| resource_id(item, "parent2"));

            if child_id.as_deref() == Some(person_id) {
                if let Some(father) = father_id.clone() {
                    lookup.insert((father, "father".to_string()), rel_id.clone());
                }
                if let Some(mother) = mother_id.clone() {
                    lookup.insert((mother, "mother".to_string()), rel_id.clone());
                }
            }

            if father_id.as_deref() == Some(person_id)
                && let Some(child) = child_id.clone()
            {
                lookup.insert((child, "children".to_string()), rel_id.clone());
            }
            if mother_id.as_deref() == Some(person_id)
                && let Some(child) = child_id.clone()
            {
                lookup.insert((child, "children".to_string()), rel_id.clone());
            }
        }
    }

    if let Some(items) = payload.get("coupleRelationships").and_then(Value::as_array) {
        for item in items {
            let rel_id = item
                .get("id")
                .and_then(Value::as_str)
                .map(ToString::to_string);
            let Some(rel_id) = rel_id else { continue };
            let person1 = resource_id(item, "person1");
            let person2 = resource_id(item, "person2");

            if person1.as_deref() == Some(person_id)
                && let Some(p2) = person2.clone()
            {
                lookup.insert((p2, "spouses".to_string()), rel_id.clone());
            }
            if person2.as_deref() == Some(person_id)
                && let Some(p1) = person1.clone()
            {
                lookup.insert((p1, "spouses".to_string()), rel_id.clone());
            }
        }
    }

    if let Some(items) = payload.get("relationships").and_then(Value::as_array) {
        for item in items {
            let rel_id = item
                .get("id")
                .and_then(Value::as_str)
                .map(ToString::to_string);
            let Some(rel_id) = rel_id else { continue };
            let person1 = resource_id(item, "person1");
            let person2 = resource_id(item, "person2");
            let relation_type = item
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_lowercase();

            let (Some(person1), Some(person2)) = (person1, person2) else {
                continue;
            };

            if relation_type.ends_with("parentchild") {
                if person1 == person_id {
                    lookup.insert((person2, "children".to_string()), rel_id.clone());
                }
            } else {
                if person1 == person_id {
                    lookup.insert((person2.clone(), "spouses".to_string()), rel_id.clone());
                }
                if person2 == person_id {
                    lookup.insert((person1.clone(), "spouses".to_string()), rel_id.clone());
                }
            }
        }
    }

    lookup
}

