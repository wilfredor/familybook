use super::person::{FactType, PersonDraft};

// ---------------------------------------------------------------------------
// Informe de validación
// ---------------------------------------------------------------------------

/// Resultado completo de validar un `PersonDraft`.
#[derive(Debug, Clone, Default)]
pub struct ValidationReport {
    /// Errores que bloquean el guardado.
    pub blocking: Vec<BlockingError>,
    /// Advertencias que se muestran pero no bloquean.
    pub warnings: Vec<ValidationWarning>,
    /// Sugerencias de calidad de datos (tono informativo).
    pub suggestions: Vec<DataQualitySuggestion>,
}

impl ValidationReport {
    pub fn is_valid(&self) -> bool {
        self.blocking.is_empty()
    }
}

// ---------------------------------------------------------------------------
// Errores bloqueantes
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub enum BlockingError {
    /// No se proporcionó ningún nombre.
    NoNames,
    /// El nombre preferido no tiene contenido útil.
    EmptyFullName,
    /// Ningún nombre está marcado como preferido.
    NoPreferredName,
    /// Persona marcada como viva pero tiene hecho de defunción.
    LivingPersonHasDeathFact,
    /// Persona marcada como viva pero tiene hecho de entierro.
    LivingPersonHasBurialFact,
    /// La fecha de nacimiento es posterior a la de defunción.
    BirthAfterDeath { birth_key: i64, death_key: i64 },
    /// La fecha de nacimiento es posterior a la de bautismo.
    BirthAfterChristening { birth_key: i64, chr_key: i64 },
    /// La fecha de defunción es posterior a la de entierro.
    DeathAfterBurial { death_key: i64, burial_key: i64 },
}

