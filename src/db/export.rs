use std::collections::{BTreeMap, HashMap, HashSet};

use anyhow::{Context, Result};
use rusqlite::Connection;

use super::export_builder::build_gedcom_lines;

// ---------------------------------------------------------------------------
// GEDCOM export
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub(super) struct PersonRec {
    pub(super) person_id: String,
    pub(super) name: Option<String>,
    pub(super) gender: Option<String>,
    pub(super) birth_date: Option<String>,
    pub(super) birth_place: Option<String>,
    pub(super) death_date: Option<String>,
    pub(super) death_place: Option<String>,
}

#[derive(Debug)]
pub(super) struct RelRec {
    pub(super) person_id: String,
    pub(super) relation_type: String,
    pub(super) related_person_id: String,
}

#[allow(dead_code)]
#[derive(Debug)]
pub(super) struct NoteRec {
    pub(super) subject: Option<String>,
    pub(super) text_value: Option<String>,
    pub(super) note_type: String,
}

#[derive(Debug)]
pub(super) struct SourceRec {
    pub(super) source_key: String,
    pub(super) title: Option<String>,
    pub(super) author: Option<String>,
    pub(super) publisher: Option<String>,
    pub(super) year_published: Option<i64>,
    pub(super) citation: Option<String>,
    pub(super) url: Option<String>,
    pub(super) page_reference: Option<String>,
    pub(super) repository: Option<String>,
}

pub(super) struct GedcomData {
    pub(super) persons: Vec<PersonRec>,
    pub(super) structured_names: HashMap<String, (Option<String>, Option<String>)>,
    pub(super) fsids: HashMap<String, String>,
    pub(super) marriage_facts: HashMap<(String, String), (Option<String>, Option<String>)>,
    pub(super) families: BTreeMap<(String, String), HashSet<String>>,
    pub(super) person_xref: HashMap<String, String>,
    pub(super) fam_xref: HashMap<(String, String), String>,
    /// person_id → list of notes
    pub(super) person_notes: HashMap<String, Vec<NoteRec>>,
    /// person_id → list of source keys
    pub(super) person_source_keys: HashMap<String, Vec<String>>,
    /// source_key → source record (deduplicated shared SOUR records)
    pub(super) sources: HashMap<String, SourceRec>,
}

pub fn export_gedcom(conn: &Connection) -> Result<Vec<u8>> {
    let data = load_gedcom_data(conn)?;
    let lines = build_gedcom_lines(&data);
    let content = lines.join("\r\n") + "\r\n";
    Ok(content.into_bytes())
}

fn load_gedcom_data(conn: &Connection) -> Result<GedcomData> {
    // Load all persons
    let mut person_stmt = conn
        .prepare(
            "SELECT person_id, name, gender, birth_date, birth_place, death_date, death_place
             FROM persons
             ORDER BY person_id",
        )
        .context("prepare export_gedcom persons")?;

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
    let mut parent_to_children: HashMap<String, HashSet<String>> = HashMap::new();
    let mut child_to_father: HashMap<String, String> = HashMap::new();
    let mut child_to_mother: HashMap<String, String> = HashMap::new();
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

    // Build families: (father_id_or_empty, mother_id_or_empty) -> children set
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
        let rev_key = (wife.clone(), husband.clone());
        if !families.contains_key(&key) && !families.contains_key(&rev_key) {
            families.entry(key).or_default();
        }
    }

    // Suppress unused warning: parent_to_children is used implicitly through the build loop
    drop(parent_to_children);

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

    // Load non-private notes per person
    let mut notes_stmt = conn
        .prepare(
            "SELECT person_id, subject, text_value, note_type
             FROM person_notes
             WHERE is_private = 0
             ORDER BY person_id, sort_order",
        )
        .context("prepare export_gedcom person_notes")?;
    let mut person_notes: HashMap<String, Vec<NoteRec>> = HashMap::new();
    {
        let rows = notes_stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    NoteRec {
                        subject: row.get(1)?,
                        text_value: row.get(2)?,
                        note_type: row
                            .get::<_, Option<String>>(3)?
                            .unwrap_or_else(|| "general".to_string()),
                    },
                ))
            })
            .context("query person_notes for gedcom")?
            .collect::<rusqlite::Result<Vec<_>>>()
            .context("collect person_notes for gedcom")?;
        for (pid, note) in rows {
            person_notes.entry(pid).or_default().push(note);
        }
    }

    // Load sources per person (deduplicated by source_key for shared SOUR records)
    let mut src_stmt = conn
        .prepare(
            "SELECT person_id, source_key, title, author, publisher,
                    year_published, citation, url, page_reference, repository
             FROM person_sources
             ORDER BY person_id, source_key",
        )
        .context("prepare export_gedcom person_sources")?;
    let mut person_source_keys: HashMap<String, Vec<String>> = HashMap::new();
    let mut sources: HashMap<String, SourceRec> = HashMap::new();
    {
        let rows = src_stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    SourceRec {
                        source_key: row.get(1)?,
                        title: row.get(2)?,
                        author: row.get(3)?,
                        publisher: row.get(4)?,
                        year_published: row.get(5)?,
                        citation: row.get(6)?,
                        url: row.get(7)?,
                        page_reference: row.get(8)?,
                        repository: row.get(9)?,
                    },
                ))
            })
            .context("query person_sources for gedcom")?
            .collect::<rusqlite::Result<Vec<_>>>()
            .context("collect person_sources for gedcom")?;
        for (pid, src) in rows {
            person_source_keys
                .entry(pid)
                .or_default()
                .push(src.source_key.clone());
            sources.entry(src.source_key.clone()).or_insert(src);
        }
    }

    Ok(GedcomData {
        persons,
        structured_names,
        fsids,
        marriage_facts,
        families,
        person_xref,
        fam_xref,
        person_notes,
        person_source_keys,
        sources,
    })
}
