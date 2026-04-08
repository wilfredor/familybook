use std::collections::HashMap;

use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension};

use crate::db::external_payloads;
use crate::db::person_facts;

// ---------------------------------------------------------------------------
// Shared data types (used by both queries and builder)
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub(super) struct PersonRow {
    pub person_id: String,
    pub name: Option<String>,
    pub gender: Option<String>,
    pub lifespan: Option<String>,
    pub birth_date: Option<String>,
    pub birth_place: Option<String>,
    pub death_date: Option<String>,
    pub death_place: Option<String>,
}

#[derive(Default)]
pub(super) struct Relationships {
    pub father: Vec<String>,
    pub mother: Vec<String>,
    pub spouses: Vec<String>,
    pub children: Vec<String>,
}

pub(super) struct FactRow {
    pub fact_type: String,
    pub date_original: Option<String>,
    pub place_original: Option<String>,
    pub fact_value: Option<String>,
}

pub(super) struct SourceRow {
    pub title: Option<String>,
    pub url: Option<String>,
}

pub(super) struct BookIndexes {
    pub persons: HashMap<String, PersonRow>,
    pub first_person_id: Option<String>,
    pub rel_index: HashMap<String, Relationships>,
    pub notes_index: HashMap<String, Vec<String>>,
    pub sources_index: HashMap<String, Vec<SourceRow>>,
    pub facts_index: HashMap<String, Vec<FactRow>>,
}

// ---------------------------------------------------------------------------
// DB queries
// ---------------------------------------------------------------------------

pub(super) fn load_book_indexes(conn: &Connection) -> Result<BookIndexes> {
    let mut persons_stmt = conn
        .prepare(
            "
            SELECT person_id, name, gender, lifespan, birth_date, birth_place,
                   death_date, death_place
            FROM persons
            ORDER BY name COLLATE NOCASE, person_id
            ",
        )
        .context("prepare book persons")?;

    let persons_rows = persons_stmt
        .query_map([], |row| {
            Ok(PersonRow {
                person_id: row.get(0)?,
                name: row.get(1)?,
                gender: row.get(2)?,
                lifespan: row.get(3)?,
                birth_date: row.get(4)?,
                birth_place: row.get(5)?,
                death_date: row.get(6)?,
                death_place: row.get(7)?,
            })
        })
        .context("query book persons")?
        .collect::<rusqlite::Result<Vec<_>>>()
        .context("collect book persons")?;

    let mut persons = HashMap::new();
    let mut first_person_id = None;
    for person in persons_rows {
        if first_person_id.is_none() {
            first_person_id = Some(person.person_id.clone());
        }
        persons.insert(person.person_id.clone(), person);
    }

    let mut rel_stmt = conn
        .prepare(
            "
            SELECT person_id, relation_type, related_person_id
            FROM relationships
            ",
        )
        .context("prepare book relationships")?;

    let rel_rows = rel_stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Option<String>>(1)?.unwrap_or_default(),
                row.get::<_, String>(2)?,
            ))
        })
        .context("query book relationships")?;

    let mut rel_index: HashMap<String, Relationships> = HashMap::new();
    for row in rel_rows {
        let (pid, relation_type, related_pid) = row.context("decode book relationship row")?;
        let rels = rel_index.entry(pid).or_default();
        match relation_type.as_str() {
            "father" => rels.father.push(related_pid),
            "mother" => rels.mother.push(related_pid),
            "spouses" | "spouse" => rels.spouses.push(related_pid),
            "children" | "child" => rels.children.push(related_pid),
            _ => {}
        }
    }

    let notes_text_column = if table_has_column(conn, "person_notes", "note_text")
        .context("inspect person_notes columns for book")?
    {
        "note_text"
    } else {
        "text_value"
    };
    let notes_sql = format!("SELECT person_id, {notes_text_column} FROM person_notes");
    let mut notes_stmt = conn.prepare(&notes_sql).context("prepare book notes")?;

    let note_rows = notes_stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Option<String>>(1)?.unwrap_or_default(),
            ))
        })
        .context("query book notes")?;

    let mut notes_index: HashMap<String, Vec<String>> = HashMap::new();
    for row in note_rows {
        let (person_id, note_text) = row.context("decode book note row")?;
        notes_index.entry(person_id).or_default().push(note_text);
    }

    let source_has_url_column = table_has_column(conn, "person_sources", "url")
        .context("inspect person_sources columns for book")?;
    // Always select both url (or NULL placeholder) and raw_json so we can fall
    // back to raw_json extraction when the url column is present but NULL.
    let source_sql = if source_has_url_column {
        "SELECT person_id, title, url, raw_json FROM person_sources".to_string()
    } else {
        "SELECT person_id, title, NULL, raw_json FROM person_sources".to_string()
    };
    let mut sources_stmt = conn.prepare(&source_sql).context("prepare book sources")?;

    let source_rows = sources_stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Option<String>>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<String>>(3)?,
            ))
        })
        .context("query book sources")?;

    let mut sources_index: HashMap<String, Vec<SourceRow>> = HashMap::new();
    for row in source_rows {
        let (person_id, title, direct_url, raw_json) = row.context("decode book source row")?;
        let url = direct_url
            .as_deref()
            .and_then(trim_non_empty)
            .or_else(|| external_payloads::extract_source_url(raw_json.as_deref()));
        sources_index
            .entry(person_id)
            .or_default()
            .push(SourceRow { title, url });
    }

    let mut facts_index: HashMap<String, Vec<FactRow>> = HashMap::new();
    for person_id in persons.keys() {
        let facts = person_facts::list_person_facts(conn, person_id)
            .with_context(|| format!("list book facts for {person_id}"))?;

        if facts.is_empty() {
            continue;
        }

        let mapped = facts
            .into_iter()
            .map(|fact| FactRow {
                fact_type: fact.fact_type,
                date_original: fact.date_original,
                place_original: fact.place_original,
                fact_value: fact.fact_value,
            })
            .collect();

        facts_index.insert(person_id.clone(), mapped);
    }

    Ok(BookIndexes {
        persons,
        first_person_id,
        rel_index,
        notes_index,
        sources_index,
        facts_index,
    })
}

