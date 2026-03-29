/// Converts JSON data from the FamilySearch API to domain types in the `domain` module.
///
/// Designed to be called from `persist_person_bundle` after
/// persisting legacy tables, adding data to v2 tables
/// without breaking the existing flow.
use serde_json::Value;

use crate::domain::person::{
    DateQualifier, ExternalPersonId, FactType, Gender, NameType, NormalizedDate, PersonDraft,
    PersonFact, PersonName,
};

// ---------------------------------------------------------------------------
// Main entry point
// ---------------------------------------------------------------------------

/// Builds a `PersonDraft` from raw FamilySearch JSON.
/// Only used to feed `person_names`, `person_facts_v2`
/// and `person_external_ids`; the draft is not directly persisted via
/// `create_person_full` to avoid breaking existing import flow.
pub fn draft_from_fs_json(person_id: &str, raw: &Value) -> PersonDraft {
    PersonDraft {
        living: extract_living(raw),
        gender: extract_gender(raw),
        names: extract_names(raw),
        facts: extract_facts(raw),
        notes: vec![],
        source_keys: vec![],
        external_id: Some(ExternalPersonId {
            source_system: "familysearch".into(),
            external_id: person_id.to_string(),
        }),
    }
}

// ---------------------------------------------------------------------------
// Living
// ---------------------------------------------------------------------------

fn extract_living(raw: &Value) -> bool {
    // FamilySearch returns "living": true | false in the root JSON
    raw.get("living").and_then(Value::as_bool).unwrap_or(false)
}

// ---------------------------------------------------------------------------
// Gender
// ---------------------------------------------------------------------------

fn extract_gender(raw: &Value) -> Gender {
    // Option 1: structured field {"gender": {"type": "http://gedcomx.org/Male"}}
    let structured = raw.pointer("/gender/type").and_then(Value::as_str);

    // Option 2: display field "/display/gender" -> "Male" | "Female" | "Unknown"
    let display = raw.pointer("/display/gender").and_then(Value::as_str);

    let raw_str = structured.or(display).unwrap_or("");
    Gender::from_db_str(fs_gender_to_db(raw_str))
}

fn fs_gender_to_db(raw: &str) -> &str {
    match raw {
        s if s.ends_with("/Male") || s.eq_ignore_ascii_case("male") => "M",
        s if s.ends_with("/Female") || s.eq_ignore_ascii_case("female") => "F",
        _ => "U",
    }
}

// ---------------------------------------------------------------------------
// Names
// ---------------------------------------------------------------------------

fn extract_names(raw: &Value) -> Vec<PersonName> {
    let Some(names_arr) = raw.get("names").and_then(Value::as_array) else {
        // Fallback: use the display field name
        return fallback_name(raw);
    };

    let mut result: Vec<PersonName> = names_arr.iter().map(map_name).collect();

    // Ensure at least one is marked preferred
    if !result.is_empty() && !result.iter().any(|n| n.preferred) {
        result[0].preferred = true;
    }

    if result.is_empty() {
        result = fallback_name(raw);
    }

    result
}

fn map_name(name_val: &Value) -> PersonName {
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

    PersonName {
        name_type,
        preferred,
        full_text,
        given_name,
        surname,
        prefix: None,
        suffix: None,
        language,
    }
}

