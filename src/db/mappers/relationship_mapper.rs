/// Mappers for Relationship entity.

use crate::db::relationships::RelationshipRow;

/// Mapper for Relationship-related types.
pub struct RelationshipMapper;

impl RelationshipMapper {
    /// Convert a RelationshipRow (DB) to a display model.
    pub fn row_to_display(row: &RelationshipRow) -> RelationshipDisplay {
        RelationshipDisplay {
            person_id: row.person_id.clone(),
            relation_type: Self::relation_type_display(&row.relation_type),
            related_person_id: row.related_person_id.clone(),
            updated_at: row.updated_at.clone(),
        }
    }

    /// Get a human-readable label for a relation type.
    pub fn relation_type_display(db_type: &str) -> String {
        match db_type {
            "spouse" => "Esposo/a".to_string(),
            "parent" => "Padre/Madre".to_string(),
            "father" => "Padre".to_string(),
            "mother" => "Madre".to_string(),
            "child" => "Hijo/a".to_string(),
            "sibling" => "Hermano/a".to_string(),
            other => other.to_string(),
        }
    }

    /// Infer the inverse relationship type.
    pub fn inverse_relation_type(relation_type: &str) -> &'static str {
        match relation_type {
            "spouse" => "spouse",
            "parent" => "child",
            "child" => "parent",
            "father" => "child",
            "mother" => "child",
            "sibling" => "sibling",
            _ => "related",
        }
    }
}

/// Display model for a relationship.
#[derive(Debug, Clone)]
pub struct RelationshipDisplay {
    pub person_id: String,
    pub relation_type: String,
    pub related_person_id: String,
    pub updated_at: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inverse_relation_type_spouse_is_symmetric() {
        assert_eq!(
            RelationshipMapper::inverse_relation_type("spouse"),
            "spouse"
        );
    }

    #[test]
    fn inverse_relation_type_parent_child() {
        assert_eq!(
            RelationshipMapper::inverse_relation_type("parent"),
            "child"
        );
        assert_eq!(
            RelationshipMapper::inverse_relation_type("child"),
            "parent"
        );
    }

    #[test]
    fn relation_type_display_spanish() {
        assert_eq!(
            RelationshipMapper::relation_type_display("spouse"),
            "Esposo/a"
        );
        assert_eq!(
            RelationshipMapper::relation_type_display("parent"),
            "Padre/Madre"
        );
    }
}
