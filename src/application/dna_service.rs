//! DNA service — match, segment and analysis operations.

use std::path::Path;

use anyhow::Result;

use crate::db;
use crate::dna::analysis::{DnaMatchesResponse, DnaSummary};

/// Service for DNA-related use cases.
pub struct DnaService<'a> {
    db_path: &'a Path,
}

impl<'a> DnaService<'a> {
    pub fn new(db_path: &'a Path) -> Self {
        Self { db_path }
    }

    fn conn(&self) -> Result<rusqlite::Connection> {
        db::open_connection(self.db_path)
    }

    /// Fetch the DNA summary (total matches, total cM, etc.) for a person.
    pub fn get_summary(&self, person_id: &str) -> Result<DnaSummary> {
        let conn = self.conn()?;
        crate::dna::analysis::get_dna_summary(&conn, person_id)
    }

    /// Fetch the full DNA matches list for a person.
    pub fn get_matches(&self, person_id: &str) -> Result<DnaMatchesResponse> {
        let conn = self.conn()?;
        crate::dna::analysis::get_dna_matches(&conn, person_id)
    }
}
