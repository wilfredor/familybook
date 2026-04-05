/// Converts JSON data from the FamilySearch API to domain types in the `domain` module.
///
/// Designed to be called from `persist_person_bundle` after
/// persisting legacy tables, adding data to v2 tables
/// without breaking the existing flow.
use serde_json::Value;

use crate::domain::person::{ExternalPersonId, Gender, PersonDraft};

mod dates;
mod facts;
mod names;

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
        names: names::extract_names(raw),
        facts: facts::extract_facts(raw),
        notes: vec![],
        source_keys: vec![],
        external_id: Some(ExternalPersonId {
            source_system: "familysearch".into(),
            external_id: person_id.to_string(),
        }),
    }
}

pub fn preferred_display_name_from_fs_json(raw: &Value) -> Option<String> {
    let names = names::extract_names(raw);
    names
        .iter()
        .find(|name| name.preferred && name.has_content())
        .or_else(|| names.iter().find(|name| name.has_content()))
        .map(|name| name.full_text.trim().to_string())
        .filter(|name| !name.is_empty())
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
// Tests unitarios
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::person::{DateQualifier, FactType, NameType};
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
        assert_eq!(
            facts::map_fact_type("http://gedcomx.org/Birth"),
            FactType::Birth
        );
    }

    #[test]
    fn map_fact_type_marriage() {
        assert_eq!(
            facts::map_fact_type("http://gedcomx.org/Marriage"),
            FactType::Marriage
        );
    }

    #[test]
    fn map_fact_type_unknown_becomes_custom() {
        assert_eq!(
            facts::map_fact_type("http://gedcomx.org/MilitaryService"),
            FactType::Custom("MilitaryService".into())
        );
    }

    #[test]
    fn parse_formal_date_full() {
        let d = dates::parse_formal_date("+1935-03-15").unwrap();
        assert_eq!(d.year, 1935);
        assert_eq!(d.month, Some(3));
        assert_eq!(d.day, Some(15));
    }

    #[test]
    fn parse_formal_date_year_only() {
        let d = dates::parse_formal_date("+1935").unwrap();
        assert_eq!(d.year, 1935);
        assert_eq!(d.month, None);
    }

    #[test]
    fn parse_formal_date_with_approximate_prefix() {
        // FS usa "A+1935" para fechas aproximadas en el campo formal
        let d = dates::parse_formal_date("A+1935").unwrap();
        assert_eq!(d.year, 1935);
    }

    #[test]
    fn parse_qualifier_abt_from_original() {
        assert_eq!(
            dates::parse_qualifier_from_original("Abt 1935"),
            Some(DateQualifier::About)
        );
    }

    #[test]
    fn parse_qualifier_bef_from_original() {
        assert_eq!(
            dates::parse_qualifier_from_original("Bef 1900"),
            Some(DateQualifier::Before)
        );
    }

    #[test]
    fn parse_qualifier_none_for_exact_date() {
        assert_eq!(dates::parse_qualifier_from_original("15 March 1935"), None);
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
        let extracted_names = names::extract_names(&raw);
        assert_eq!(extracted_names.len(), 1);
        assert_eq!(extracted_names[0].full_text, "John Smith");
        assert_eq!(extracted_names[0].given_name.as_deref(), Some("Juan"));
        assert_eq!(extracted_names[0].surname.as_deref(), Some("Smith"));
        assert!(extracted_names[0].preferred);
        assert_eq!(extracted_names[0].name_type, NameType::Birth);
    }

    #[test]
    fn fallback_name_from_display_when_no_names_array() {
        let raw = json!({"display": {"name": "Anna Smith"}});
        let extracted_names = names::extract_names(&raw);
        assert_eq!(extracted_names.len(), 1);
        assert_eq!(extracted_names[0].full_text, "Anna Smith");
        assert!(extracted_names[0].preferred);
    }

    #[test]
    fn extract_names_builds_full_text_from_parts_when_missing() {
        let raw = json!({
            "names": [{
                "preferred": true,
                "nameForms": [{
                    "parts": [
                        {"type": "http://gedcomx.org/Given", "value": "Ana"},
                        {"type": "http://gedcomx.org/Surname", "value": "Pérez"}
                    ]
                }]
            }]
        });

        let extracted_names = names::extract_names(&raw);
        assert_eq!(extracted_names.len(), 1);
        assert_eq!(extracted_names[0].full_text, "Ana Pérez");
        assert!(extracted_names[0].preferred);
    }

    #[test]
    fn preferred_display_name_uses_structured_name_when_display_is_missing() {
        let raw = json!({
            "names": [{
                "preferred": true,
                "nameForms": [{
                    "parts": [
                        {"type": "http://gedcomx.org/Given", "value": "Luis"},
                        {"type": "http://gedcomx.org/Surname", "value": "García"}
                    ]
                }]
            }]
        });

        assert_eq!(
            preferred_display_name_from_fs_json(&raw).as_deref(),
            Some("Luis García")
        );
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
        let extracted_facts = facts::extract_facts(&raw);
        assert_eq!(extracted_facts.len(), 2);

        let birth = &extracted_facts[0];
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

        let death = &extracted_facts[1];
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
