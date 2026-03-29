use super::person::{FactType, PersonDraft};

// ---------------------------------------------------------------------------
// Validation report
// ---------------------------------------------------------------------------

/// Full result of validating a `PersonDraft`.
#[derive(Debug, Clone, Default)]
pub struct ValidationReport {
    /// Errors that block saving.
    pub blocking: Vec<BlockingError>,
    /// Warnings that are shown but do not block.
    pub warnings: Vec<ValidationWarning>,
    /// Data quality suggestions (informational tone).
    pub suggestions: Vec<DataQualitySuggestion>,
}

impl ValidationReport {
    pub fn is_valid(&self) -> bool {
        self.blocking.is_empty()
    }
}

// ---------------------------------------------------------------------------
// Blocking errors
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub enum BlockingError {
    /// No name was provided.
    NoNames,
    /// Preferred name has no useful content.
    EmptyFullName,
    /// No name is marked as preferred.
    NoPreferredName,
    /// Person marked as living but has a death fact.
    LivingPersonHasDeathFact,
    /// Person marked as living but has a burial fact.
    LivingPersonHasBurialFact,
    /// Birth date is later than death date.
    BirthAfterDeath { birth_key: i64, death_key: i64 },
    /// Birth date is later than christening date.
    BirthAfterChristening { birth_key: i64, chr_key: i64 },
    /// Death date is later than burial date.
    DeathAfterBurial { death_key: i64, burial_key: i64 },
}

impl BlockingError {
    pub fn user_message(&self) -> String {
        match self {
            BlockingError::NoNames => "At least one name is required.".into(),
            BlockingError::EmptyFullName => "Name cannot be empty.".into(),
            BlockingError::NoPreferredName => "A name must be marked as preferred.".into(),
            BlockingError::LivingPersonHasDeathFact => {
                "A living person cannot have a death date.".into()
            }
            BlockingError::LivingPersonHasBurialFact => {
                "A living person cannot have a burial date.".into()
            }
            BlockingError::BirthAfterDeath { .. } => {
                "Birth date is later than death date.".into()
            }
            BlockingError::BirthAfterChristening { .. } => {
                "La fecha de nacimiento es posterior a la del bautismo.".into()
            }
            BlockingError::DeathAfterBurial { .. } => {
                "Death date is later than burial date.".into()
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Warnings
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub enum ValidationWarning {
    /// Estimated marriage age below 14 years.
    MarriageAgeTooYoung { age_years: u32 },
    /// Estimated age at death above 110 years.
    UnusuallyOldAtDeath { age_years: u32 },
    /// Fact has a date but no day or month.
    IncompleteDate { fact_type: FactType },
    /// No vital facts were entered.
    NoVitalFacts,
}

impl ValidationWarning {
    pub fn user_message(&self) -> String {
        match self {
            ValidationWarning::MarriageAgeTooYoung { age_years } => format!(
                "Unusually low marriage age ({age_years} years). Verify dates."
            ),
            ValidationWarning::UnusuallyOldAtDeath { age_years } => format!(
                "Unusually high age at death ({age_years} years). Verify dates."
            ),
            ValidationWarning::IncompleteDate { fact_type } => {
                format!("The {} date is incomplete.", fact_type.display_label())
            }
            ValidationWarning::NoVitalFacts => {
                "No vital facts were entered (birth, death, etc.).".into()
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Quality suggestions
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub enum DataQualitySuggestion {
    /// Adding birth date is recommended.
    AddBirthFact,
    /// Adding at least one source is recommended.
    AddSource,
}

impl DataQualitySuggestion {
    pub fn user_message(&self) -> &'static str {
        match self {
            DataQualitySuggestion::AddBirthFact => {
                "Consider adding birth date and place."
            }
            DataQualitySuggestion::AddSource => {
                "Consider adding at least one source for this person."
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Open/Closed Principle: ValidationRule trait
// ---------------------------------------------------------------------------

/// A single, composable validation rule.
///
/// New rules can be added by implementing this trait without modifying existing
/// rule structs -- satisfying the **Open/Closed Principle**.
pub trait ValidationRule {
    fn check(&self, draft: &PersonDraft, report: &mut ValidationReport);
}

// ---------------------------------------------------------------------------
// Concrete rules
// ---------------------------------------------------------------------------

/// Names must be present, non-empty, and have a preferred entry.
pub struct NameRule;

impl ValidationRule for NameRule {
    fn check(&self, draft: &PersonDraft, report: &mut ValidationReport) {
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
}

/// Living persons must not have death-related facts.
pub struct LivingVsFactsRule;

impl ValidationRule for LivingVsFactsRule {
    fn check(&self, draft: &PersonDraft, report: &mut ValidationReport) {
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
}

/// Chronological consistency between life events.
pub struct ChronologyRule;

impl ValidationRule for ChronologyRule {
    fn check(&self, draft: &PersonDraft, report: &mut ValidationReport) {
        let birth_key = date_key(draft, &FactType::Birth);
        let chr_key = date_key(draft, &FactType::Christening);
        let marriage_key = date_key(draft, &FactType::Marriage);
        let death_key = date_key(draft, &FactType::Death);
        let burial_key = date_key(draft, &FactType::Burial);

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
}

/// Data-quality suggestions and warnings about incomplete dates.
pub struct QualityRule;

impl ValidationRule for QualityRule {
    fn check(&self, draft: &PersonDraft, report: &mut ValidationReport) {
        if draft.facts.is_empty() {
            report.warnings.push(ValidationWarning::NoVitalFacts);
        }

        if date_key(draft, &FactType::Birth).is_none() {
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
}

// ---------------------------------------------------------------------------
// Shared helper
// ---------------------------------------------------------------------------

fn date_key(draft: &PersonDraft, fact_type: &FactType) -> Option<i64> {
    draft
        .facts
        .iter()
        .find(|f| &f.fact_type == fact_type)
        .and_then(|f| f.date_normalized.as_ref())
        .map(|d| d.sort_key())
}

// ---------------------------------------------------------------------------
// Validador (facade)
// ---------------------------------------------------------------------------

/// Default set of validation rules applied to every `PersonDraft`.
///
/// To extend validation, implement `ValidationRule` on a new struct and add
/// it to the `DEFAULT_RULES` slice -- no existing code needs to change.
const DEFAULT_RULES: &[&dyn ValidationRule] =
    &[&NameRule, &LivingVsFactsRule, &ChronologyRule, &QualityRule];

pub struct PersonValidator;

impl PersonValidator {
    /// Validate a draft using the default rule set.
    pub fn validate(draft: &PersonDraft) -> ValidationReport {
        Self::validate_with(draft, DEFAULT_RULES)
    }

    /// Validate a draft using a custom rule set (useful for testing or
    /// specialised workflows).
    pub fn validate_with(draft: &PersonDraft, rules: &[&dyn ValidationRule]) -> ValidationReport {
        let mut report = ValidationReport::default();
        for rule in rules {
            rule.check(draft, &mut report);
        }
        report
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
            full_text: "Juan Perez".into(),
            given_name: Some("Juan".into()),
            surname: Some("Perez".into()),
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

    // OCP: validate_with allows custom rule sets
    #[test]
    fn validate_with_custom_rules() {
        struct AlwaysBlockRule;
        impl ValidationRule for AlwaysBlockRule {
            fn check(&self, _draft: &PersonDraft, report: &mut ValidationReport) {
                report.blocking.push(BlockingError::NoNames);
            }
        }

        let draft = valid_draft();
        let report = PersonValidator::validate_with(&draft, &[&AlwaysBlockRule]);
        assert!(!report.is_valid(), "custom rule should block");
    }
}
