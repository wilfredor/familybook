use serde::{Deserialize, Serialize};

use super::person::{Gender, PersonDraft};
use super::relationship::RelationshipDraft;
use super::validation::ValidationWarning;

// ---------------------------------------------------------------------------
// Contexto de alta
// ---------------------------------------------------------------------------

/// Desde dónde se abre el formulario de alta. Determina qué relación se crea.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum AddPersonContext {
    /// Alta sin vincular a nadie.
    Standalone,
    /// Nueva persona será cónyuge de `person_id`.
    AsSpouseOf {
        person_id: String,
        person_name: String,
    },
    /// Nueva persona será hijo/a de `person_id`.
    AsChildOf {
        parent_id: String,
        parent_name: String,
    },
    /// Nueva persona será padre/madre de `person_id`.
    AsParentOf {
        child_id: String,
        child_name: String,
    },
}

impl AddPersonContext {
    /// Etiqueta del encabezado del modal.
    pub fn header_label(&self) -> &'static str {
        match self {
            Self::Standalone => "Agregar persona",
            Self::AsSpouseOf { .. } => "Agregar cónyuge",
            Self::AsChildOf { .. } => "Agregar hijo/a",
            Self::AsParentOf { .. } => "Agregar padre/madre",
        }
    }

    /// Genera el borrador de relación una vez que se conoce el `new_person_id`.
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
// Request / Response de creación de persona
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct CreatePersonRequest {
    pub draft: PersonDraft,
    pub context: AddPersonContext,
    /// IDs de personas que el usuario marcó explícitamente como "no es el mismo".
    /// Permite guardar aunque sean candidatos probables de duplicado.
    pub override_duplicate_ids: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct CreatePersonResponse {
    /// ID asignado a la nueva persona (formato `GED-NNNNNNN`).
    pub person_id: String,
    /// Indica si se creó una relación familiar.
    pub relationship_created: bool,
    /// Advertencias no bloqueantes del proceso.
    pub warnings: Vec<ValidationWarning>,
}

// ---------------------------------------------------------------------------
// Request de búsqueda de duplicados
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
pub struct FindDuplicatesRequest {
    pub given_name: Option<String>,
    pub surname: Option<String>,
    pub gender: Option<Gender>,
    pub birth_year: Option<i32>,
    pub birth_place: Option<String>,
    /// Persona desde cuyo contexto se agrega la nueva (ayuda a afinar la búsqueda).
    pub context_person_id: Option<String>,
}

impl FindDuplicatesRequest {
    /// Construye el request a partir de un borrador de persona.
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
// Candidato de duplicado
// ---------------------------------------------------------------------------

/// Persona existente que podría ser la misma que se intenta crear.
#[derive(Debug, Clone)]
pub struct DuplicateCandidate {
    pub person_id: String,
    pub full_name: String,
    pub gender: String,
    pub birth_display: Option<String>,
    pub death_display: Option<String>,
    /// Nota contextual: "Posible abuelo paterno".
    pub context_note: Option<String>,
    /// Puntuación 0.0–1.0.
    pub score: f32,
    pub confidence: DuplicateConfidence,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DuplicateConfidence {
    /// score < 0.40 — puede ignorarse silenciosamente.
    LowConfidence,
    /// 0.40 <= score < 0.70 — mostrar lista pero permitir guardar.
    PossibleDuplicate,
    /// score >= 0.70 — bloquear guardado hasta que el usuario decida.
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
            Self::LowConfidence => "Baja coincidencia",
            Self::PossibleDuplicate => "Posible duplicado",
            Self::ProbableDuplicate => "Probable duplicado",
        }
    }

    /// Si es true, el botón "Guardar" debe estar deshabilitado hasta resolución.
    pub fn blocks_save(&self) -> bool {
        self == &Self::ProbableDuplicate
    }
}
