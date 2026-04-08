//! Project service — open, save and close `.fbook` project files.
//!
//! Thin wrapper over `fbook::import` and `fbook::export` that provides
//! a consistent API for the GUI layer.

use std::path::Path;

use anyhow::Result;

use crate::db;
use crate::fbook;

/// Service for project file (`.fbook`) operations.
pub struct ProjectService<'a> {
    db_path: &'a Path,
    assets_path: &'a Path,
}

impl<'a> ProjectService<'a> {
    pub fn new(db_path: &'a Path, assets_path: &'a Path) -> Self {
        Self { db_path, assets_path }
    }

    fn conn(&self) -> Result<rusqlite::Connection> {
        db::open_connection(self.db_path)
    }

    /// Peek at the manifest of a `.fbook` file without fully importing it.
    pub fn peek_manifest(&self, path: &Path) -> Result<fbook::import::FbookManifest> {
        fbook::import::peek_fbook_manifest(path)
    }

    /// Import a `.fbook` archive into the service's target database.
    pub fn import(&self, fbook_path: &Path) -> Result<fbook::import::ImportReport> {
        let mut conn = self.conn()?;
        fbook::import::import_fbook(&mut conn, self.assets_path, fbook_path)
    }

    /// Export the current database to a `.fbook` archive at `dest_path`.
    pub fn export(&self, dest_path: &Path) -> Result<fbook::export::FbookManifest> {
        let mut conn = self.conn()?;
        fbook::export::export_fbook(&mut conn, self.assets_path, dest_path)
    }
}
