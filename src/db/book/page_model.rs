//! Structured view model for the book view — Fase 25.
//!
//! `BookStructuredView` holds all data needed to render the visual book
//! preview in GPUI without going through raw Markdown.

/// A person as it appears in the visual book preview.
#[derive(Debug, Clone)]
pub struct BookPersonView {
    pub person_id: String,
    pub name: String,
    pub generation: i32,
    pub gender: Option<String>,
    pub lifespan: Option<String>,
    pub birth_date: Option<String>,
    pub birth_place: Option<String>,
    pub death_date: Option<String>,
    pub death_place: Option<String>,
    /// (pid, name) tuples
    pub parents: Vec<(String, String)>,
    pub spouses: Vec<(String, String)>,
    pub children: Vec<(String, String)>,
    pub notes: Vec<String>,
    pub sources: Vec<String>,
    pub is_root: bool,
}

/// The full structured book, ready for visual rendering.
#[derive(Debug, Clone)]
pub struct BookStructuredView {
    pub root_pid: Option<String>,
    pub root_name: String,
    pub total_persons: usize,
    pub today: String,
    /// Persons ordered by generation then name.
    pub persons: Vec<BookPersonView>,
}
