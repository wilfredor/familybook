/// Métodos de dominio para Person y Relationship.
///
/// Encapsulan lógica de negocio que no depende de persistencia.
/// Estos métodos implementan reglas de dominio (invariantes).
use super::person::{Gender, PersonDraft};
use super::relationship::{RelationshipDraft, RelationshipType};

/// Extensión de métodos para PersonDraft.
impl PersonDraft {
    /// Validar que el draft es válido para inserción.
    pub fn validate(&self) -> Result<(), String> {
        if self.names.is_empty() {
            return Err("Al menos un nombre es requerido".to_string());
        }

        for (i, name) in self.names.iter().enumerate() {
            if name.full_text.trim().is_empty() {
                return Err(format!(
                    "Nombre {}: el texto completo no puede estar vacío",
                    i + 1
                ));
            }
        }

        Ok(())
    }

    /// ¿Tiene un nombre preferido?
    pub fn has_preferred_name(&self) -> bool {
        self.names.iter().any(|n| n.preferred)
    }

    /// Obtener el primer nombre preferido o el primero disponible.
    pub fn primary_name(&self) -> Option<&str> {
        self.names
            .iter()
            .find(|n| n.preferred)
            .or_else(|| self.names.first())
            .map(|n| n.full_text.as_str())
    }

    /// ¿Es una persona viviente?
    pub fn is_living(&self) -> bool {
        self.living
    }

    /// ¿Es de género desconocido?
    pub fn has_unknown_gender(&self) -> bool {
        self.gender == Gender::Unknown
    }

    /// Cantidad de hechos registrados.
    pub fn fact_count(&self) -> usize {
        self.facts.len()
    }

    /// ¿Tiene notas asociadas?
    pub fn has_notes(&self) -> bool {
        !self.notes.is_empty()
    }
}

/// Extensión de métodos para RelationshipDraft.
impl RelationshipDraft {
    /// Validar que la relación es válida.
    pub fn validate(&self) -> Result<(), String> {
        if self.person1_id.is_empty() {
            return Err("person1_id no puede estar vacío".to_string());
        }

        if self.person2_id.is_empty() {
            return Err("person2_id no puede estar vacío".to_string());
        }

        if self.person1_id == self.person2_id {
            return Err("Una persona no puede relacionarse a sí misma".to_string());
        }

        Ok(())
    }

    /// ¿Es una relación simétrica (ambas direcciones son iguales)?
    pub fn is_symmetric(&self) -> bool {
        matches!(self.relationship_type, RelationshipType::Couple)
    }

    /// ¿Es una relación parent-child?
    pub fn is_parent_child(&self) -> bool {
        matches!(
            self.relationship_type,
            RelationshipType::ParentChild | RelationshipType::ChildAndParents { .. }
        )
    }

    /// ¿Es una relación de pareja?
    pub fn is_couple(&self) -> bool {
        matches!(self.relationship_type, RelationshipType::Couple)
    }

    /// Cantidad de hechos en la relación.
    pub fn fact_count(&self) -> usize {
        self.facts.len()
    }

    /// ¿Tiene matrimonio registrado?
    pub fn has_marriage(&self) -> bool {
        self.facts
            .iter()
            .any(|f| f.fact_type == super::relationship::RelationshipFactType::Marriage)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::person::{NameType, PersonName};

    #[test]
    fn person_draft_validate_requires_names() {
        let draft = PersonDraft {
            names: vec![],
            ..Default::default()
        };
        assert!(draft.validate().is_err());
    }

    #[test]
    fn person_draft_validate_empty_name_fails() {
        let draft = PersonDraft {
            names: vec![PersonName {
                name_type: NameType::Birth,
                preferred: false,
                full_text: "   ".to_string(),
                given_name: None,
                surname: None,
                prefix: None,
                suffix: None,
                language: None,
            }],
            ..Default::default()
        };
        assert!(draft.validate().is_err());
    }

    #[test]
    fn person_draft_primary_name_returns_preferred() {
        let draft = PersonDraft {
            names: vec![
                PersonName {
                    name_type: NameType::Birth,
                    preferred: false,
                    full_text: "First".to_string(),
                    given_name: None,
                    surname: None,
                    prefix: None,
                    suffix: None,
                    language: None,
                },
                PersonName {
                    name_type: NameType::Birth,
                    preferred: true,
                    full_text: "Preferred".to_string(),
                    given_name: None,
                    surname: None,
                    prefix: None,
                    suffix: None,
                    language: None,
                },
            ],
            ..Default::default()
        };
        assert_eq!(draft.primary_name(), Some("Preferred"));
    }

    #[test]
    fn person_draft_is_living() {
        let draft = PersonDraft {
            living: true,
            ..Default::default()
        };
        assert!(draft.is_living());
    }

    #[test]
    fn relationship_draft_validate_requires_ids() {
        let draft = RelationshipDraft {
            relationship_type: RelationshipType::Couple,
            person1_id: "".to_string(),
            person2_id: "P2".to_string(),
            facts: vec![],
            notes: vec![],
            source_keys: vec![],
        };
        assert!(draft.validate().is_err());
    }

    #[test]
    fn relationship_draft_validate_rejects_self_relationship() {
        let draft = RelationshipDraft {
            relationship_type: RelationshipType::Couple,
            person1_id: "P1".to_string(),
            person2_id: "P1".to_string(),
            facts: vec![],
            notes: vec![],
            source_keys: vec![],
        };
        assert!(draft.validate().is_err());
    }

    #[test]
    fn relationship_draft_is_couple() {
        let draft = RelationshipDraft {
            relationship_type: RelationshipType::Couple,
            person1_id: "P1".to_string(),
            person2_id: "P2".to_string(),
            facts: vec![],
            notes: vec![],
            source_keys: vec![],
        };
        assert!(draft.is_couple());
        assert!(draft.is_symmetric());
    }

    #[test]
    fn relationship_draft_is_parent_child() {
        let draft = RelationshipDraft {
            relationship_type: RelationshipType::ParentChild,
            person1_id: "P1".to_string(),
            person2_id: "P2".to_string(),
            facts: vec![],
            notes: vec![],
            source_keys: vec![],
        };
        assert!(draft.is_parent_child());
        assert!(!draft.is_couple());
    }
}
