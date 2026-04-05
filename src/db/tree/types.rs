use std::collections::HashMap;

use serde::Serialize;

#[derive(Debug, Serialize, Clone)]
pub struct PersonSummary {
    pub person_id: String,
    pub name: Option<String>,
    pub gender: Option<String>,
    pub lifespan: Option<String>,
    pub birth_date: Option<String>,
    pub death_date: Option<String>,
    pub is_stub: i64,
    pub portrait_url: Option<String>,
    pub has_parents: bool,
    pub has_children: bool,
    pub has_spouse: bool,
}

#[derive(Debug, Serialize, Clone)]
pub struct TreeLevel {
    pub label: String,
    pub nodes: Vec<PersonSummary>,
}

#[derive(Debug, Serialize, Clone)]
pub struct FamilyTree {
    pub root_person_id: String,
    pub root: PersonSummary,
    pub levels: Vec<TreeLevel>,
    /// child_id -> co-parent spouse_id for the current root (if inferable)
    pub child_coparent_by_child_id: HashMap<String, String>,
    /// Preferred spouse for this root (if inferable); fallback to first spouse.
    pub preferred_spouse_id: Option<String>,
}

#[derive(Debug, Serialize, Clone)]
pub struct PedigreeNode {
    pub slot: u32,
    pub index: usize,
    pub person_id: String,
    pub person: PersonSummary,
}

#[derive(Debug, Serialize, Clone)]
pub struct PedigreeLevel {
    pub generation: u32,
    pub nodes: Vec<PedigreeNode>,
}

#[derive(Debug, Serialize, Clone)]
pub struct PedigreeEdge {
    pub from: u32,
    pub to: u32,
}

#[derive(Debug, Serialize, Clone)]
pub struct PedigreeTree {
    pub root_person_id: String,
    pub root: PersonSummary,
    pub generations: u32,
    pub levels: Vec<PedigreeLevel>,
    pub edges: Vec<PedigreeEdge>,
}

#[derive(Debug, Clone)]
pub struct DescendantNode {
    pub person: PersonSummary,
    pub generation: usize,
    pub child_indices: Vec<usize>,
    pub parent_idx: Option<usize>,
}

#[derive(Debug, Clone, Default)]
pub struct DescendantsTree {
    pub nodes: Vec<DescendantNode>,
}
