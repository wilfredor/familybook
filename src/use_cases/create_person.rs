use anyhow::{Context, Result, bail};

use super::find_duplicates::find_potential_duplicates;
use crate::domain::dto::{
    AddPersonContext, CreatePersonRequest, CreatePersonResponse, DuplicateConfidence,
    FindDuplicatesRequest,
};
use crate::domain::repository::{ExternalIdRepository, PersonRepository, RelationshipRepository};
use crate::domain::validation::PersonValidator;

/// Crea una persona nueva en el arbol genealogico.
///
/// Flujo:
/// 1. Validar el borrador (errores bloqueantes -> error inmediato).
/// 2. Buscar duplicados probables no resueltos -> error si los hay.
/// 3. Insertar la persona (names, facts, notas).
/// 4. Crear la relacion familiar si el contexto lo requiere.
/// 5. Guardar el ID externo si viene en el borrador.
///
/// Devuelve el `person_id` asignado y la lista de advertencias.
///
/// # Dependency Inversion
///
/// This function depends on repository *traits* rather than on a concrete
/// `rusqlite::Connection`.  The caller is responsible for providing an
/// implementation (e.g. the SQLite adapter in `db::adapters`).
pub fn create_person_in_tree(
    repo: &(impl PersonRepository + RelationshipRepository + ExternalIdRepository),
    request: CreatePersonRequest,
) -> Result<CreatePersonResponse> {
    // 1. Validacion de dominio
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

    // 2. Deteccion de duplicados probables no resueltos
    let dup_req = FindDuplicatesRequest::from_draft(&request.draft);
    let candidates = find_potential_duplicates(repo, &dup_req)
        .context("busqueda de duplicados previa al guardado")?;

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
    let person_id = repo
        .create_person(&request.draft)
        .context("insertar persona nueva")?;

    // 4. Crear relacion familiar si el contexto lo indica
    let relationship_created = if request.context != AddPersonContext::Standalone {
        if let Some(rel_draft) = request.context.into_relationship_draft(&person_id) {
            repo.create_relationship(&rel_draft)
                .context("crear relacion familiar")?;
            true
        } else {
            false
        }
    } else {
        false
    };

    // 5. Guardar ID externo si viene en el borrador
    if let Some(ext) = &request.draft.external_id {
        repo.upsert_external_id(&person_id, ext)
            .context("guardar ID externo")?;
    }

    Ok(CreatePersonResponse {
        person_id,
        relationship_created,
        warnings: report.warnings,
    })
}
