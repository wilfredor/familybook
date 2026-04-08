/// Mappers for Person entity.
///
/// Converts between database rows and domain models,
/// handling null values, transformations, and validations.
use crate::db::people::{PersonLookupRow, PersonRow};
use crate::db::person_detail::PersonDetail;
use crate::domain::person::{Gender, PersonDraft};

/// Mapper for Person-related types.
pub struct PersonMapper;

impl PersonMapper {
    /// Convert a PersonRow (from DB) to a simple display model.
    /// The PersonRow already contains all necessary fields for display.
    pub fn row_to_display(row: &PersonRow) -> PersonDisplayModel {
        PersonDisplayModel {
            person_id: row.person_id.clone(),
            name: row.name.clone(),
            gender: row.gender.as_ref().map(|g| Gender::from_db_str(g)),
            birth_date: row.birth_date.clone(),
            death_date: row.death_date.clone(),
            lifespan: row.lifespan.clone(),
            portrait_url: row.portrait_url.clone(),
            is_stub: row.is_stub != 0,
        }
    }

    /// Convert PersonLookupRow to a condensed view.
    pub fn lookup_to_display(row: &PersonLookupRow) -> PersonLookupDisplay {
        PersonLookupDisplay {
            person_id: row.person_id.clone(),
            name: row.name.clone(),
            birth_date: row.birth_date.clone(),
            death_date: row.death_date.clone(),
        }
    }

    /// Convert PersonDetail (full object with relationships) to an enriched model.
    pub fn detail_to_display(detail: &PersonDetail) -> PersonDetailDisplay {
        PersonDetailDisplay {
            person_id: detail.person.person_id.clone(),
            name: detail.person.name.clone(),
            gender: detail
                .person
                .gender
                .as_ref()
                .map(|g| Gender::from_db_str(g)),
            birth_date: detail.person.birth_date.clone(),
            birth_place: detail.person.birth_place.clone(),
            death_date: detail.person.death_date.clone(),
            death_place: detail.person.death_place.clone(),
            living: false, // PersonDetail doesn't have living flag; derive from dates
            notes: vec![], // PersonDetail has biography but not notes list
            fs_person_id: None, // Not available in PersonDetail
        }
    }

    /// Validate a PersonDraft before insertion.
    /// Returns an error message if invalid, None if valid.
    pub fn validate_draft(draft: &PersonDraft) -> Option<String> {
        if draft.names.is_empty() {
            return Some("At least one name is required".to_string());
        }

        for name in &draft.names {
            if name.full_text.trim().is_empty() {
                return Some("Person name cannot be empty".to_string());
            }
        }

        None
    }
}

/// Display model for a single person (from PersonRow).
#[derive(Debug, Clone)]
pub struct PersonDisplayModel {
    pub person_id: String,
    pub name: Option<String>,
    pub gender: Option<Gender>,
    pub birth_date: Option<String>,
    pub death_date: Option<String>,
    pub lifespan: Option<String>,
    pub portrait_url: Option<String>,
    pub is_stub: bool,
}

/// Display model for person lookup (minimal).
#[derive(Debug, Clone)]
pub struct PersonLookupDisplay {
    pub person_id: String,
    pub name: Option<String>,
    pub birth_date: Option<String>,
    pub death_date: Option<String>,
}

/// Display model for full person details.
#[derive(Debug, Clone)]
pub struct PersonDetailDisplay {
    pub person_id: String,
    pub name: Option<String>,
    pub gender: Option<Gender>,
    pub birth_date: Option<String>,
    pub birth_place: Option<String>,
    pub death_date: Option<String>,
    pub death_place: Option<String>,
    pub living: bool,
    pub notes: Vec<String>,
    pub fs_person_id: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::person::PersonName;

    #[test]
    fn validate_draft_requires_names() {
        let draft = PersonDraft {
            names: vec![],
            ..Default::default()
        };
        assert!(PersonMapper::validate_draft(&draft).is_some());
    }

    #[test]
    fn validate_draft_accepts_valid_draft() {
        let draft = PersonDraft {
            names: vec![PersonName {
                full_text: "John Doe".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        };
        assert!(PersonMapper::validate_draft(&draft).is_none());
    }
}

// ── From<PersonRow> for PersonData ────────────────────────────────────────────

impl From<PersonRow> for crate::domain::model::PersonData {
    fn from(row: PersonRow) -> Self {
        crate::domain::model::PersonData {
            id: row.person_id,
            name: row.name,
            gender: row.gender,
            lifespan: row.lifespan,
            birth_date: row.birth_date,
            birth_place: row.birth_place,
            death_date: row.death_date,
            death_place: row.death_place,
            portrait_path: row.portrait_local_path,
            portrait_url: row.portrait_url,
            is_stub: row.is_stub != 0,
        }
    }
}

impl From<&PersonRow> for crate::domain::model::PersonData {
    fn from(row: &PersonRow) -> Self {
        crate::domain::model::PersonData {
            id: row.person_id.clone(),
            name: row.name.clone(),
            gender: row.gender.clone(),
            lifespan: row.lifespan.clone(),
            birth_date: row.birth_date.clone(),
            birth_place: row.birth_place.clone(),
            death_date: row.death_date.clone(),
            death_place: row.death_place.clone(),
            portrait_path: row.portrait_local_path.clone(),
            portrait_url: row.portrait_url.clone(),
            is_stub: row.is_stub != 0,
        }
    }
}
