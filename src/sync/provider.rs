/// Trait de abstracción para proveedores de datos de personas.
///
/// Desacopla los workers de sync/import de FamilySearch concretamente,
/// permitiendo inyectar mocks en tests o fuentes alternativas (GEDCOM, etc.).
/// Principio DIP: los workers dependen de esta abstracción, no de la implementación.

use anyhow::Result;
use async_trait::async_trait;
use serde_json::Value;

use super::familysearch::{MemoryData, NoteData, PersonData, SourceData};

/// Proveedor de datos de personas para un árbol genealógico remoto.
///
/// Cada método corresponde a un recurso distinto del proveedor externo.
/// Los métodos opcionales (notas, fuentes, recuerdos) pueden retornar
/// `Ok(vec![])` si el proveedor no los soporta.
#[async_trait]
pub trait PersonDataProvider: Send + Sync {
    /// Obtener datos base de una persona por ID.
    async fn get_person(&self, id: &str) -> Result<PersonData>;

    /// Obtener el payload raw de relaciones de una persona.
    ///
    /// Retorna el JSON completo (sin parsear) para ser procesado por los mappers.
    async fn get_person_relationships_payload(&self, id: &str) -> Result<Value>;

    /// Obtener notas asociadas a una persona. Puede retornar `Ok(vec![])`.
    async fn get_person_notes(&self, id: &str) -> Result<Vec<NoteData>>;

    /// Obtener fuentes/citas asociadas a una persona. Puede retornar `Ok(vec![])`.
    async fn get_person_sources(&self, id: &str) -> Result<Vec<SourceData>>;

    /// Obtener memorias/media asociadas a una persona. Puede retornar `Ok(vec![])`.
    async fn get_person_memories(&self, id: &str) -> Result<Vec<MemoryData>>;

    /// Descargar bytes crudos de una URL (imágenes, retratos).
    ///
    /// Retorna `(bytes, content_type_opcional)`.
    async fn fetch_bytes(&self, url: &str) -> Result<(Vec<u8>, Option<String>)>;
}
