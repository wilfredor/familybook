use anyhow::{Context, Result, bail};
use rusqlite::Connection;

use crate::db::{external_ids, people, relationships};
use crate::domain::dto::{
    AddPersonContext, CreatePersonRequest, CreatePersonResponse, DuplicateConfidence,
    FindDuplicatesRequest,
};
use crate::domain::validation::PersonValidator;
use super::find_duplicates::find_potential_duplicates;

/// Crea una persona nueva en el árbol genealógico.
///
/// Flujo:
/// 1. Validar el borrador (errores bloqueantes → error inmediato).
/// 2. Buscar duplicados probables no resueltos → error si los hay.
/// 3. Insertar la persona (names, facts, notas).
/// 4. Crear la relación familiar si el contexto lo requiere.
/// 5. Guardar el ID externo si viene en el borrador.
///
/// Devuelve el `person_id` asignado y la lista de advertencias.
pub fn create_person_in_tree(
    conn: &Connection,
    request: CreatePersonRequest,
) -> Result<CreatePersonResponse> {
    // 1. Validación de dominio
    let report = PersonValidator::validate(&request.draft);
    if !report.is_valid() {
        bail!(
            "validación fallida: {}",
            report
                .blocking
                .iter()
                .map(|e| e.user_message())
                .collect::<Vec<_>>()
                .join("; ")
        );
    }

    // 2. Detección de duplicados probables no resueltos
    let dup_req = FindDuplicatesRequest::from_draft(&request.draft);
    let candidates = find_potential_duplicates(conn, &dup_req)
        .context("búsqueda de duplicados previa al guardado")?;

    let unresolved: Vec<_> = candidates
        .iter()
        .filter(|c| {
            c.confidence == DuplicateConfidence::ProbableDuplicate
                && !request.override_duplicate_ids.contains(&c.person_id)
        })
        .collect();

    if !unresolved.is_empty() {
        let names: Vec<&str> = unresolved.iter().map(|c| c.full_name.as_str()).collect();
        bail!(
            "hay {} duplicado(s) probable(s) sin resolver: {}. \
             Confirma que no es la misma persona antes de guardar.",
            unresolved.len(),
            names.join(", ")
        );
    }

    // 3. Crear la persona
    let person_id = people::create_person_full(conn, &request.draft)
        .context("insertar persona nueva")?;

    // 4. Crear relación familiar si el contexto lo indica
    let relationship_created = if request.context != AddPersonContext::Standalone {
        if let Some(rel_draft) = request.context.into_relationship_draft(&person_id) {
            relationships::create_relationship_typed(conn, &rel_draft)
                .context("crear relación familiar")?;
            true
        } else {
            false
        }
    } else {
        false
    };

    // 5. Guardar ID externo si viene en el borrador
    if let Some(ext) = &request.draft.external_id {
        external_ids::upsert_external_id(conn, &person_id, ext)
            .context("guardar ID externo")?;
    }

    Ok(CreatePersonResponse {
        person_id,
        relationship_created,
        warnings: report.warnings,
    })
}
