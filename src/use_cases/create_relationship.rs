use anyhow::{Context, Result};

use crate::domain::relationship::RelationshipDraft;
use crate::domain::repository::RelationshipRepository;

/// Crea una relacion tipada entre dos personas ya existentes en la DB.
///
/// Rechaza con error si:
/// - La relacion directa ya existe (evita duplicados silenciosos).
///
/// Para parejas inserta filas simetricas (person1->person2 y person2->person1).
/// Para padre-hijo inserta la fila inversa con tipo "parent".
///
/// # Dependency Inversion
///
/// Accepts any `RelationshipRepository` instead of a concrete connection.
pub fn create_relationship(
    repo: &impl RelationshipRepository,
    draft: &RelationshipDraft,
) -> Result<()> {
    repo.create_relationship(draft)
        .context("crear relacion tipada")
}
