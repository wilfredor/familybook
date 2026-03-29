use serde::{Deserialize, Serialize};

/// Complete person draft to create in the tree.
/// Does not include `person_id` - assigned on persistence.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PersonDraft {
    pub living: bool,
    pub gender: Gender,
    /// At least one name is required; preferred name goes first by convention.
    pub names: Vec<PersonName>,
    pub facts: Vec<PersonFact>,
    /// Free-text notes.
    pub notes: Vec<String>,
    /// IDs of existing sources in the DB to associate.
    pub source_keys: Vec<String>,
    /// Optional external ID (FamilySearch, GEDCOM, etc.).
    pub external_id: Option<ExternalPersonId>,
}

// ---------------------------------------------------------------------------
// Gender
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub enum Gender {
    Male,
    Female,
    #[default]
    Unknown,
}

impl Gender {
    /// Value stored in `persons.gender` column.
    pub fn as_db_str(&self) -> &'static str {
        match self {
            Gender::Male => "M",
            Gender::Female => "F",
            Gender::Unknown => "U",
        }
    }

    pub fn from_db_str(s: &str) -> Self {
        match s {
            "M" | "Male" | "male" => Gender::Male,
            "F" | "Female" | "female" => Gender::Female,
            _ => Gender::Unknown,
        }
    }

    pub fn display_label(&self) -> &'static str {
        match self {
            Gender::Male => "Male",
            Gender::Female => "Female",
            Gender::Unknown => "Unknown",
        }
    }
}

// ---------------------------------------------------------------------------
// Name
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PersonName {
    pub name_type: NameType,
    /// Preferred display name for the tree.
    pub preferred: bool,
    /// Full name text. Computed from parts if empty.
    pub full_text: String,
    pub given_name: Option<String>,
    pub surname: Option<String>,
    pub prefix: Option<String>,
    pub suffix: Option<String>,
    /// BCP-47 code, e.g. "es", "en".
    pub language: Option<String>,
}

