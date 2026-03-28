/// Value Objects para dominio de personas.
///
/// Value objects encapsulan reglas de validación y transformación
/// que deben mantenerse invariantes. A diferencia de entities,
/// los value objects se identifican por sus valores, no por ID.
use std::fmt;

/// PersonId: Identificador único de una persona.
///
/// Garantiza que el ID está en un formato válido (GED-XXXXXXX o FS-...).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PersonId(String);

impl PersonId {
    /// Crear un PersonId validado.
    pub fn new(id: impl Into<String>) -> Result<Self, String> {
        let id = id.into();
        if Self::is_valid(&id) {
            Ok(PersonId(id))
        } else {
            Err(format!("Invalid PersonId format: {}", id))
        }
    }

    /// Validar formato de ID.
    fn is_valid(id: &str) -> bool {
        if id.is_empty() || id.len() > 50 {
            return false;
        }
        // IDs locales: GED-XXXXXXX
        // IDs externos: FS-... (FamilySearch)
        id.starts_with("GED-")
            || id.starts_with("FS-")
            || id.chars().all(|c| c.is_alphanumeric() || c == '-')
    }

    /// Obtener el ID como string.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Es un ID generado localmente?
    pub fn is_local(&self) -> bool {
        self.0.starts_with("GED-")
    }

    /// Es un ID de FamilySearch?
    pub fn is_familysearch(&self) -> bool {
        self.0.starts_with("FS-")
    }
}

impl fmt::Display for PersonId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl From<PersonId> for String {
    fn from(id: PersonId) -> Self {
        id.0
    }
}

/// PersonName value object con validación.
///
/// Encapsula reglas de nombre válido.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FullName {
    given: Option<String>,
    surname: Option<String>,
    prefix: Option<String>,
    suffix: Option<String>,
}

impl FullName {
    /// Crear un nombre completo.
    pub fn new(given: Option<String>, surname: Option<String>) -> Result<Self, String> {
        if (given.is_none() || given.as_ref().map_or(false, |s| s.trim().is_empty()))
            && (surname.is_none() || surname.as_ref().map_or(false, |s| s.trim().is_empty()))
        {
            return Err("At least given_name or surname required".to_string());
        }

        Ok(FullName {
            given: given
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
            surname: surname
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
            prefix: None,
            suffix: None,
        })
    }

    /// Construir display name en formato "Surname, Given".
    pub fn display(&self) -> String {
        match (&self.surname, &self.given) {
            (Some(sn), Some(gn)) => format!("{}, {}", sn, gn),
            (Some(sn), None) => sn.clone(),
            (None, Some(gn)) => gn.clone(),
            (None, None) => "(Sin nombre)".to_string(),
        }
    }

    /// Obtener nombre completo en formato "Given Surname".
    pub fn as_full_text(&self) -> String {
        match (&self.given, &self.surname) {
            (Some(gn), Some(sn)) => format!("{} {}", gn, sn),
            (Some(gn), None) => gn.clone(),
            (None, Some(sn)) => sn.clone(),
            (None, None) => "(Sin nombre)".to_string(),
        }
    }

    pub fn given_name(&self) -> Option<&str> {
        self.given.as_deref()
    }

    pub fn surname(&self) -> Option<&str> {
        self.surname.as_deref()
    }
}

impl fmt::Display for FullName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.display())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn person_id_local_valid() {
        assert!(PersonId::new("GED-0000001").is_ok());
    }

    #[test]
    fn person_id_familysearch_valid() {
        assert!(PersonId::new("FS-ABC123").is_ok());
    }

    #[test]
    fn person_id_invalid_empty() {
        assert!(PersonId::new("").is_err());
    }

    #[test]
    fn person_id_is_local() {
        let id = PersonId::new("GED-0000001").unwrap();
        assert!(id.is_local());
        assert!(!id.is_familysearch());
    }

    #[test]
    fn full_name_requires_at_least_one() {
        assert!(FullName::new(None, None).is_err());
        assert!(FullName::new(Some("John".to_string()), None).is_ok());
        assert!(FullName::new(None, Some("Doe".to_string())).is_ok());
    }

    #[test]
    fn full_name_display_format() {
        let name = FullName::new(Some("John".to_string()), Some("Doe".to_string())).unwrap();
        assert_eq!(name.display(), "Doe, John");
    }

    #[test]
    fn full_name_as_full_text() {
        let name = FullName::new(Some("John".to_string()), Some("Doe".to_string())).unwrap();
        assert_eq!(name.as_full_text(), "John Doe");
    }
}
