use anyhow::{Context, Result};
use rusqlite::{Connection, params};

use crate::domain::person::{NameType, PersonName};

// ---------------------------------------------------------------------------
// Row type
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct PersonNameRow {
    pub id: i64,
    pub person_id: String,
    pub name_type: String,
    pub preferred: bool,
    pub full_text: String,
    pub given_name: Option<String>,
    pub surname: Option<String>,
    pub prefix: Option<String>,
    pub suffix: Option<String>,
    pub language: Option<String>,
}

fn map_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<PersonNameRow> {
    Ok(PersonNameRow {
        id:         row.get(0)?,
        person_id:  row.get(1)?,
        name_type:  row.get(2)?,
        preferred:  row.get::<_, i64>(3)? != 0,
        full_text:  row.get(4)?,
        given_name: row.get(5)?,
        surname:    row.get(6)?,
        prefix:     row.get(7)?,
        suffix:     row.get(8)?,
        language:   row.get(9)?,
    })
}

// ---------------------------------------------------------------------------
// Write
// ---------------------------------------------------------------------------

/// Inserta un nombre estructurado y devuelve su `id`.
pub fn insert_person_name(
    conn: &Connection,
    person_id: &str,
    name: &PersonName,
) -> Result<i64> {
    conn.execute(
        "
        INSERT INTO person_names
            (person_id, name_type, preferred, full_text, given_name, surname,
             prefix, suffix, language)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
        ",
        params![
            person_id,
            name.name_type.as_db_str(),
            name.preferred as i64,
            name.full_text,
            name.given_name,
            name.surname,
            name.prefix,
            name.suffix,
            name.language,
        ],
    )
    .context("insert person_name row")?;
    Ok(conn.last_insert_rowid())
}

/// Marca todos los nombres de la persona como no-preferidos (paso previo a
/// establecer uno nuevo como preferido).
pub fn clear_preferred_names(conn: &Connection, person_id: &str) -> Result<()> {
    conn.execute(
        "UPDATE person_names SET preferred = 0 WHERE person_id = ?1",
        params![person_id],
    )
    .context("clear preferred person_names")?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Read
// ---------------------------------------------------------------------------

/// Lista todos los nombres de una persona, preferido primero.
pub fn list_person_names(conn: &Connection, person_id: &str) -> Result<Vec<PersonNameRow>> {
    let mut stmt = conn
        .prepare(
            "
            SELECT id, person_id, name_type, preferred, full_text,
                   given_name, surname, prefix, suffix, language
            FROM person_names
            WHERE person_id = ?1
            ORDER BY preferred DESC, id ASC
            ",
        )
        .context("prepare list_person_names")?;

    let rows = stmt
        .query_map(params![person_id], map_row)
        .context("query list_person_names")?
        .collect::<rusqlite::Result<Vec<_>>>()
        .context("collect list_person_names")?;

    Ok(rows)
}

/// Devuelve el nombre preferido de la persona, o `None` si no existe ninguno.
pub fn get_preferred_name(conn: &Connection, person_id: &str) -> Result<Option<PersonNameRow>> {
    let mut stmt = conn
        .prepare(
            "
            SELECT id, person_id, name_type, preferred, full_text,
                   given_name, surname, prefix, suffix, language
            FROM person_names
            WHERE person_id = ?1 AND preferred = 1
            LIMIT 1
            ",
        )
        .context("prepare get_preferred_name")?;

    let mut rows = stmt
        .query_map(params![person_id], map_row)
        .context("query get_preferred_name")?;

    rows.next()
        .transpose()
        .context("map get_preferred_name row")
}

impl NameType {
    fn from_db_str(s: &str) -> Self {
        match s {
            "birth"   => NameType::Birth,
            "married" => NameType::Married,
            "aka"     => NameType::Aka,
            _         => NameType::Unknown,
        }
    }
}

impl From<PersonNameRow> for PersonName {
    fn from(row: PersonNameRow) -> Self {
        Self {
            name_type:  NameType::from_db_str(&row.name_type),
            preferred:  row.preferred,
            full_text:  row.full_text,
            given_name: row.given_name,
            surname:    row.surname,
            prefix:     row.prefix,
            suffix:     row.suffix,
            language:   row.language,
        }
    }
}