fn extract_name_parts(parts: &[Value]) -> (Option<String>, Option<String>) {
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

fn map_name_type(uri: &str) -> NameType {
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
fn fallback_name(raw: &Value) -> Vec<PersonName> {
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

// ---------------------------------------------------------------------------
// Vital facts
// ---------------------------------------------------------------------------

fn extract_facts(raw: &Value) -> Vec<PersonFact> {
    let Some(facts_arr) = raw.get("facts").and_then(Value::as_array) else {
        return vec![];
    };

    facts_arr
        .iter()
        .enumerate()
        .map(|(i, f)| map_fact(f, i == 0))
        .collect()
}

fn map_fact(fact_val: &Value, is_first: bool) -> PersonFact {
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
fn map_fact_type(uri: &str) -> FactType {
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

/// Parses FS formal date and original text to obtain
/// `NormalizedDate` and `DateQualifier`.
///
/// Formal date follows GEDCOM X format: `+YYYY`, `+YYYY-MM`, `+YYYY-MM-DD`.
/// Quality modifiers come from original text: "Abt", "Bef", "Aft", "Est", "Cal".
fn parse_fs_date_fields(
    formal: Option<&str>,
    original: Option<&str>,
) -> (Option<NormalizedDate>, Option<DateQualifier>) {
    let normalized = formal.and_then(parse_formal_date);

    // Try detecting qualifier from original text first,
    // then from the formal date prefix.
    let qualifier = original
        .and_then(parse_qualifier_from_original)
        .or_else(|| formal.and_then(parse_qualifier_from_formal))
        // If there is a normalized date but no detected qualifier -> Exact
        .or_else(|| normalized.as_ref().map(|_| DateQualifier::Exact));

    (normalized, qualifier)
}

/// Parses `+YYYY[-MM[-DD]]` or `A+YYYY[-MM[-DD]]` (approximate prefix).
fn parse_formal_date(formal: &str) -> Option<NormalizedDate> {
    // Remove quality prefixes before the sign
    let s = formal
        .trim()
        .trim_start_matches(|c: char| c.is_alphabetic());
    let s = s.trim_start_matches('+').trim_start_matches('-');

    let parts: Vec<&str> = s.split('-').collect();
    let year = parts.first()?.parse::<i32>().ok()?;
    if !(1000..=2200).contains(&year) {
        return None;
    }
    let month = parts.get(1).and_then(|m| m.parse::<u32>().ok());
    let day = parts.get(2).and_then(|d| d.parse::<u32>().ok());
    Some(NormalizedDate { year, month, day })
}

/// Detecta el calificador desde el texto original de FS.
/// Prefijos comunes: "Abt" (about), "Bef" (before), "Aft" (after),
/// "Est" (estimated), "Cal" (calculated), "Cir" / "Circa" (about).
fn parse_qualifier_from_original(original: &str) -> Option<DateQualifier> {
    let lower = original.trim().to_lowercase();
    if lower.starts_with("abt") || lower.starts_with("ca") || lower.starts_with("cir") {
        return Some(DateQualifier::About);
    }
    if lower.starts_with("bef") {
        return Some(DateQualifier::Before);
    }
    if lower.starts_with("aft") {
        return Some(DateQualifier::After);
    }
    if lower.starts_with("est") {
        return Some(DateQualifier::Estimated);
    }
    if lower.starts_with("cal") {
        return Some(DateQualifier::Calculated);
    }
    None
}

/// Detecta calificador desde la fecha formal de FS (prefijos de una letra).
fn parse_qualifier_from_formal(formal: &str) -> Option<DateQualifier> {
    let s = formal.trim();
    if s.starts_with('A') {
        return Some(DateQualifier::About);
    }
    if s.starts_with('B') {
        return Some(DateQualifier::Before);
    }
    if s.starts_with('F') {
        return Some(DateQualifier::After);
    } // "F" de "Following"?
    None
}

// ---------------------------------------------------------------------------
// Tests unitarios
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn extract_gender_from_structured_json() {
        let raw = json!({"gender": {"type": "http://gedcomx.org/Male"}});
        assert_eq!(extract_gender(&raw), Gender::Male);
    }

    #[test]
    fn extract_gender_from_display_field() {
        let raw = json!({"display": {"gender": "Female"}});
        assert_eq!(extract_gender(&raw), Gender::Female);
    }

    #[test]
    fn extract_gender_unknown_when_missing() {
        let raw = json!({});
        assert_eq!(extract_gender(&raw), Gender::Unknown);
    }

    #[test]
    fn map_fact_type_birth() {
        assert_eq!(map_fact_type("http://gedcomx.org/Birth"), FactType::Birth);
    }

    #[test]
    fn map_fact_type_marriage() {
        assert_eq!(
            map_fact_type("http://gedcomx.org/Marriage"),
            FactType::Marriage
        );
    }

    #[test]
    fn map_fact_type_unknown_becomes_custom() {
        assert_eq!(
            map_fact_type("http://gedcomx.org/MilitaryService"),
            FactType::Custom("MilitaryService".into())
        );
    }

    #[test]
    fn parse_formal_date_full() {
        let d = parse_formal_date("+1935-03-15").unwrap();
        assert_eq!(d.year, 1935);
        assert_eq!(d.month, Some(3));
        assert_eq!(d.day, Some(15));
    }

    #[test]
    fn parse_formal_date_year_only() {
        let d = parse_formal_date("+1935").unwrap();
        assert_eq!(d.year, 1935);
        assert_eq!(d.month, None);
    }

    #[test]
    fn parse_formal_date_with_approximate_prefix() {
        // FS usa "A+1935" para fechas aproximadas en el campo formal
        let d = parse_formal_date("A+1935").unwrap();
        assert_eq!(d.year, 1935);
    }

    #[test]
    fn parse_qualifier_abt_from_original() {
        assert_eq!(
            parse_qualifier_from_original("Abt 1935"),
            Some(DateQualifier::About)
        );
    }

    #[test]
    fn parse_qualifier_bef_from_original() {
        assert_eq!(
            parse_qualifier_from_original("Bef 1900"),
            Some(DateQualifier::Before)
        );
    }

    #[test]
    fn parse_qualifier_none_for_exact_date() {
        assert_eq!(parse_qualifier_from_original("15 March 1935"), None);
    }

    #[test]
    fn extract_names_from_fs_json() {
        let raw = json!({
            "names": [{
                "type": "http://gedcomx.org/BirthName",
                "preferred": true,
                "nameForms": [{
                    "fullText": "John Smith",
                    "parts": [
                        {"type": "http://gedcomx.org/Given",   "value": "Juan"},
                        {"type": "http://gedcomx.org/Surname", "value": "Smith"}
                    ]
                }]
            }]
        });
        let names = extract_names(&raw);
        assert_eq!(names.len(), 1);
        assert_eq!(names[0].full_text, "John Smith");
        assert_eq!(names[0].given_name.as_deref(), Some("Juan"));
        assert_eq!(names[0].surname.as_deref(), Some("Smith"));
        assert!(names[0].preferred);
        assert_eq!(names[0].name_type, NameType::Birth);
    }

    #[test]
    fn fallback_name_from_display_when_no_names_array() {
        let raw = json!({"display": {"name": "Anna Smith"}});
        let names = extract_names(&raw);
        assert_eq!(names.len(), 1);
        assert_eq!(names[0].full_text, "Anna Smith");
        assert!(names[0].preferred);
    }

    #[test]
    fn extract_facts_birth_and_death() {
        let raw = json!({
            "facts": [
                {
                    "type": "http://gedcomx.org/Birth",
                    "date": {"original": "15 Mar 1935", "formal": "+1935-03-15"},
                    "place": {"original": "Boston, Massachusetts, USA"}
                },
                {
                    "type": "http://gedcomx.org/Death",
                    "date": {"original": "Abt 1998", "formal": "A+1998"},
                    "place": {"original": "Boston"}
                }
            ]
        });
        let facts = extract_facts(&raw);
        assert_eq!(facts.len(), 2);

        let birth = &facts[0];
        assert_eq!(birth.fact_type, FactType::Birth);
        assert_eq!(birth.date_original.as_deref(), Some("15 Mar 1935"));
        assert_eq!(birth.date_normalized.as_ref().map(|d| d.year), Some(1935));
        assert_eq!(
            birth.date_normalized.as_ref().and_then(|d| d.month),
            Some(3)
        );
        assert_eq!(birth.date_qualifier, Some(DateQualifier::Exact));
        assert_eq!(
            birth.place_original.as_deref(),
            Some("Boston, Massachusetts, USA")
        );

        let death = &facts[1];
        assert_eq!(death.fact_type, FactType::Death);
        assert_eq!(death.date_qualifier, Some(DateQualifier::About));
    }

    #[test]
    fn draft_from_fs_json_sets_external_id() {
        let raw = json!({
            "display": {"name": "Test Person", "gender": "Male"},
            "living": false
        });
        let draft = draft_from_fs_json("FS-1234", &raw);
        let ext = draft.external_id.unwrap();
        assert_eq!(ext.source_system, "familysearch");
        assert_eq!(ext.external_id, "FS-1234");
    }

    #[test]
    fn extract_living_true() {
        let raw = json!({"living": true});
        assert!(extract_living(&raw));
    }

    #[test]
    fn extract_living_defaults_to_false() {
        let raw = json!({});
        assert!(!extract_living(&raw));
    }
}