/// Recopila datos DNA para la sección genética del libro (F6).
pub(super) fn query_book_dna_data(
    conn: &Connection,
    person_id: &str,
    person_name: &str,
    level: crate::db::book::page_model::DnaBookLevel,
) -> Result<crate::db::book::page_model::BookDnaData> {
    use crate::db::book::page_model::{BookDnaData, BookDnaMatch, BookMrcaHypothesis, DnaBookLevel};

    // Haplogrupos
    let (y_hap, mt_hap) = conn
        .query_row(
            "SELECT y_haplogroup, mt_haplogroup FROM dna_haplogroups WHERE person_id = ?1",
            [person_id],
            |row| Ok((row.get::<_, Option<String>>(0)?, row.get::<_, Option<String>>(1)?)),
        )
        .unwrap_or((None, None));

    // Estadísticas de matches
    let (total_matches, min_cm, max_cm) = conn
        .query_row(
            "SELECT COUNT(*), MIN(total_cm), MAX(total_cm) FROM dna_matches WHERE person_id = ?1",
            [person_id],
            |row| {
                Ok((
                    row.get::<_, i64>(0)? as usize,
                    row.get::<_, Option<f64>>(1)?,
                    row.get::<_, Option<f64>>(2)?,
                ))
            },
        )
        .unwrap_or((0, None, None));

    // Coincidencias confirmadas en árbol
    let tree_confirmed_count = conn
        .query_row(
            "SELECT COUNT(*) FROM dna_match_links WHERE person_id = ?1 AND status = 'accepted'",
            [person_id],
            |row| row.get::<_, i64>(0),
        )
        .unwrap_or(0) as usize;

    // Conflictos ADN (Extended+)
    let conflict_count = if matches!(level, DnaBookLevel::Extended | DnaBookLevel::Technical) {
        conn.query_row(
            "SELECT COUNT(*) FROM dna_conflicts WHERE person_id = ?1",
            [person_id],
            |row| row.get::<_, i64>(0),
        )
        .unwrap_or(0) as usize
    } else {
        0
    };

    // Top matches
    let match_limit: i64 = match level {
        DnaBookLevel::None | DnaBookLevel::Summary => 10,
        DnaBookLevel::Extended => 25,
        DnaBookLevel::Technical => 100,
    };

    let mut match_stmt = conn.prepare(
        "SELECT m.match_name, m.total_cm, m.segments_count, m.predicted_relationship, m.side,
                l.candidate_person_id
         FROM dna_matches m
         LEFT JOIN dna_match_links l ON l.person_id = m.person_id
             AND l.match_name = m.match_name AND l.status = 'accepted'
         WHERE m.person_id = ?1
         ORDER BY m.total_cm DESC NULLS LAST
         LIMIT ?2",
    )?;

    let top_matches: Vec<BookDnaMatch> = match_stmt
        .query_map([person_id, &match_limit.to_string()], |row| {
            Ok(BookDnaMatch {
                name: row.get::<_, String>(0)?,
                total_cm: row.get::<_, Option<f64>>(1)?,
                segments_count: row.get::<_, Option<i64>>(2)?,
                relationship: row.get::<_, Option<String>>(3)?,
                side: row.get::<_, Option<String>>(4)?,
                tree_person: row.get::<_, Option<String>>(5)?,
            })
        })?
        .filter_map(|r| r.ok())
        .collect();

    // Hipótesis MRCA (solo Technical)
    let mrca_hypotheses = if level == DnaBookLevel::Technical {
        let mut hyp_stmt = conn.prepare(
            "SELECT h.candidate_person_id, h.rank_score, h.converging_matches
             FROM mrca_hypotheses h
             WHERE h.status = 'active'
             ORDER BY h.rank_score DESC
             LIMIT 10",
        )?;
        hyp_stmt
            .query_map([], |row| {
                Ok(BookMrcaHypothesis {
                    candidate_name: row.get::<_, String>(0)?,
                    rank_score: row.get::<_, f64>(1)?,
                    converging_matches: row.get::<_, i64>(2)?,
                })
            })?
            .filter_map(|r| r.ok())
            .collect()
    } else {
        Vec::new()
    };

    Ok(BookDnaData {
        person_name: person_name.to_string(),
        y_haplogroup: y_hap,
        mt_haplogroup: mt_hap,
        total_matches,
        min_cm,
        max_cm,
        tree_confirmed_count,
        top_matches,
        mrca_hypotheses,
        conflict_count,
        level,
    })
}

