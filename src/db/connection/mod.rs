mod graph;
mod views;

pub use graph::describe_path_relationship;
pub use views::{get_connection_view, get_hub_connection_view, get_multi_connection_view};

use serde::Serialize;

// ---------------------------------------------------------------------------
// Shared types (used by both graph and view layers)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
pub struct PersonMap {
    pub person_id: String,
    pub name: Option<String>,
    pub gender: Option<String>,
    pub lifespan: Option<String>,
    pub birth_date: Option<String>,
    pub death_date: Option<String>,
    /// 0 = fully fetched, 1 = stub
    pub is_stub: i64,
    pub portrait_local_path: Option<String>,
    pub portrait_url: Option<String>,
}

impl PersonMap {
    pub(self) fn stub(person_id: impl Into<String>) -> Self {
        Self {
            person_id: person_id.into(),
            name: None,
            gender: None,
            lifespan: None,
            birth_date: None,
            death_date: None,
            is_stub: 1,
            portrait_local_path: None,
            portrait_url: None,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct PathStep {
    pub person: PersonMap,
    pub edge_to_next: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PathResult {
    pub steps: Vec<PathStep>,
    pub relationship: String,
    pub length: usize,
}

#[derive(Debug, Serialize)]
pub struct ConnectionView {
    pub source: PersonMap,
    pub target: PersonMap,
    /// Legacy first-path steps
    pub path: Vec<PathStep>,
    pub paths: Vec<PathResult>,
    pub found: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub relationship: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct MultiConnectionEntry {
    pub source: PersonMap,
    pub target: PersonMap,
    pub paths: Vec<PathResult>,
    pub found: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub relationship: Option<String>,
}
