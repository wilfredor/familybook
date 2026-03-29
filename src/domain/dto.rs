use serde::{Deserialize, Serialize};

use super::person::{Gender, PersonDraft};
use super::relationship::RelationshipDraft;
use super::validation::ValidationWarning;

// ---------------------------------------------------------------------------
// Contexto de alta
// ---------------------------------------------------------------------------

/// Origin where the create form was opened. Determines which relationship is created.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum AddPersonContext {
    /// Alta sin vincular a nadie.
    Standalone,
    /// New person will be spouse of `person_id`.
    AsSpouseOf {
        person_id: String,
        person_name: String,
    },
    /// New person will be child of `person_id`.
    AsChildOf {
        parent_id: String,
        parent_name: String,
    },
    /// New person will be parent of `person_id`.
    AsParentOf {
        child_id: String,
        child_name: String,
    },
}

impl AddPersonContext {
    /// Etiqueta del encabezado del modal.
    pub fn header_label(&self) -> &'static str {
        match self {
            Self::Standalone => "Add person",
            Self::AsSpouseOf { .. } => "Add spouse",
            Self::AsChildOf { .. } => "Add child",
            Self::AsParentOf { .. } => "Add parent",
        }
    }

    /// Builds the relationship draft once `new_person_id` is known.
    pub fn into_relationship_draft(self, new_person_id: &str) -> Option<RelationshipDraft> {
        match self {
            Self::Standalone => None,

            Self::AsSpouseOf { person_id, .. } => Some(RelationshipDraft {
                relationship_type: super::relationship::RelationshipType::Couple,
                person1_id: person_id,
                person2_id: new_person_id.to_string(),
                facts: vec![],
                notes: vec![],
                source_keys: vec![],
            }),

            Self::AsChildOf { parent_id, .. } => Some(RelationshipDraft {
                relationship_type: super::relationship::RelationshipType::ParentChild,
                person1_id: parent_id,
                person2_id: new_person_id.to_string(),
                facts: vec![],
                notes: vec![],
                source_keys: vec![],
            }),

            Self::AsParentOf { child_id, .. } => Some(RelationshipDraft {
                relationship_type: super::relationship::RelationshipType::ParentChild,
                person1_id: new_person_id.to_string(),
                person2_id: child_id,
                facts: vec![],
                notes: vec![],
                source_keys: vec![],
            }),
        }
    }
}

// ---------------------------------------------------------------------------
// Create person Request / Response
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct CreatePersonRequest {
    pub draft: PersonDraft,
    pub context: AddPersonContext,
    /// IDs of people explicitly marked by the user as "not the same person".
    /// Allows saving even if probable duplicate candidates exist.
    pub override_duplicate_ids: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct CreatePersonResponse {
    /// ID assigned to the new person (format `GED-NNNNNNN`).
    pub person_id: String,
    /// Indicates whether a family relationship was created.
    pub relationship_created: bool,
    /// Non-blocking process warnings.
    pub warnings: Vec<ValidationWarning>,
}

// ---------------------------------------------------------------------------
// Duplicate search request
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
pub struct FindDuplicatesRequest {
    pub given_name: Option<String>,
    pub surname: Option<String>,
    pub gender: Option<Gender>,
    pub birth_year: Option<i32>,
    pub birth_place: Option<String>,
    /// Person context from which the new one is added (helps refine search).
    pub context_person_id: Option<String>,
}

impl FindDuplicatesRequest {
    /// Builds the request from a person draft.
    pub fn from_draft(draft: &PersonDraft) -> Self {
        let preferred = draft.names.iter().find(|n| n.preferred);
        let given_name = preferred.and_then(|n| n.given_name.clone());
        let surname = preferred.and_then(|n| n.surname.clone());

        let birth_fact = draft
            .facts
            .iter()
            .find(|f| f.fact_type == crate::domain::person::FactType::Birth);
        let birth_year = birth_fact
            .and_then(|f| f.date_normalized.as_ref())
            .map(|d| d.year);
        let birth_place = birth_fact
            .and_then(|f| f.place_normalized.clone())
            .or_else(|| birth_fact.and_then(|f| f.place_original.clone()));

        Self {
            given_name,
            surname,
            gender: Some(draft.gender.clone()),
            birth_year,
            birth_place,
            context_person_id: None,
        }
    }
}

// ---------------------------------------------------------------------------
// Duplicate candidate
// ---------------------------------------------------------------------------

/// Existing person that could be the same as the one being created.
#[derive(Debug, Clone)]
pub struct DuplicateCandidate {
    pub person_id: String,
    pub full_name: String,
    pub gender: String,
    pub birth_display: Option<String>,
    pub death_display: Option<String>,
    /// Context note: "Possible paternal grandfather".
    pub context_note: Option<String>,
    /// Score 0.0-1.0.
    pub score: f32,
    pub confidence: DuplicateConfidence,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DuplicateConfidence {
    /// score < 0.40 - can be ignored silently.
    LowConfidence,
    /// 0.40 <= score < 0.70 - show list but allow save.
    PossibleDuplicate,
    /// score >= 0.70 - block save until user decides.
    ProbableDuplicate,
}

impl DuplicateConfidence {
    pub const LOW_THRESHOLD: f32 = 0.40;
    pub const PROBABLE_THRESHOLD: f32 = 0.70;

    pub fn from_score(score: f32) -> Self {
        if score >= Self::PROBABLE_THRESHOLD {
            Self::ProbableDuplicate
        } else if score >= Self::LOW_THRESHOLD {
            Self::PossibleDuplicate
        } else {
            Self::LowConfidence
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::LowConfidence => "Low confidence",
            Self::PossibleDuplicate => "Possible duplicate",
            Self::ProbableDuplicate => "Probable duplicate",
        }
    }

    /// If true, the "Save" button must remain disabled until resolved.
    pub fn blocks_save(&self) -> bool {
        self == &Self::ProbableDuplicate
    }
}
