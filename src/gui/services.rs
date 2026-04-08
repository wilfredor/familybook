//! Service factory methods for `GpuiRoot`.
//!
//! These helpers give the GUI layer a clean way to instantiate application
//! services on demand, without scattering `PersonService::new(&self.db_path)`
//! constructions across every `*_ops.rs` file.

use super::GpuiRoot;
use familybook::application::{DnaService, PersonService, ProjectService};

impl GpuiRoot {
    /// Instantiate a [`PersonService`] bound to the current project database.
    #[allow(dead_code)]
    pub(crate) fn person_service(&self) -> PersonService<'_> {
        PersonService::new(&self.db_path)
    }

    /// Instantiate a [`DnaService`] bound to the current project database.
    #[allow(dead_code)]
    pub(crate) fn dna_service(&self) -> DnaService<'_> {
        DnaService::new(&self.db_path)
    }

    /// Instantiate a [`ProjectService`] bound to the current project database
    /// and assets path.
    #[allow(dead_code)]
    pub(crate) fn project_service(&self) -> ProjectService<'_> {
        ProjectService::new(&self.db_path, &self.assets_path)
    }
}
