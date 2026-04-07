use super::export::{GedcomData, SourceRec};

pub(super) fn build_gedcom_lines(data: &GedcomData) -> Vec<String> {
    // Build a stable sorted list of source xrefs for shared SOUR records
    let mut source_keys: Vec<&String> = data.sources.keys().collect();
    source_keys.sort();
    let source_xref: std::collections::HashMap<&str, String> = source_keys
        .iter()
        .enumerate()
        .map(|(i, k)| (k.as_str(), format!("@S{:04}@", i + 1)))
        .collect();

    let mut lines: Vec<String> = vec![
        "0 HEAD".to_string(),
        "1 SOUR FamilyBook".to_string(),
        "1 GEDC".to_string(),
        "2 VERS 5.5.1".to_string(),
        "2 FORM LINEAGE-LINKED".to_string(),
        "1 CHAR UTF-8".to_string(),
    ];

    // INDI records
    for p in &data.persons {
        let Some(xref) = data.person_xref.get(&p.person_id) else {
            continue;
        };
        lines.push(format!("0 {xref} INDI"));

        let ged_name = if let Some((given, surname)) = data.structured_names.get(&p.person_id) {
            gedcom_name_structured(given.as_deref(), surname.as_deref())
        } else {
            gedcom_name(p.name.as_deref())
        };
        lines.push(format!("1 NAME {ged_name}"));

        if let Some(fsid) = data.fsids.get(&p.person_id) {
            lines.push(format!("1 _FSFTID {}", gedcom_clean(fsid)));
        }

        let gender_code = gender_to_gedcom(p.gender.as_deref());
        lines.push(format!("1 SEX {gender_code}"));

        if p.birth_date.is_some() || p.birth_place.is_some() {
            lines.push("1 BIRT".to_string());
            if let Some(bd) = &p.birth_date {
                lines.push(format!("2 DATE {}", gedcom_clean(bd)));
            }
            if let Some(bp) = &p.birth_place {
                lines.push(format!("2 PLAC {}", gedcom_clean(bp)));
            }
        }

        if p.death_date.is_some() || p.death_place.is_some() {
            lines.push("1 DEAT".to_string());
            if let Some(dd) = &p.death_date {
                lines.push(format!("2 DATE {}", gedcom_clean(dd)));
            }
            if let Some(dp) = &p.death_place {
                lines.push(format!("2 PLAC {}", gedcom_clean(dp)));
            }
        }

        // FAMS (families where this person is a spouse)
        for (father, mother) in data.families.keys() {
            if (father == &p.person_id || mother == &p.person_id)
                && let Some(fxref) = data.fam_xref.get(&(father.clone(), mother.clone()))
            {
                lines.push(format!("1 FAMS {fxref}"));
            }
        }

        // FAMC (families where this person is a child)
        for ((father, mother), children) in &data.families {
            if children.contains(&p.person_id)
                && let Some(fxref) = data.fam_xref.get(&(father.clone(), mother.clone()))
            {
                lines.push(format!("1 FAMC {fxref}"));
            }
        }

        // NOTE records for this person
        if let Some(notes) = data.person_notes.get(&p.person_id) {
            for note in notes {
                let text = note.text_value.as_deref().unwrap_or("").trim();
                if text.is_empty() {
                    continue;
                }
                // Subject as NOTE prefix if present
                let full_text =
                    if let Some(subj) = note.subject.as_deref().filter(|s| !s.is_empty()) {
                        format!("{subj}: {text}")
                    } else {
                        text.to_string()
                    };
                emit_note_lines(&mut lines, 1, &full_text);
            }
        }

        // SOUR references for this person
        if let Some(keys) = data.person_source_keys.get(&p.person_id) {
            for key in keys {
                if let Some(sxref) = source_xref.get(key.as_str()) {
                    lines.push(format!("1 SOUR {sxref}"));
                }
            }
        }
    }

    // FAM records
    for ((father_id, mother_id), children) in &data.families {
        let Some(fxref) = data.fam_xref.get(&(father_id.clone(), mother_id.clone())) else {
            continue;
        };
        lines.push(format!("0 {fxref} FAM"));

        if !father_id.is_empty()
            && let Some(hxref) = data.person_xref.get(father_id)
        {
            lines.push(format!("1 HUSB {hxref}"));
        }
        if !mother_id.is_empty()
            && let Some(wxref) = data.person_xref.get(mother_id)
        {
            lines.push(format!("1 WIFE {wxref}"));
        }

        let marr_key = {
            let a = father_id.as_str();
            let b = mother_id.as_str();
            if a <= b {
                (a.to_string(), b.to_string())
            } else {
                (b.to_string(), a.to_string())
            }
        };
        if let Some((marr_date, marr_place)) = data.marriage_facts.get(&marr_key) {
            if marr_date.is_some() || marr_place.is_some() {
                lines.push("1 MARR".to_string());
                if let Some(md) = marr_date {
                    lines.push(format!("2 DATE {}", gedcom_clean(md)));
                }
                if let Some(mp) = marr_place {
                    lines.push(format!("2 PLAC {}", gedcom_clean(mp)));
                }
            }
        }

        let mut sorted_children: Vec<&String> = children.iter().collect();
        sorted_children.sort();
        for child_id in sorted_children {
            if let Some(cxref) = data.person_xref.get(child_id) {
                lines.push(format!("1 CHIL {cxref}"));
            }
        }
    }

    // Shared SOUR records (deduplicated)
    for key in &source_keys {
        let Some(sxref) = source_xref.get(key.as_str()) else {
            continue;
        };
        let Some(src) = data.sources.get(*key) else {
            continue;
        };
        emit_sour_record(&mut lines, sxref, src);
    }

    lines.push("0 TRLR".to_string());
    lines
}

