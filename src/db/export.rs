use std::collections::HashMap;

use anyhow::{Context, Result};
use rusqlite::Connection;

// ---------------------------------------------------------------------------
// GEDCOM export
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_lines)]
pub fn export_gedcom(conn: &Connection) -> Result<Vec<u8>> {
    // Load all persons
    let mut person_stmt = conn
        .prepare(
            "SELECT person_id, name, gender, birth_date, birth_place, death_date, death_place
             FROM persons
             ORDER BY person_id",
        )
        .context("prepare export_gedcom persons")?;

    #[allow(clippy::items_after_statements)]
    #[derive(Debug)]
    struct PersonRec {
        person_id: String,
        name: Option<String>,
        gender: Option<String>,
        birth_date: Option<String>,
        birth_place: Option<String>,
        death_date: Option<String>,
        death_place: Option<String>,
    }

    let persons: Vec<PersonRec> = person_stmt
        .query_map([], |row| {
            Ok(PersonRec {
                person_id: row.get(0)?,
                name: row.get(1)?,
                gender: row.get(2)?,
                birth_date: row.get(3)?,
                birth_place: row.get(4)?,
                death_date: row.get(5)?,
                death_place: row.get(6)?,
            })
        })
        .context("query persons for gedcom")?
        .collect::<rusqlite::Result<Vec<_>>>()
        .context("collect persons for gedcom")?;

    // Load structured names (preferred) from person_names table
    let mut name_stmt = conn
        .prepare(
            "SELECT person_id, given_name, surname
             FROM person_names
             WHERE preferred = 1",
        )
        .context("prepare export_gedcom person_names")?;
    // person_id -> (given_name, surname)
    let structured_names: HashMap<String, (Option<String>, Option<String>)> = name_stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Option<String>>(1)?,
                row.get::<_, Option<String>>(2)?,
            ))
        })
        .context("query person_names for gedcom")?
        .collect::<rusqlite::Result<Vec<_>>>()
        .context("collect person_names for gedcom")?
        .into_iter()
        .map(|(pid, given, surname)| (pid, (given, surname)))
        .collect();

    // Load FamilySearch IDs from person_external_ids
    let mut fsid_stmt = conn
        .prepare(
            "SELECT person_id, external_id
             FROM person_external_ids
             WHERE source_system = 'familysearch'",
        )
        .context("prepare export_gedcom person_external_ids")?;
    // person_id -> fsid
    let fsids: HashMap<String, String> = fsid_stmt
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .context("query person_external_ids for gedcom")?
        .collect::<rusqlite::Result<Vec<_>>>()
        .context("collect person_external_ids for gedcom")?
        .into_iter()
        .collect();

    // Load marriage facts from relationship_facts
    // Key: canonical spouse pair (smaller_id, larger_id) -> (date, place)
    let mut marr_stmt = conn
        .prepare(
            "SELECT person_id, related_person_id, date_original, place_original
             FROM relationship_facts
             WHERE fact_type = 'Marriage'",
        )
        .context("prepare export_gedcom relationship_facts")?;
    // Build map: (smaller_id, larger_id) -> (date, place)
    let mut marriage_facts: HashMap<(String, String), (Option<String>, Option<String>)> =
        HashMap::new();
    {
        let rows = marr_stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, Option<String>>(3)?,
                ))
            })
            .context("query relationship_facts for gedcom")?
            .collect::<rusqlite::Result<Vec<_>>>()
            .context("collect relationship_facts for gedcom")?;
        for (pid, related, date, place) in rows {
            let key = if pid <= related {
                (pid, related)
            } else {
                (related, pid)
            };
            marriage_facts.entry(key).or_insert((date, place));
        }
    }

    // Load relationships relevant to family building
    let mut rel_stmt = conn
        .prepare(
            "SELECT person_id, relation_type, related_person_id
             FROM relationships
             WHERE relation_type IN ('father', 'mother', 'child', 'children', 'spouse', 'spouses')
             ORDER BY person_id, relation_type, related_person_id",
        )
        .context("prepare export_gedcom relationships")?;

    #[derive(Debug)]
    struct RelRec {
        person_id: String,
        relation_type: String,
        related_person_id: String,
    }

    let rels: Vec<RelRec> = rel_stmt
        .query_map([], |row| {
            Ok(RelRec {
                person_id: row.get(0)?,
                relation_type: row.get(1)?,
                related_person_id: row.get(2)?,
            })
        })
        .context("query relationships for gedcom")?
        .collect::<rusqlite::Result<Vec<_>>>()
        .context("collect relationships for gedcom")?;

    // Build family structures
    // A "family" is identified by a (husband_id, wife_id) pair or a single-parent.
    // Strategy: For each person who has father/mother listed, find or create a family unit.
    // Also spouses create a family if not already linked via children.

    use std::collections::{BTreeMap, HashSet};

    // person -> set of children
    let mut parent_to_children: HashMap<String, HashSet<String>> = HashMap::new();
    // person -> father
    let mut child_to_father: HashMap<String, String> = HashMap::new();
    // person -> mother
    let mut child_to_mother: HashMap<String, String> = HashMap::new();
    // spouse pairs (canonical: smaller_id, larger_id)
    let mut spouse_pairs: HashSet<(String, String)> = HashSet::new();

    for rel in &rels {
        match rel.relation_type.as_str() {
            "father" => {
                child_to_father.insert(rel.person_id.clone(), rel.related_person_id.clone());
                parent_to_children
                    .entry(rel.related_person_id.clone())
                    .or_default()
                    .insert(rel.person_id.clone());
            }
            "mother" => {
                child_to_mother.insert(rel.person_id.clone(), rel.related_person_id.clone());
                parent_to_children
                    .entry(rel.related_person_id.clone())
                    .or_default()
                    .insert(rel.person_id.clone());
            }
            "child" | "children" => {
                parent_to_children
                    .entry(rel.person_id.clone())
                    .or_default()
                    .insert(rel.related_person_id.clone());
            }
            "spouse" | "spouses" => {
                let a = rel.person_id.clone();
                let b = rel.related_person_id.clone();
                let pair = if a <= b { (a, b) } else { (b, a) };
                spouse_pairs.insert(pair);
            }
            _ => {}
        }
    }

    // Build families: (father_opt, mother_opt) -> children set
    // Key: (father_id_or_empty, mother_id_or_empty)
    let mut families: BTreeMap<(String, String), HashSet<String>> = BTreeMap::new();

    // From children perspective
    for p in &persons {
        let father = child_to_father
            .get(&p.person_id)
            .cloned()
            .unwrap_or_default();
        let mother = child_to_mother
            .get(&p.person_id)
            .cloned()
            .unwrap_or_default();
        if !father.is_empty() || !mother.is_empty() {
            families
                .entry((father, mother))
                .or_default()
                .insert(p.person_id.clone());
        }
    }

    // Add spouse-only families (no children yet)
    for (a, b) in &spouse_pairs {
        // Determine gender to assign husband/wife
        let a_gender = persons
            .iter()
            .find(|p| &p.person_id == a)
            .and_then(|p| p.gender.clone());
        let b_gender = persons
            .iter()
            .find(|p| &p.person_id == b)
            .and_then(|p| p.gender.clone());

        let (husband, wife) = match (a_gender.as_deref(), b_gender.as_deref()) {
            (Some(g), _) if g.starts_with('F') || g.starts_with('f') => (b.clone(), a.clone()),
            (_, Some(g)) if g.starts_with('M') || g.starts_with('m') => (a.clone(), b.clone()),
            _ => (a.clone(), b.clone()),
        };

        let key = (husband.clone(), wife.clone());
        // Check for reverse key too
        let rev_key = (wife.clone(), husband.clone());
        if !families.contains_key(&key) && !families.contains_key(&rev_key) {
            families.entry(key).or_default();
        }
    }

    // Assign GEDCOM IDs
    let person_xref: HashMap<String, String> = persons
        .iter()
        .enumerate()
        .map(|(i, p)| (p.person_id.clone(), format!("@I{:04}@", i + 1)))
        .collect();

    let fam_keys: Vec<(String, String)> = families.keys().cloned().collect();
    let fam_xref: HashMap<(String, String), String> = fam_keys
        .iter()
        .enumerate()
        .map(|(i, k)| (k.clone(), format!("@F{:04}@", i + 1)))
        .collect();

    // (all_person_ids was used during family building, not needed below)

    // Build GEDCOM text
    let mut lines: Vec<String> = vec![
        "0 HEAD".to_string(),
        "1 SOUR FamilyBook".to_string(),
        "1 GEDC".to_string(),
        "2 VERS 5.5.1".to_string(),
        "2 FORM LINEAGE-LINKED".to_string(),
        "1 CHAR UTF-8".to_string(),
    ];

    // INDI records
    for p in &persons {
        let xref = match person_xref.get(&p.person_id) {
            Some(x) => x.clone(),
            None => continue,
        };
        lines.push(format!("0 {xref} INDI"));

        // Use structured name from person_names table if available
        let ged_name = if let Some((given, surname)) = structured_names.get(&p.person_id) {
            gedcom_name_structured(given.as_deref(), surname.as_deref())
        } else {
            gedcom_name(p.name.as_deref())
        };
        lines.push(format!("1 NAME {ged_name}"));

        // Emit _FSFTID if available
        if let Some(fsid) = fsids.get(&p.person_id) {
            lines.push(format!("1 _FSFTID {}", gedcom_clean(fsid)));
        }

        let gender_code = gender_to_gedcom(p.gender.as_deref());
        lines.push(format!("1 SEX {gender_code}"));

        // Birth
        let has_birth = p.birth_date.is_some() || p.birth_place.is_some();
        if has_birth {
            lines.push("1 BIRT".to_string());
            if let Some(bd) = &p.birth_date {
                lines.push(format!("2 DATE {}", gedcom_clean(bd)));
            }
            if let Some(bp) = &p.birth_place {
                lines.push(format!("2 PLAC {}", gedcom_clean(bp)));
            }
        }

        // Death
        let has_death = p.death_date.is_some() || p.death_place.is_some();
        if has_death {
            lines.push("1 DEAT".to_string());
            if let Some(dd) = &p.death_date {
                lines.push(format!("2 DATE {}", gedcom_clean(dd)));
            }
            if let Some(dp) = &p.death_place {
                lines.push(format!("2 PLAC {}", gedcom_clean(dp)));
            }
        }

        // FAMS (families where this person is a spouse)
        for (father, mother) in families.keys() {
            if (father == &p.person_id || mother == &p.person_id)
                && let Some(fxref) = fam_xref.get(&(father.clone(), mother.clone()))
            {
                lines.push(format!("1 FAMS {fxref}"));
            }
        }

        // FAMC (families where this person is a child)
        for ((father, mother), children) in &families {
            if children.contains(&p.person_id)
                && let Some(fxref) = fam_xref.get(&(father.clone(), mother.clone()))
            {
                lines.push(format!("1 FAMC {fxref}"));
            }
        }
    }

    // FAM records
    for ((father_id, mother_id), children) in &families {
        let fxref = match fam_xref.get(&(father_id.clone(), mother_id.clone())) {
            Some(x) => x.clone(),
            None => continue,
        };
        lines.push(format!("0 {fxref} FAM"));

        if !father_id.is_empty()
            && let Some(hxref) = person_xref.get(father_id)
        {
            lines.push(format!("1 HUSB {hxref}"));
        }
        if !mother_id.is_empty()
            && let Some(wxref) = person_xref.get(mother_id)
        {
            lines.push(format!("1 WIFE {wxref}"));
        }

        // Marriage date/place from relationship_facts
        let marr_key = {
            let a = father_id.as_str();
            let b = mother_id.as_str();
            if a <= b {
                (a.to_string(), b.to_string())
            } else {
                (b.to_string(), a.to_string())
            }
        };
        if let Some((marr_date, marr_place)) = marriage_facts.get(&marr_key) {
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
            if let Some(cxref) = person_xref.get(child_id) {
                lines.push(format!("1 CHIL {cxref}"));
            }
        }
    }

    lines.push("0 TRLR".to_string());

    let content = lines.join("\r\n") + "\r\n";
    Ok(content.into_bytes())
}

/// Build GEDCOM NAME tag from structured given_name + surname fields.
fn gedcom_name_structured(given: Option<&str>, surname: Option<&str>) -> String {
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

fn gedcom_name(name: Option<&str>) -> String {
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

fn gender_to_gedcom(gender: Option<&str>) -> &'static str {
    match gender.and_then(|g| g.chars().next()) {
        Some('M' | 'm') => "M",
        Some('F' | 'f') => "F",
        _ => "U",
    }
}

fn gedcom_clean(s: &str) -> String {
    s.replace(['\r', '\n'], " ")
}