impl PersonName {
    /// Computes `full_text` from parts when the user did not enter it directly.
    pub fn compute_full_text(&mut self) {
        if !self.full_text.trim().is_empty() {
            return;
        }
        self.full_text = [
            self.prefix.as_deref(),
            self.given_name.as_deref(),
            self.surname.as_deref(),
            self.suffix.as_deref(),
        ]
        .iter()
        .filter_map(|s| *s)
        .filter(|s| !s.trim().is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    }

    /// Indicates whether the name has useful content in at least one field.
    pub fn has_content(&self) -> bool {
        !self.full_text.trim().is_empty()
            || self
                .given_name
                .as_deref()
                .is_some_and(|s| !s.trim().is_empty())
            || self
                .surname
                .as_deref()
                .is_some_and(|s| !s.trim().is_empty())
    }
}

impl Default for PersonName {
    fn default() -> Self {
        Self {
            name_type: NameType::Birth,
            preferred: true,
            full_text: String::new(),
            given_name: None,
            surname: None,
            prefix: None,
            suffix: None,
            language: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub enum NameType {
    #[default]
    Birth,
    Married,
    Aka,
    Unknown,
}

impl NameType {
    pub fn as_db_str(&self) -> &'static str {
        match self {
            NameType::Birth => "birth",
            NameType::Married => "married",
            NameType::Aka => "aka",
            NameType::Unknown => "unknown",
        }
    }
}

// ---------------------------------------------------------------------------
// Hecho vital
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct PersonFact {
    pub fact_type: FactType,
    /// Text exactly as entered by the user ("circa 1935", "March 15, 1940").
    pub date_original: Option<String>,
    /// Normalized date for comparisons and chronological ordering.
    pub date_normalized: Option<NormalizedDate>,
    pub date_qualifier: Option<DateQualifier>,
    /// Place exactly as entered by the user.
    pub place_original: Option<String>,
    /// Normalized place (city, state, country).
    pub place_normalized: Option<String>,
    /// Valor de texto para tipos como Occupation, Custom.
    pub value: Option<String>,
    pub is_primary: bool,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub enum FactType {
    #[default]
    Birth,
    Christening,
    Death,
    Burial,
    Marriage,
    Divorce,
    Residence,
    Occupation,
    Custom(String),
}

impl FactType {
    pub fn as_db_str(&self) -> &'static str {
        match self {
            FactType::Birth => "birth",
            FactType::Christening => "christening",
            FactType::Death => "death",
            FactType::Burial => "burial",
            FactType::Marriage => "marriage",
            FactType::Divorce => "divorce",
            FactType::Residence => "residence",
            FactType::Occupation => "occupation",
            FactType::Custom(_) => "custom",
        }
    }

    pub fn display_label(&self) -> &str {
        match self {
            FactType::Birth => "Birth",
            FactType::Christening => "Baptism / Christening",
            FactType::Death => "Death",
            FactType::Burial => "Burial",
            FactType::Marriage => "Marriage",
            FactType::Divorce => "Divorce",
            FactType::Residence => "Residence",
            FactType::Occupation => "Occupation",
            FactType::Custom(s) => s.as_str(),
        }
    }

    /// Death facts do not apply to living people.
    pub fn is_death_related(&self) -> bool {
        matches!(self, FactType::Death | FactType::Burial)
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub enum DateQualifier {
    #[default]
    Exact,
    About,
    Estimated,
    Calculated,
    Before,
    After,
}

impl DateQualifier {
    pub fn as_db_str(&self) -> &'static str {
        match self {
            DateQualifier::Exact => "exact",
            DateQualifier::About => "about",
            DateQualifier::Estimated => "estimated",
            DateQualifier::Calculated => "calculated",
            DateQualifier::Before => "before",
            DateQualifier::After => "after",
        }
    }

    pub fn display_label(&self) -> &'static str {
        match self {
            DateQualifier::Exact => "Exact",
            DateQualifier::About => "Approximate",
            DateQualifier::Estimated => "Estimated",
            DateQualifier::Calculated => "Calculated",
            DateQualifier::Before => "Before",
            DateQualifier::After => "After",
        }
    }
}

// ---------------------------------------------------------------------------
// Fecha normalizada
// ---------------------------------------------------------------------------

/// Partial date: year only, year+month, or year+month+day.
/// Allows chronological comparisons even when day/month is unknown.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NormalizedDate {
    pub year: i32,
    pub month: Option<u32>,
    pub day: Option<u32>,
}

impl NormalizedDate {
    pub fn year_only(year: i32) -> Self {
        Self {
            year,
            month: None,
            day: None,
        }
    }

    pub fn year_month(year: i32, month: u32) -> Self {
        Self {
            year,
            month: Some(month),
            day: None,
        }
    }

    pub fn full(year: i32, month: u32, day: u32) -> Self {
        Self {
            year,
            month: Some(month),
            day: Some(day),
        }
    }

    /// Numeric sort key: year*10000 + month*100 + day.
    /// Unknown months/days are treated as 1 to avoid blocking comparison.
    pub fn sort_key(&self) -> i64 {
        let m = self.month.unwrap_or(1) as i64;
        let d = self.day.unwrap_or(1) as i64;
        self.year as i64 * 10_000 + m * 100 + d
    }

    /// Representation for DB storage: "2024", "2024-03", "2024-03-15".
    pub fn to_db_str(&self) -> String {
        match (self.month, self.day) {
            (Some(m), Some(d)) => format!("{:04}-{:02}-{:02}", self.year, m, d),
            (Some(m), None) => format!("{:04}-{:02}", self.year, m),
            _ => format!("{:04}", self.year),
        }
    }
}

// ---------------------------------------------------------------------------
// ID externo
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExternalPersonId {
    /// p.ej. "familysearch", "ancestry", "gedcom"
    pub source_system: String,
    /// ID en el sistema externo.
    pub external_id: String,
}
