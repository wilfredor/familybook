/// Abstraction trait for person data providers.
///
/// Decouples sync/import workers from FamilySearch implementation,
/// allowing mock injection in tests or alternative sources (GEDCOM, etc.).
/// DIP principle: workers depend on this abstraction, not implementation.
use anyhow::Result;
use async_trait::async_trait;
use serde_json::Value;

use super::familysearch::{MemoryData, NoteData, PersonData, SourceData};

/// Person data provider for a remote family tree.
///
/// Each method maps to a different external provider resource.
/// Optional methods (notes, sources, memories) may return
/// `Ok(vec![])` if the provider does not support them.
#[async_trait]
pub trait PersonDataProvider: Send + Sync {
    /// Get base person data by ID.
    async fn get_person(&self, id: &str) -> Result<PersonData>;

    /// Get raw relationships payload for a person.
    ///
    /// Returns full JSON (unparsed) to be processed by mappers.
    async fn get_person_relationships_payload(&self, id: &str) -> Result<Value>;

    /// Get notes associated with a person. May return `Ok(vec![])`.
    async fn get_person_notes(&self, id: &str) -> Result<Vec<NoteData>>;

    /// Get sources/citations associated with a person. May return `Ok(vec![])`.
    async fn get_person_sources(&self, id: &str) -> Result<Vec<SourceData>>;

    /// Get memories/media associated with a person. May return `Ok(vec![])`.
    async fn get_person_memories(&self, id: &str) -> Result<Vec<MemoryData>>;

    /// Download raw bytes from a URL (images, portraits).
    ///
    /// Returns `(bytes, optional_content_type)`.
    async fn fetch_bytes(&self, url: &str) -> Result<(Vec<u8>, Option<String>)>;
}
