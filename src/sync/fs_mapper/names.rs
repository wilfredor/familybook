// Name extraction helpers for FamilySearch person data.

use serde_json::Value;

use crate::domain::person::{NameType, PersonName};

pub(super) fn extract_names(raw: &Value) -> Vec<PersonName> {
    let Some(names_arr) = raw.get("names").and_then(Value::as_array) else {
        // Fallback: use the display field name
        return fallback_name(raw);
    };

    let mut result: Vec<PersonName> = names_arr
        .iter()
        .map(map_name)
        .filter(|name| name.has_content())
        .collect();

    // Ensure at least one is marked preferred
    if !result.is_empty() && !result.iter().any(|n| n.preferred) {
        result[0].preferred = true;
    }

    if result.is_empty() {
        result = fallback_name(raw);
    }

    result
}

pub(super) fn map_name(name_val: &Value) -> PersonName {
    let name_type = map_name_type(name_val.get("type").and_then(Value::as_str).unwrap_or(""));

    let preferred = name_val
        .get("preferred")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    // nameForms[0] contains the name in the primary language
    let form = name_val
        .get("nameForms")
        .and_then(Value::as_array)
        .and_then(|a| a.first());

    let full_text = form
        .and_then(|f| f.get("fullText"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();

    let (given_name, surname) = form
        .and_then(|f| f.get("parts"))
        .and_then(Value::as_array)
        .map(|parts| extract_name_parts(parts))
        .unwrap_or((None, None));

    let language = form
        .and_then(|f| f.get("lang"))
        .and_then(Value::as_str)
        .map(str::to_owned);

    let mut name = PersonName {
        name_type,
        preferred,
        full_text,
        given_name,
        surname,
        prefix: None,
        suffix: None,
        language,
    };
    name.compute_full_text();
    name
}

pub(super) fn extract_name_parts(parts: &[Value]) -> (Option<String>, Option<String>) {
    let mut given = None::<String>;
    let mut surname = None::<String>;

    for part in parts {
        let type_uri = part.get("type").and_then(Value::as_str).unwrap_or("");
        let value = part
            .get("value")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        if value.is_empty() {
            continue;
        }
        if type_uri.ends_with("/Given") || type_uri.ends_with("/GivenName") {
            given = Some(value.to_string());
        } else if type_uri.ends_with("/Surname") {
            surname = Some(value.to_string());
        } else if type_uri.ends_with("/Prefix") {
            // ignore here; PersonName could be extended if needed
        }
    }
    (given, surname)
}

pub(super) fn map_name_type(uri: &str) -> NameType {
    if uri.ends_with("/BirthName") {
        return NameType::Birth;
    }
    if uri.ends_with("/MarriedName") {
        return NameType::Married;
    }
    if uri.ends_with("/AlsoKnownAs") {
        return NameType::Aka;
    }
    NameType::Unknown
}

/// If there is no `names` array in JSON, build a minimal name from `/display/name`.
pub(super) fn fallback_name(raw: &Value) -> Vec<PersonName> {
    let display = raw
        .pointer("/display/name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let Some(display_name) = display else {
        return vec![];
    };

    vec![PersonName {
        name_type: NameType::Birth,
        preferred: true,
        full_text: display_name.to_string(),
        given_name: None,
        surname: None,
        prefix: None,
        suffix: None,
        language: None,
    }]
}
