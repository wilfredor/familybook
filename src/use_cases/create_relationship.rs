use anyhow::{Context, Result};
use rusqlite::Connection;

use crate::db::relationships;
use crate::domain::relationship::RelationshipDraft;

/// Crea una relación tipada entre dos personas ya existentes en la DB.
///
/// Rechaza con error si:
/// - La relación directa ya existe (evita duplicados silenciosos).
///
/// Para parejas inserta filas simétricas (person1→person2 y person2→person1).
/// Para padre-hijo inserta la fila inversa con tipo "parent".
pub fn create_relationship(
    conn: &Connection,
    draft: &RelationshipDraft,
) -> Result<()> {
    relationships::create_relationship_typed(conn, draft)
        .context("crear relación tipada")
}
