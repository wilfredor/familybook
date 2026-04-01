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
    let source_sql = if source_has_url_column {
        "SELECT person_id, title, url FROM person_sources".to_string()
    } else {
        "SELECT person_id, title, raw_json FROM person_sources".to_string()
    };
    let mut sources_stmt = conn.prepare(&source_sql).context("prepare book sources")?;

    let source_rows = sources_stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Option<String>>(1)?,
                row.get::<_, Option<String>>(2)?,
            ))
        })
        .context("query book sources")?;

    let mut sources_index: HashMap<String, Vec<SourceRow>> = HashMap::new();
    for row in source_rows {
        let (person_id, title, value) = row.context("decode book source row")?;
        let url = if source_has_url_column {
            value.as_deref().and_then(trim_non_empty)
        } else {
            external_payloads::extract_source_url(value.as_deref())
        };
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

pub(super) fn trim_non_empty(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}