pub(super) fn today_string(conn: &Connection) -> Result<String> {
    let today = conn
        .query_row(
            "SELECT strftime('%Y-%m-%d', 'now', 'localtime')",
            [],
            |row| row.get::<_, Option<String>>(0),
        )
        .context("query current date")?
        .unwrap_or_else(|| "1970-01-01".to_string());
    Ok(today)
}

pub(super) fn default_root_person_id(conn: &Connection) -> Result<Option<String>> {
    conn.query_row(
        "SELECT value FROM metadata WHERE key = 'default_root_person_id'",
        [],
        |row| row.get(0),
    )
    .optional()
    .context("query metadata default_root_person_id")
}

fn table_has_column(conn: &Connection, table: &str, column: &str) -> Result<bool> {
    anyhow::ensure!(
        is_safe_identifier(table),
        "invalid table identifier for PRAGMA table_info: {table}"
    );
    anyhow::ensure!(
        is_safe_identifier(column),
        "invalid column identifier for PRAGMA table_info: {column}"
    );
    let sql = format!("PRAGMA table_info({table})");
    let mut stmt = conn
        .prepare(&sql)
        .with_context(|| format!("prepare table_info for {table}"))?;

    let rows = stmt
        .query_map([], |row| row.get::<_, String>(1))
        .with_context(|| format!("query table_info for {table}"))?;

    for row in rows {
        if row.context("decode table_info row")? == column {
            return Ok(true);
        }
    }

    Ok(false)
}