/// Emit a top-level `0 @Sxxx@ SOUR` record with available fields.
fn emit_sour_record(lines: &mut Vec<String>, sxref: &str, src: &SourceRec) {
    lines.push(format!("0 {sxref} SOUR"));
    if let Some(t) = src.title.as_deref().filter(|v| !v.is_empty()) {
        lines.push(format!("1 TITL {}", gedcom_clean(t)));
    }
    if let Some(a) = src.author.as_deref().filter(|v| !v.is_empty()) {
        lines.push(format!("1 AUTH {}", gedcom_clean(a)));
    }
    if let Some(p) = src.publisher.as_deref().filter(|v| !v.is_empty()) {
        let publ = if let Some(y) = src.year_published {
            format!("{p}, {y}")
        } else {
            gedcom_clean(p)
        };
        lines.push(format!("1 PUBL {publ}"));
    }
    if let Some(pg) = src.page_reference.as_deref().filter(|v| !v.is_empty()) {
        lines.push(format!("1 PAGE {}", gedcom_clean(pg)));
    }
    if let Some(repo) = src.repository.as_deref().filter(|v| !v.is_empty()) {
        lines.push(format!("1 REPO {}", gedcom_clean(repo)));
    }
    if let Some(cit) = src.citation.as_deref().filter(|v| !v.is_empty()) {
        emit_note_lines(lines, 1, cit);
    }
    if let Some(url) = src.url.as_deref().filter(|v| !v.is_empty()) {
        lines.push(format!("1 _URL {}", gedcom_clean(url)));
    }
}

/// Emit `{level} NOTE first_line` plus `{level+1} CONT subsequent_lines`.
fn emit_note_lines(lines: &mut Vec<String>, level: u8, text: &str) {
    let mut note_lines = text.lines();
    if let Some(first) = note_lines.next() {
        lines.push(format!("{level} NOTE {}", gedcom_clean(first)));
        let cont_level = level + 1;
        for cont in note_lines {
            lines.push(format!("{cont_level} CONT {}", gedcom_clean(cont)));
        }
    }
}

/// Build GEDCOM NAME tag from structured given_name + surname fields.
pub(super) fn gedcom_name_structured(given: Option<&str>, surname: Option<&str>) -> String {
    match (
        given.map(str::trim).filter(|v| !v.is_empty()),
        surname.map(str::trim).filter(|v| !v.is_empty()),
    ) {
        (Some(g), Some(s)) => format!("{g} /{s}/"),
        (Some(g), None) => format!("{g} /Unknown/"),
        (None, Some(s)) => format!("Unknown /{s}/"),
        (None, None) => "Unknown /Unknown/".to_string(),
    }
}

pub(super) fn gedcom_name(name: Option<&str>) -> String {
    match name {
        None | Some("") => "Unknown /Unknown/".to_string(),
        Some(n) => {
            let parts: Vec<&str> = n.split_whitespace().collect();
            if parts.len() == 1 {
                format!("{} /Unknown/", parts[0])
            } else {
                let surname = parts[parts.len() - 1];
                let given = parts[..parts.len() - 1].join(" ");
                format!("{given} /{surname}/")
            }
        }
    }
}

pub(super) fn gender_to_gedcom(gender: Option<&str>) -> &'static str {
    match gender.and_then(|g| g.chars().next()) {
        Some('M' | 'm') => "M",
        Some('F' | 'f') => "F",
        _ => "U",
    }
}

pub(super) fn gedcom_clean(s: &str) -> String {
    s.replace(['\r', '\n'], " ")
}
