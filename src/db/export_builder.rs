use super::export::GedcomData;

pub(super) fn build_gedcom_lines(data: &GedcomData) -> Vec<String> {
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

    lines.push("0 TRLR".to_string());
    lines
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