impl BlockingError {
    pub fn user_message(&self) -> String {
        match self {
            BlockingError::NoNames => "Debe ingresar al menos un nombre.".into(),
            BlockingError::EmptyFullName => "El nombre no puede quedar vacío.".into(),
            BlockingError::NoPreferredName => "Debe marcar un nombre como preferido.".into(),
            BlockingError::LivingPersonHasDeathFact => {
                "Una persona viva no puede tener fecha de defunción.".into()
            }
            BlockingError::LivingPersonHasBurialFact => {
                "Una persona viva no puede tener fecha de entierro.".into()
            }
            BlockingError::BirthAfterDeath { .. } => {
                "La fecha de nacimiento es posterior a la de defunción.".into()
            }
            BlockingError::BirthAfterChristening { .. } => {
                "La fecha de nacimiento es posterior a la del bautismo.".into()
            }
            BlockingError::DeathAfterBurial { .. } => {
                "La fecha de defunción es posterior a la del entierro.".into()
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Advertencias
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub enum ValidationWarning {
    /// Edad estimada al matrimonio menor a 14 años.
    MarriageAgeTooYoung { age_years: u32 },
    /// Edad estimada al fallecer mayor a 110 años.
    UnusuallyOldAtDeath { age_years: u32 },
    /// El hecho tiene fecha pero está sin día o mes.
    IncompleteDate { fact_type: FactType },
    /// No se ingresaron hechos vitales.
    NoVitalFacts,
}

impl ValidationWarning {
    pub fn user_message(&self) -> String {
        match self {
            ValidationWarning::MarriageAgeTooYoung { age_years } => format!(
                "Edad al matrimonio inusualmente baja ({age_years} años). Verifique las fechas."
            ),
            ValidationWarning::UnusuallyOldAtDeath { age_years } => format!(
                "Edad al fallecer inusualmente alta ({age_years} años). Verifique las fechas."
            ),
            ValidationWarning::IncompleteDate { fact_type } => {
                format!("La fecha de {} está incompleta.", fact_type.display_label())
            }
            ValidationWarning::NoVitalFacts => {
                "No se ingresaron hechos vitales (nacimiento, defunción, etc.).".into()
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Sugerencias de calidad
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub enum DataQualitySuggestion {
    /// Se recomienda agregar fecha de nacimiento.
    AddBirthFact,
    /// Se recomienda agregar al menos una fuente.
    AddSource,
}

impl DataQualitySuggestion {
    pub fn user_message(&self) -> &'static str {
        match self {
            DataQualitySuggestion::AddBirthFact => {
                "Considera agregar la fecha y lugar de nacimiento."
            }
            DataQualitySuggestion::AddSource => {
                "Considera agregar al menos una fuente para esta persona."
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Validador
// ---------------------------------------------------------------------------

pub struct PersonValidator;

impl PersonValidator {
    pub fn validate(draft: &PersonDraft) -> ValidationReport {
        let mut report = ValidationReport::default();

        Self::validate_names(draft, &mut report);
        Self::validate_living_vs_facts(draft, &mut report);
        Self::validate_chronology(draft, &mut report);
        Self::validate_quality(draft, &mut report);

        report
    }

    // --- Nombres ---

    fn validate_names(draft: &PersonDraft, report: &mut ValidationReport) {
        if draft.names.is_empty() {
            report.blocking.push(BlockingError::NoNames);
            return;
        }

        let has_content = draft.names.iter().any(|n| n.has_content());
        if !has_content {
            report.blocking.push(BlockingError::EmptyFullName);
        }

        let has_preferred = draft.names.iter().any(|n| n.preferred);
        if !has_preferred {
            report.blocking.push(BlockingError::NoPreferredName);
        }
    }

    // --- Vivo vs. hechos de muerte ---

    fn validate_living_vs_facts(draft: &PersonDraft, report: &mut ValidationReport) {
        if !draft.living {
            return;
        }
        for fact in &draft.facts {
            if fact.fact_type == FactType::Death {
                report
                    .blocking
                    .push(BlockingError::LivingPersonHasDeathFact);
            }
            if fact.fact_type == FactType::Burial {
                report
                    .blocking
                    .push(BlockingError::LivingPersonHasBurialFact);
            }
        }
    }

    // --- Consistencia cronológica ---

    fn validate_chronology(draft: &PersonDraft, report: &mut ValidationReport) {
        let birth_key = Self::date_key(draft, &FactType::Birth);
        let chr_key = Self::date_key(draft, &FactType::Christening);
        let marriage_key = Self::date_key(draft, &FactType::Marriage);
        let death_key = Self::date_key(draft, &FactType::Death);
        let burial_key = Self::date_key(draft, &FactType::Burial);

        if let (Some(b), Some(d)) = (birth_key, death_key) {
            if b > d {
                report.blocking.push(BlockingError::BirthAfterDeath {
                    birth_key: b,
                    death_key: d,
                });
            }
        }
        if let (Some(b), Some(c)) = (birth_key, chr_key) {
            if b > c {
                report.blocking.push(BlockingError::BirthAfterChristening {
                    birth_key: b,
                    chr_key: c,
                });
            }
        }
        if let (Some(d), Some(bu)) = (death_key, burial_key) {
            if d > bu {
                report.blocking.push(BlockingError::DeathAfterBurial {
                    death_key: d,
                    burial_key: bu,
                });
            }
        }

        // Advertencia: edad al matrimonio
        if let (Some(b), Some(m)) = (birth_key, marriage_key) {
            let birth_year = (b / 10_000) as u32;
            let marriage_year = (m / 10_000) as u32;
            let age = marriage_year.saturating_sub(birth_year);
            if age < 14 {
                report
                    .warnings
                    .push(ValidationWarning::MarriageAgeTooYoung { age_years: age });
            }
        }

        // Advertencia: edad al morir
        if let (Some(b), Some(d)) = (birth_key, death_key) {
            let birth_year = (b / 10_000) as u32;
            let death_year = (d / 10_000) as u32;
            let age = death_year.saturating_sub(birth_year);
            if age > 110 {
                report
                    .warnings
                    .push(ValidationWarning::UnusuallyOldAtDeath { age_years: age });
            }
        }
    }

    // --- Sugerencias de calidad ---

    fn validate_quality(draft: &PersonDraft, report: &mut ValidationReport) {
        if draft.facts.is_empty() {
            report.warnings.push(ValidationWarning::NoVitalFacts);
        }

        if Self::date_key(draft, &FactType::Birth).is_none() {
            report.suggestions.push(DataQualitySuggestion::AddBirthFact);
        }

        if draft.source_keys.is_empty() {
            report.suggestions.push(DataQualitySuggestion::AddSource);
        }

        // Advertir fechas incompletas
        for fact in &draft.facts {
            if let Some(date) = &fact.date_normalized {
                if date.month.is_none() {
                    report.warnings.push(ValidationWarning::IncompleteDate {
                        fact_type: fact.fact_type.clone(),
                    });
                }
            }
        }
    }

    // --- Utilidad ---

    fn date_key(draft: &PersonDraft, fact_type: &FactType) -> Option<i64> {
        draft
            .facts
            .iter()
            .find(|f| &f.fact_type == fact_type)
            .and_then(|f| f.date_normalized.as_ref())
            .map(|d| d.sort_key())
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::person::{NormalizedDate, PersonFact, PersonName};

    fn name_with_content() -> PersonName {
        PersonName {
            preferred: true,
            full_text: "Juan Pérez".into(),
            given_name: Some("Juan".into()),
            surname: Some("Pérez".into()),
            ..Default::default()
        }
    }

    fn fact(fact_type: FactType, year: i32) -> PersonFact {
        PersonFact {
            fact_type,
            date_normalized: Some(NormalizedDate::year_only(year)),
            ..Default::default()
        }
    }

    fn valid_draft() -> PersonDraft {
        PersonDraft {
            living: false,
            names: vec![name_with_content()],
            facts: vec![fact(FactType::Birth, 1940), fact(FactType::Death, 2000)],
            ..Default::default()
        }
    }

    #[test]
    fn empty_draft_blocks_on_no_names() {
        let draft = PersonDraft::default();
        let report = PersonValidator::validate(&draft);
        assert!(report.blocking.contains(&BlockingError::NoNames));
    }

    #[test]
    fn no_preferred_name_is_blocked() {
        let mut name = name_with_content();
        name.preferred = false;
        let draft = PersonDraft {
            names: vec![name],
            ..Default::default()
        };
        let report = PersonValidator::validate(&draft);
        assert!(report.blocking.contains(&BlockingError::NoPreferredName));
    }

    #[test]
    fn living_with_death_fact_is_blocked() {
        let draft = PersonDraft {
            living: true,
            names: vec![name_with_content()],
            facts: vec![fact(FactType::Death, 2000)],
            ..Default::default()
        };
        let report = PersonValidator::validate(&draft);
        assert!(
            report
                .blocking
                .contains(&BlockingError::LivingPersonHasDeathFact)
        );
    }

    #[test]
    fn birth_after_death_is_blocked() {
        let draft = PersonDraft {
            names: vec![name_with_content()],
            facts: vec![fact(FactType::Birth, 2000), fact(FactType::Death, 1990)],
            ..Default::default()
        };
        let report = PersonValidator::validate(&draft);
        assert!(matches!(
            report.blocking.first(),
            Some(BlockingError::BirthAfterDeath { .. })
        ));
    }

    #[test]
    fn death_after_burial_is_blocked() {
        let draft = PersonDraft {
            names: vec![name_with_content()],
            facts: vec![fact(FactType::Death, 2000), fact(FactType::Burial, 1999)],
            ..Default::default()
        };
        let report = PersonValidator::validate(&draft);
        assert!(matches!(
            report.blocking.first(),
            Some(BlockingError::DeathAfterBurial { .. })
        ));
    }

    #[test]
    fn valid_draft_has_no_blocking_errors() {
        let report = PersonValidator::validate(&valid_draft());
        assert!(report.is_valid(), "blocking: {:?}", report.blocking);
    }

    #[test]
    fn unusual_death_age_generates_warning() {
        let draft = PersonDraft {
            names: vec![name_with_content()],
            facts: vec![fact(FactType::Birth, 1800), fact(FactType::Death, 1950)],
            ..Default::default()
        };
        let report = PersonValidator::validate(&draft);
        assert!(
            report
                .warnings
                .iter()
                .any(|w| matches!(w, ValidationWarning::UnusuallyOldAtDeath { .. })),
            "expected unusual death age warning"
        );
    }

    #[test]
    fn marriage_age_too_young_generates_warning() {
        let draft = PersonDraft {
            names: vec![name_with_content()],
            facts: vec![fact(FactType::Birth, 1940), fact(FactType::Marriage, 1948)],
            ..Default::default()
        };
        let report = PersonValidator::validate(&draft);
        assert!(
            report
                .warnings
                .iter()
                .any(|w| matches!(w, ValidationWarning::MarriageAgeTooYoung { .. })),
            "expected too young marriage warning"
        );
    }
}
