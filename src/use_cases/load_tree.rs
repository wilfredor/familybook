use std::sync::Arc;

use anyhow::Result;
use rusqlite::Connection;

use crate::db::tree::{FamilyTree, PedigreeTree};

/// All tree data for a root person consolidated from multiple DB queries.
pub struct TreeSnapshot {
    pub family_tree: Option<Arc<FamilyTree>>,
    pub pedigree: Option<Arc<PedigreeTree>>,
}

/// Load family tree and pedigree for a root person in one place.
/// This consolidates the scattered db::tree:: calls from tree_loading_ops.rs.
pub fn load(conn: &Connection, root_id: &str, pedigree_depth: u32) -> Result<TreeSnapshot> {
    let family_tree = crate::db::tree::get_tree_family(conn, root_id)
        .map_err(|err| anyhow::anyhow!("query family tree: {err:#}"))?
        .map(Arc::new);

    let pedigree = crate::db::tree::get_pedigree(conn, root_id, pedigree_depth)
        .map_err(|err| anyhow::anyhow!("query pedigree: {err:#}"))?
        .map(Arc::new);

    Ok(TreeSnapshot {
        family_tree,
        pedigree,
    })
}
