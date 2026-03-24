use serde::{Deserialize, Serialize};

/// Borrador completo de persona a crear en el árbol.
/// No contiene `person_id` — se asigna al persistir.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PersonDraft {
    pub living: bool,
    pub gender: Gender,
    /// Al menos un nombre requerido; el preferido va primero por convención.
    pub names: Vec<PersonName>,
    pub facts: Vec<PersonFact>,
    /// Notas de texto libre.
    pub notes: Vec<String>,
    /// IDs de fuentes ya existentes en la DB a asociar.
    pub source_keys: Vec<String>,
    /// ID externo opcional (FamilySearch, GEDCOM, etc.).
    pub external_id: Option<ExternalPersonId>,
}

// ---------------------------------------------------------------------------
// Género
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub enum Gender {
    Male,
    Female,
    #[default]
    Unknown,
}

impl Gender {
    /// Valor almacenado en la columna `persons.gender`.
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
            Gender::Male => "Masculino",
            Gender::Female => "Femenino",
            Gender::Unknown => "Desconocido",
        }
    }
}

// ---------------------------------------------------------------------------
// Nombre
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PersonName {
    pub name_type: NameType,
    /// Nombre preferido para mostrar en el árbol.
    pub preferred: bool,
    /// Texto completo del nombre. Se computa desde las partes si viene vacío.
    pub full_text: String,
    pub given_name: Option<String>,
    pub surname: Option<String>,
    pub prefix: Option<String>,
    pub suffix: Option<String>,
    /// Código BCP-47, p.ej. "es", "en".
    pub language: Option<String>,
}

impl PersonName {
    /// Calcula `full_text` desde las partes cuando el usuario no lo ingresó directamente.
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

    /// Indica si el nombre tiene contenido útil en al menos un campo.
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
    /// Texto tal como lo ingresó el usuario ("circa 1935", "15 de marzo de 1940").
    pub date_original: Option<String>,
    /// Fecha normalizada para comparaciones y orden cronológico.
    pub date_normalized: Option<NormalizedDate>,
    pub date_qualifier: Option<DateQualifier>,
    /// Lugar tal como lo ingresó el usuario.
    pub place_original: Option<String>,
    /// Lugar normalizado (ciudad, estado, país).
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
            FactType::Birth => "Nacimiento",
            FactType::Christening => "Bautismo / Cristianización",
            FactType::Death => "Defunción",
            FactType::Burial => "Entierro",
            FactType::Marriage => "Matrimonio",
            FactType::Divorce => "Divorcio",
            FactType::Residence => "Residencia",
            FactType::Occupation => "Ocupación",
            FactType::Custom(s) => s.as_str(),
        }
    }

    /// Los hechos de muerte no aplican a personas vivas.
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
            DateQualifier::Exact => "Exacta",
            DateQualifier::About => "Aproximada",
            DateQualifier::Estimated => "Estimada",
            DateQualifier::Calculated => "Calculada",
            DateQualifier::Before => "Antes de",
            DateQualifier::After => "Después de",
        }
    }
}

// ---------------------------------------------------------------------------
// Fecha normalizada
// ---------------------------------------------------------------------------

/// Fecha parcial: solo año, año+mes, o año+mes+día.
/// Permite comparaciones cronológicas aunque el día/mes sea desconocido.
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

    /// Clave numérica para ordenación: year*10000 + month*100 + day.
    /// Meses/días desconocidos se tratan como 1 para no bloquear comparación.
    pub fn sort_key(&self) -> i64 {
        let m = self.month.unwrap_or(1) as i64;
        let d = self.day.unwrap_or(1) as i64;
        self.year as i64 * 10_000 + m * 100 + d
    }

    /// Representación para almacenar en DB: "2024", "2024-03", "2024-03-15".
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
