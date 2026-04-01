// Fact extraction helpers for FamilySearch person data.

use serde_json::Value;

use crate::domain::person::{FactType, PersonFact};

use super::dates::parse_fs_date_fields;

pub(super) fn extract_facts(raw: &Value) -> Vec<PersonFact> {
    let Some(facts_arr) = raw.get("facts").and_then(Value::as_array) else {
        return vec![];
    };

    facts_arr
        .iter()
        .enumerate()
        .map(|(i, f)| map_fact(f, i == 0))
        .collect()
}

pub(super) fn map_fact(fact_val: &Value, is_first: bool) -> PersonFact {
    let type_uri = fact_val.get("type").and_then(Value::as_str).unwrap_or("");
    let fact_type = map_fact_type(type_uri);

    // Fecha original (texto libre del usuario / FS)
    let date_original = fact_val
        .pointer("/date/original")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);

    // Fecha formal de FS: "+1935-03-15" → NormalizedDate
    let formal = fact_val.pointer("/date/formal").and_then(Value::as_str);

    let (date_normalized, date_qualifier) = parse_fs_date_fields(formal, date_original.as_deref());

    // Lugar
    let place_original = fact_val
        .pointer("/place/original")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);

    // Text value (occupation, residence, etc.)
    let value = fact_val
        .get("value")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);

    PersonFact {
        fact_type,
        date_original,
        date_normalized,
        date_qualifier,
        place_original,
        place_normalized: None, // normalized later with a place service
        value,
        is_primary: is_first,
    }
}

/// Maps FamilySearch / GEDCOM X URIs to `FactType`.
pub(super) fn map_fact_type(uri: &str) -> FactType {
    // Remove namespace prefix to compare only the fragment
    let fragment = uri.rsplit('/').next().unwrap_or(uri);
    match fragment {
        "Birth" => FactType::Birth,
        "Death" => FactType::Death,
        "Burial" => FactType::Burial,
        "Christening" | "Baptism" => FactType::Christening,
        "Marriage" => FactType::Marriage,
        "Divorce" => FactType::Divorce,
        "Residence" => FactType::Residence,
        "Occupation" => FactType::Occupation,
        other => FactType::Custom(other.to_string()),
    }
}
