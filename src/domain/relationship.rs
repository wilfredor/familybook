use serde::{Deserialize, Serialize};

use super::person::{DateQualifier, NormalizedDate};

/// Borrador de relación a crear entre dos personas.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RelationshipDraft {
    pub relationship_type: RelationshipType,
    /// ID de la persona 1 (ya existe en DB).
    pub person1_id: String,
    /// ID de la persona 2 (puede ser recién creada).
    pub person2_id: String,
    /// Hechos de la relación (matrimonio, divorcio…).
    pub facts: Vec<RelationshipFact>,
    pub notes: Vec<String>,
    /// Claves de fuentes ya existentes a asociar.
    pub source_keys: Vec<String>,
}

impl RelationshipDraft {
    /// Tipo de relación en el formato que espera la columna `relation_type` de `relationships`.
    pub fn db_relation_type(&self) -> &'static str {
        self.relationship_type.as_db_str()
    }
}

// ---------------------------------------------------------------------------
// Tipo de relación
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum RelationshipType {
    /// Pareja (cónyuge, compañero).
    Couple,
    /// Padre/madre → hijo.
    ParentChild,
    /// Hijo con sus dos padres explícitos (para el caso de childAndParents de GEDCOM X).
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
            RelationshipType::Couple => "Cónyuge",
            RelationshipType::ParentChild => "Padre/Madre → Hijo",
            RelationshipType::ChildAndParents { .. } => "Hijo con ambos padres",
        }
    }
}

// ---------------------------------------------------------------------------
// Hecho de relación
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
            RelationshipFactType::Marriage => "Matrimonio",
            RelationshipFactType::Divorce => "Divorcio",
            RelationshipFactType::Separation => "Separación",
            RelationshipFactType::Custom(s) => s.as_str(),
        }
    }
}
