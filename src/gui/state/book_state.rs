/// Tipo de libro a generar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum BookType {
    #[default]
    FamilyGeneral,
    Ancestors,
    Descendants,
    BySurname,
    Chronological,
    WithDna,
}

/// Persona o rama base del libro.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum BookBase {
    #[default]
    MainPerson,
    Couple,
    Family,
    Branch,
    Surname,
}

/// Alcance del libro.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum BookScope {
    Short,
    #[default]
    Medium,
    Complete,
}

/// Nivel de detalle del libro.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum BookDetailLevel {
    Summary,
    #[default]
    Standard,
    Detailed,
    Documentary,
}

/// Nivel de integración de ADN (vista simple).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum BookDnaLevel {
    #[default]
    None,
    Summary,
    Extended,
}

/// Formato de salida del libro.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum BookOutputFormat {
    #[default]
    Pdf,
    Word,
    Epub,
}

// ── Enums avanzados (F2) ──────────────────────────────────────────────────────

/// Organización interna del contenido.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum BookOrganization {
    #[default]
    ByGeneration,
    ByFamily,
    ByLineage,
    Chronological,
    BySurname,
}

/// Cobertura de ramas colaterales.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum BookCoverage {
    DirectLineOnly,
    #[default]
    NearCollateral,
    AllBranches,
}

/// Tratamiento de datos inciertos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum BookUncertainData {
    Hide,
    #[default]
    ShowWithMark,
    MoveToAppendix,
}

/// Nivel de evidencia documental.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum BookDocEvidence {
    NoNotes,
    #[default]
    SimpleRefs,
    FullRefs,
    AttachDocuments,
}

/// Densidad y tipo de material visual.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum BookVisualMaterial {
    FewImages,
    #[default]
    Balanced,
    PrioritizeTree,
    Maps,
    DocumentGallery,
}

/// Nivel genético avanzado (más granular que BookDnaLevel).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum BookAdvancedDna {
    #[default]
    Disabled,
    Summary,
    Detailed,
    Technical,
}

/// Modo de exportación ampliada.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum BookExportMode {
    #[default]
    Reading,
    Editable,
    Epub,
    Print,
    TechnicalWithAppendix,
    SummaryToShare,
}

// ── Combo abierto (UI state) ──────────────────────────────────────────────────

/// Qué dropdown de configuración de libro está abierto actualmente.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum BookCombo {
    #[default]
    None,
    Type,
    Scope,
    Detail,
    DnaLevel,
    Format,
    // avanzados
    Organization,
    Coverage,
    UncertainData,
    DocEvidence,
    VisualMaterial,
    AdvancedDna,
    ExportMode,
}

// ── F7: progreso de generación ────────────────────────────────────────────────

/// Etapa de generación del libro.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum BookGenStage {
    #[default]
    Idle,
    /// Aplicando selección automática de personas.
    Selecting,
    /// Construyendo contenido (renderizado MD por persona).
    Building,
    /// Finalizando y ensamblando secciones.
    Rendering,
    /// Generación completada.
    Done,
}

impl BookGenStage {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Idle => "",
            Self::Selecting => "Seleccionando personas…",
            Self::Building => "Construyendo contenido…",
            Self::Rendering => "Ensamblando libro…",
            Self::Done => "Completado",
        }
    }

    #[allow(dead_code)]
    pub(crate) fn label_en(self) -> &'static str {
        match self {
            Self::Idle => "",
            Self::Selecting => "Selecting persons…",
            Self::Building => "Building content…",
            Self::Rendering => "Assembling book…",
            Self::Done => "Done",
        }
    }
}

/// Estado de progreso de la generación (F7).
#[derive(Debug, Clone, Default)]
pub(crate) struct BookGenerationProgress {
    pub(crate) stage: BookGenStage,
    /// Personas procesadas en etapa Building.
    pub(crate) current: usize,
    /// Total de personas a procesar.
    pub(crate) total: usize,
    /// True si el usuario canceló.
    pub(crate) cancelled: bool,
}

impl BookGenerationProgress {
    pub(crate) fn fraction(&self) -> f32 {
        match self.stage {
            BookGenStage::Idle => 0.0,
            BookGenStage::Selecting => 0.1,
            BookGenStage::Building => {
                if self.total == 0 {
                    0.5
                } else {
                    0.1 + 0.75 * (self.current as f32 / self.total as f32)
                }
            }
            BookGenStage::Rendering => 0.9,
            BookGenStage::Done => 1.0,
        }
    }
}

/// Resultado resumido tras generar el libro (F7).
#[derive(Debug, Clone, Default)]
#[allow(dead_code)]
pub(crate) struct BookGenerationResult {
    pub(crate) persons_included: usize,
    pub(crate) persons_appendix: usize,
    pub(crate) persons_excluded: usize,
    pub(crate) estimated_pages: usize,
    pub(crate) warnings: Vec<String>,
}

/// Configuración completa del formulario de libro (F1 + F2).
#[derive(Debug, Clone, Default)]
pub(crate) struct BookConfig {
    // ── Vista simple (F1) ─────────────────────────────────────────────────────
    pub(crate) book_type: BookType,
    pub(crate) base: BookBase,
    pub(crate) scope: BookScope,
    pub(crate) detail: BookDetailLevel,
    pub(crate) include_photos: bool,
    pub(crate) include_docs: bool,
    pub(crate) include_tree: bool,
    pub(crate) dna_level: BookDnaLevel,
    pub(crate) output_format: BookOutputFormat,
    /// Panel de opciones avanzadas visible.
    pub(crate) advanced_open: bool,

    // ── Panel avanzado (F2) ───────────────────────────────────────────────────
    pub(crate) organization: BookOrganization,
    pub(crate) coverage: BookCoverage,
    pub(crate) uncertain_data: BookUncertainData,
    pub(crate) doc_evidence: BookDocEvidence,
    pub(crate) visual_material: BookVisualMaterial,
    pub(crate) advanced_dna: BookAdvancedDna,
    pub(crate) export_mode: BookExportMode,
}
