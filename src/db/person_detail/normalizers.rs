use super::PersonFact;

pub(super) fn normalize_fact(
    seq: i64,
    fact_type: &str,
    date_original: Option<&str>,
    place_original: Option<&str>,
    fact_value: Option<String>,
    fact_url: Option<String>,
) -> Option<PersonFact> {
    let fact_type = fact_type.trim().to_string();
    let (fact_label, fact_group) = fact_label_group(&fact_type);
    let date_original = trim_to_option(date_original);
    let place_original = trim_to_option(place_original);
    let has_visible_value =
        date_original.is_some() || place_original.is_some() || fact_value.is_some();

    if !has_visible_value {
        return None;
    }

    Some(PersonFact {
        seq,
        fact_type,
        fact_label,
        fact_group,
        date_original,
        place_original,
        fact_value,
        fact_url,
        has_visible_value,
    })
}

pub(super) fn fact_label_group(fact_type: &str) -> (String, String) {
    match fact_type {
        "birth" => ("Birth".to_string(), "standard".to_string()),
        "http://gedcomx.org/Birth" => ("Birth".to_string(), "standard".to_string()),
        "death" => ("Death".to_string(), "standard".to_string()),
        "http://gedcomx.org/Death" => ("Death".to_string(), "standard".to_string()),
        "marriage" => ("Marriage".to_string(), "standard".to_string()),
        "http://gedcomx.org/Marriage" => ("Marriage".to_string(), "standard".to_string()),
        "divorce" => ("Divorce".to_string(), "standard".to_string()),
        "http://gedcomx.org/Divorce" => ("Divorce".to_string(), "standard".to_string()),
        "burial" => ("Burial".to_string(), "standard".to_string()),
        "http://gedcomx.org/Burial" => ("Burial".to_string(), "standard".to_string()),
        "residence" => ("Residence".to_string(), "standard".to_string()),
        "http://gedcomx.org/Residence" => ("Residence".to_string(), "standard".to_string()),
        "occupation" => ("Occupation".to_string(), "standard".to_string()),
        "http://gedcomx.org/Occupation" => ("Occupation".to_string(), "standard".to_string()),
        "education" => ("Education".to_string(), "standard".to_string()),
        "http://gedcomx.org/Education" => ("Education".to_string(), "standard".to_string()),
        "religion" => ("Religion".to_string(), "standard".to_string()),
        "http://gedcomx.org/Religion" => ("Religion".to_string(), "standard".to_string()),
        "military" => ("Military".to_string(), "standard".to_string()),
        "http://gedcomx.org/Military" => ("Military".to_string(), "standard".to_string()),
        "emigration" => ("Emigration".to_string(), "standard".to_string()),
        "http://gedcomx.org/Emigration" => ("Emigration".to_string(), "standard".to_string()),
        "immigration" => ("Immigration".to_string(), "standard".to_string()),
        "http://gedcomx.org/Immigration" => ("Immigration".to_string(), "standard".to_string()),
        "http://gedcomx.org/Census" => ("Census".to_string(), "standard".to_string()),
        "http://gedcomx.org/Naturalization" => {
            ("Naturalization".to_string(), "standard".to_string())
        }
        "christening" => ("Christening".to_string(), "standard".to_string()),
        "http://gedcomx.org/Christening" => ("Christening".to_string(), "standard".to_string()),
        "http://gedcomx.org/Baptism" => ("Baptism".to_string(), "standard".to_string()),
        "http://gedcomx.org/Confirmation" => ("Confirmation".to_string(), "standard".to_string()),
        _ => {
            let last_segment = fact_type.rsplit('/').next().unwrap_or(fact_type).trim();
            let label = if last_segment.is_empty() {
                "Other"
            } else {
                last_segment
            };
            let group = if fact_type.starts_with("http://") || fact_type.starts_with("https://") {
                "custom"
            } else {
                "other"
            };
            (label.to_string(), group.to_string())
        }
    }
}

pub(super) fn extract_biography(
    facts: &[PersonFact],
    note_rows: &[(Option<String>, Option<String>)],
) -> Option<super::PersonBiography> {
    for fact in facts {
        let is_life_sketch =
            fact.fact_type.contains("LifeSketch") || fact.fact_label == "Life Sketch";
        if !is_life_sketch {
            continue;
        }

        if let Some(text) = clean_text_block(fact.fact_value.as_deref()) {
            return Some(super::PersonBiography {
                text,
                source: "life_sketch".to_string(),
                label: if fact.fact_label.trim().is_empty() {
                    "Life Sketch".to_string()
                } else {
                    fact.fact_label.clone()
                },
            });
        }
    }

    let mut first_note: Option<super::PersonBiography> = None;
    for (subject, text_value) in note_rows {
        let Some(text) = clean_text_block(text_value.as_deref()) else {
            continue;
        };

        let label = trim_to_option(subject.as_deref()).unwrap_or_else(|| "Note".to_string());
        let candidate = super::PersonBiography {
            text,
            source: "note".to_string(),
            label,
        };

        if first_note.is_none() {
            first_note = Some(candidate.clone());
        }

        let lower_subject = subject.as_deref().unwrap_or_default().to_ascii_lowercase();
        if lower_subject.contains("sketch") || lower_subject.contains("bio") {
            return Some(candidate);
        }
    }

    first_note
}

pub(super) fn clean_text_block(value: Option<&str>) -> Option<String> {
    let text = trim_to_option(value)?;
    let mut out = String::new();
    let mut blank_run = 0usize;
    for raw_line in text.replace("\r\n", "\n").replace('\r', "\n").split('\n') {
        let line = raw_line.trim_end();
        if line.is_empty() {
            blank_run += 1;
            if blank_run <= 2 {
                out.push('\n');
            }
            continue;
        }

        blank_run = 0;
        out.push_str(line);
        out.push('\n');
    }

    trim_to_option(Some(out.trim_end()))
}

pub(super) fn normalize_relation_group(relation_type: &str) -> String {
    match relation_type {
        "father" => "father".to_string(),
        "mother" => "mother".to_string(),
        "parent" => "parent".to_string(), // generic parent (gender unknown or unset)
        "spouse" | "spouses" => "spouses".to_string(),
        "child" | "children" => "children".to_string(),
        _ => relation_type.to_string(),
    }
}

pub(super) fn trim_to_option(value: Option<&str>) -> Option<String> {
    let value = value?;
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}
