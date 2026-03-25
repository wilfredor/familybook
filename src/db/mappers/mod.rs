/// Database mappers for data transfer and transformation.
///
/// This module contains mappers that convert between:
/// - Database rows (PersonRow, RelationshipSummary) → domain models
/// - Domain models → database DTOs for insertion/update
///
/// Centralizing mappers here follows SRP: mapping logic is separated
/// from SQL query logic, making it easier to maintain and test.

pub mod person_mapper;
pub mod relationship_mapper;
pub mod event_mapper;

pub use person_mapper::PersonMapper;
pub use relationship_mapper::RelationshipMapper;
pub use event_mapper::EventMapper;