fn is_safe_identifier(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

/// Clasifica la calidad de los datos de cada persona.
///
/// Reglas:
/// - Si tiene ≥1 fuente con título → Confirmed
/// - Si tiene fecha de nacimiento Y muerte pero sin fuente → Estimated
/// - Si tiene datos vitales pero sin fuente → Uncertain
/// - Sin datos vitales → Inferred
pub(super) fn classify_person_data_quality(
    indexes: &BookIndexes,
) -> std::collections::HashMap<String, crate::db::book::page_model::DataQuality> {
    use crate::db::book::page_model::DataQuality;
    let mut map = std::collections::HashMap::new();

    for (pid, person) in &indexes.persons {
        let has_source = indexes
            .sources_index
            .get(pid)
            .is_some_and(|srcs| srcs.iter().any(|s| s.title.is_some()));

        let has_birth = person.birth_date.is_some() || person.birth_place.is_some();
        let has_death = person.death_date.is_some() || person.death_place.is_some();
        let has_name = person.name.is_some();

        let quality = if has_source {
            DataQuality::Confirmed
        } else if has_birth && has_death {
            DataQuality::Estimated
        } else if has_birth || has_name {
            DataQuality::Uncertain
        } else {
            DataQuality::Inferred
        };

        map.insert(pid.clone(), quality);
    }

    map
}

/// Calcula la puntuación de riqueza informativa de cada persona.
/// Cuanta más información registrada, mayor puntuación.
///
/// Pesos:
///  - Nombre completo: +2
///  - Fecha nacimiento o muerte: +3 cada una
///  - Lugar nacimiento o muerte: +2 cada uno
///  - Foto/lifespan: +1
///  - Cada nota: +4
///  - Cada fuente: +3
///  - Cada hecho adicional: +2
///  - Padre o madre conocido: +1 cada uno
///  - Cónyuge: +2
///  - Hijo: +1
pub(super) fn score_persons(
    indexes: &BookIndexes,
) -> std::collections::HashMap<String, u32> {
    let mut scores = std::collections::HashMap::new();

    for (pid, person) in &indexes.persons {
        let mut score: u32 = 0;

        if person.name.as_deref().is_some_and(|n| n.contains(' ')) {
            score += 2; // nombre con apellido
        } else if person.name.is_some() {
            score += 1;
        }

        if person.birth_date.is_some() { score += 3; }
        if person.death_date.is_some() { score += 3; }
        if person.birth_place.is_some() { score += 2; }
        if person.death_place.is_some() { score += 2; }
        if person.lifespan.is_some() { score += 1; }

        if let Some(notes) = indexes.notes_index.get(pid) {
            score += (notes.len() as u32) * 4;
        }
        if let Some(sources) = indexes.sources_index.get(pid) {
            score += (sources.len() as u32) * 3;
        }
        if let Some(facts) = indexes.facts_index.get(pid) {
            score += (facts.len() as u32) * 2;
        }

        if let Some(rels) = indexes.rel_index.get(pid) {
            if !rels.father.is_empty() { score += 1; }
            if !rels.mother.is_empty() { score += 1; }
            score += (rels.spouses.len() as u32) * 2;
            score += rels.children.len() as u32;
        }

        scores.insert(pid.clone(), score);
    }

    scores
}

pub(super) fn trim_non_empty(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}
