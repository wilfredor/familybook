use serde::{Deserialize, Serialize};

use super::person::{DateQualifier, NormalizedDate};

/// Relationship draft to create between two people.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RelationshipDraft {
    pub relationship_type: RelationshipType,
    /// ID of person 1 (already exists in DB).
    pub person1_id: String,
    /// ID of person 2 (can be newly created).
    pub person2_id: String,
    /// Relationship facts (marriage, divorce, ...).
    pub facts: Vec<RelationshipFact>,
    pub notes: Vec<String>,
    /// Keys of existing sources to associate.
    pub source_keys: Vec<String>,
}

impl RelationshipDraft {
    /// Relationship type in the format expected by the `relation_type` column in `relationships`.
    pub fn db_relation_type(&self) -> &'static str {
        self.relationship_type.as_db_str()
    }
}

// ---------------------------------------------------------------------------
// Relationship type
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum RelationshipType {
    /// Couple (spouse, partner).
    Couple,
    /// Parent -> child.
    ParentChild,
    /// Child with both explicit parents (for GEDCOM X childAndParents case).
    ChildAndParents {
        parent1_id: String,
        parent2_id: Option<String>,
    },
}

impl RelationshipType {
    /// Valor almacenado en `relationships.relation_type`.
    ///
    /// Uses the **plural** convention (`"spouses"`, `"children"`) to stay
    /// consistent with the FamilySearch import pipeline in `tree_import.rs`
    /// and the query code in `person_detail`, `export`, and `book`.
    pub fn as_db_str(&self) -> &'static str {
        match self {
            RelationshipType::Couple => "spouses",
            RelationshipType::ParentChild => "children",
            RelationshipType::ChildAndParents { .. } => "children",
        }
    }

    pub fn display_label(&self) -> &'static str {
        match self {
            RelationshipType::Couple => "Spouse",
            RelationshipType::ParentChild => "Padre/Madre → Hijo",
            RelationshipType::ChildAndParents { .. } => "Child with both parents",
        }
    }
}

// ---------------------------------------------------------------------------
// Relationship fact
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RelationshipFact {
    pub fact_type: RelationshipFactType,
    pub date_original: Option<String>,
    pub date_normalized: Option<NormalizedDate>,
    pub date_qualifier: Option<DateQualifier>,
    pub place_original: Option<String>,
    pub place_normalized: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum RelationshipFactType {
    Marriage,
    Divorce,
    Separation,
    Custom(String),
}

impl RelationshipFactType {
    pub fn as_db_str(&self) -> &'static str {
        match self {
            RelationshipFactType::Marriage => "marriage",
            RelationshipFactType::Divorce => "divorce",
            RelationshipFactType::Separation => "separation",
            RelationshipFactType::Custom(_) => "custom",
        }
    }

    pub fn display_label(&self) -> &str {
        match self {
            RelationshipFactType::Marriage => "Marriage",
            RelationshipFactType::Divorce => "Divorce",
            RelationshipFactType::Separation => "Separation",
            RelationshipFactType::Custom(s) => s.as_str(),
        }
    }
}
