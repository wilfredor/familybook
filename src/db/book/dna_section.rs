//! Constructor de la sección genética del libro (F6).

use anyhow::Result;
use rusqlite::Connection;

use super::page_model::{BookDnaData, BookSelectionConfig, DnaBookLevel};
use super::queries::query_book_dna_data;

/// Construye los datos de la sección genética del libro según el nivel configurado.
/// Retorna `None` si `config.dna_level == DnaBookLevel::None` o no hay datos ADN.
pub(super) fn build_dna_section(
    conn: &Connection,
    root_pid: &Option<String>,
    root_name: &str,
    config: &BookSelectionConfig,
) -> Result<Option<BookDnaData>> {
    if config.dna_level == DnaBookLevel::None {
        return Ok(None);
    }

    let Some(pid) = root_pid.as_deref() else {
        return Ok(None);
    };

    // Verificar que existe persona con datos DNA
    let has_dna: bool = conn
        .query_row(
            "SELECT COUNT(*) FROM dna_matches WHERE person_id = ?1",
            [pid],
            |row| row.get::<_, i64>(0),
        )
        .unwrap_or(0)
        > 0
        || conn
            .query_row(
                "SELECT COUNT(*) FROM dna_haplogroups WHERE person_id = ?1",
                [pid],
                |row| row.get::<_, i64>(0),
            )
            .unwrap_or(0)
            > 0;

    if !has_dna {
        return Ok(None);
    }

    let data = query_book_dna_data(conn, pid, root_name, config.dna_level)?;
    Ok(Some(data))
}
