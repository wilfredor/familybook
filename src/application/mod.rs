//! Application service layer.
//!
//! Services encapsulate use-case logic and mediate between the GUI layer and
//! the database/domain layers. GUI `*_ops.rs` files should prefer calling
//! services rather than issuing SQL directly — this enables testing without
//! a live database and centralises error handling.
//!
//! # Current services
//! - [`PersonService`]   — CRUD for persons and relationships
//! - [`DnaService`]      — DNA match/segment/analysis operations
//! - [`ProjectService`]  — open/save/close `.fbook` project files

pub mod dna_service;
pub mod person_service;
pub mod project_service;

pub use dna_service::DnaService;
pub use person_service::PersonService;
pub use project_service::ProjectService;
