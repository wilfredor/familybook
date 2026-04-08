//! Structured view model for the book view — Fase 25.
//!
//! `BookStructuredView` holds all data needed to render the visual book
//! preview in GPUI without going through raw Markdown.

use std::collections::{HashMap, HashSet};

// ---------------------------------------------------------------------------
// BookSelectionConfig — inputs para el motor F3
// ---------------------------------------------------------------------------

/// Alcance de la selección de personas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SelectionScope {
    Short,
    #[default]
    Medium,
    Complete,
}

/// Tipo de libro que determina qué ramas incluir.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SelectionType {
    #[default]
    FamilyGeneral,
    Ancestors,
    Descendants,
    BySurname,
    Chronological,
    WithDna,
}

/// Nivel de detalle — afecta qué eventos/datos se incluyen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SelectionDetail {
    Summary,
    #[default]
    Standard,
    Detailed,
    Documentary,
}

// ---------------------------------------------------------------------------
// F5: calidad de datos
// ---------------------------------------------------------------------------

/// Clasificación de calidad de un dato genealógico.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DataQuality {
    /// Respaldado por fuente documental directa.
    Confirmed,
    /// Calculado o inferido con alta confianza (ej. edad estimada).
    #[default]
    Estimated,
    /// Fuente débil, sin corroboración.
    Uncertain,
    /// Múltiples fuentes en conflicto.
    Contradictory,
    /// Derivado de otros datos, sin fuente propia.
    Inferred,
}

impl DataQuality {
    /// True si el dato requiere tratamiento especial (no es confirmado ni estimado).
    pub fn is_uncertain(self) -> bool {
        matches!(self, Self::Uncertain | Self::Contradictory | Self::Inferred)
    }

    /// Marcador textual para mostrar en el libro.
    pub fn marker(self) -> &'static str {
        match self {
            Self::Confirmed => "",
            Self::Estimated => "~",
            Self::Uncertain => "[?]",
            Self::Contradictory => "[!]",
            Self::Inferred => "[inf.]",
        }
    }
}

/// Tratamiento de datos con calidad incierta en el libro (F5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UncertainDataTreatment {
    /// Ocultar datos dudosos/inciertos completamente.
    Hide,
    /// Mostrar con marcador visual ([?], [!], ~).
    #[default]
    ShowWithMark,
    /// Mover personas con datos inciertos al apéndice.
    MoveToAppendix,
}

// ---------------------------------------------------------------------------
// F6: nivel de integración genética
// ---------------------------------------------------------------------------

/// Nivel de integración de ADN en el libro.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DnaBookLevel {
    /// Sin sección genética.
    #[default]
    None,
    /// Resumen: pruebas, haplogrupos, top coincidencias.
    Summary,
    /// Análisis ampliado: haplogrupos + matches + links árbol + alertas.
    Extended,
    /// Técnico: todo + segmentos + clusters + hipótesis MRCA.
    Technical,
}

/// Datos DNA recopilados para la sección genética del libro.
#[derive(Debug, Clone, Default)]
pub struct BookDnaData {
    /// Persona raíz del libro.
    pub person_name: String,
    pub y_haplogroup: Option<String>,
    pub mt_haplogroup: Option<String>,
    pub total_matches: usize,
    pub min_cm: Option<f64>,
    pub max_cm: Option<f64>,
    /// Coincidencias vinculadas al árbol con estado "accepted".
    pub tree_confirmed_count: usize,
    /// Top matches (hasta 10 para Summary, hasta 25 para Extended+).
    pub top_matches: Vec<BookDnaMatch>,
    /// Hipótesis MRCA activas (solo Technical).
    pub mrca_hypotheses: Vec<BookMrcaHypothesis>,
    /// Conflictos árbol-ADN (Extended+).
    pub conflict_count: usize,
    /// Nivel usado para saber qué renderizar.
    pub level: DnaBookLevel,
}

/// Una coincidencia ADN para el libro.
#[derive(Debug, Clone)]
pub struct BookDnaMatch {
    pub name: String,
    pub total_cm: Option<f64>,
    pub segments_count: Option<i64>,
    pub relationship: Option<String>,
    pub side: Option<String>,
    /// Persona del árbol vinculada (nombre), si existe.
    pub tree_person: Option<String>,
}

/// Hipótesis MRCA resumida para el libro técnico.
#[derive(Debug, Clone)]
pub struct BookMrcaHypothesis {
    pub candidate_name: String,
    pub rank_score: f64,
    pub converging_matches: i64,
}

/// Configuración completa para el motor de selección (F3 + F5 + F6).
/// Vive en la capa db para no depender de la capa GUI.
#[derive(Debug, Clone, Default)]
pub struct BookSelectionConfig {
    pub scope: SelectionScope,
    pub book_type: SelectionType,
    pub detail: SelectionDetail,
    pub include_photos: bool,
    pub include_docs: bool,
    pub include_tree: bool,
    /// F5: cómo tratar datos con calidad incierta.
    pub uncertain_treatment: UncertainDataTreatment,
    /// F6: nivel de integración genética.
    pub dna_level: DnaBookLevel,
}

// ---------------------------------------------------------------------------
// BookSelection — resultado del motor de selección
// ---------------------------------------------------------------------------

/// Puntuación de riqueza informativa de una persona.
#[derive(Debug, Clone, Default)]
pub struct PersonScore {
    /// Puntuación total (mayor = más información).
    pub score: u32,
    /// True si está en línea directa desde la raíz.
    pub is_direct_line: bool,
    /// True si es estructuralmente necesaria (une ramas incluidas).
    pub is_structural: bool,
}

/// Resultado del motor de selección automática (F3).
#[derive(Debug, Clone, Default)]
pub struct BookSelection {
    /// PIDs que van al cuerpo principal del libro, en orden.
    pub main_pids: Vec<String>,
    /// PIDs que van a apéndice (ramas grandes con poco contenido).
    pub appendix_pids: Vec<String>,
    /// PIDs excluidos completamente.
    pub excluded_pids: HashSet<String>,
    /// Puntuación por PID.
    pub scores: HashMap<String, PersonScore>,
    /// Número total de personas en la base de datos (antes del filtro).
    pub total_in_db: usize,
}

// ---------------------------------------------------------------------------
// Structured views (Fase 25)
// ---------------------------------------------------------------------------

/// A person as it appears in the visual book preview.
#[derive(Debug, Clone)]
pub struct BookPersonView {
    pub person_id: String,
    pub name: String,
    pub generation: i32,
    pub gender: Option<String>,
    pub lifespan: Option<String>,
    pub birth_date: Option<String>,
    pub birth_place: Option<String>,
    pub death_date: Option<String>,
    pub death_place: Option<String>,
    /// (pid, name) tuples
    pub parents: Vec<(String, String)>,
    pub spouses: Vec<(String, String)>,
    pub children: Vec<(String, String)>,
    pub notes: Vec<String>,
    pub sources: Vec<String>,
    pub is_root: bool,
}

/// The full structured book, ready for visual rendering.
#[derive(Debug, Clone)]
pub struct BookStructuredView {
    pub root_pid: Option<String>,
    pub root_name: String,
    pub total_persons: usize,
    pub today: String,
    /// Persons ordered by generation then name.
    pub persons: Vec<BookPersonView>,
}
