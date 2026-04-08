use crate::gui::state::book_state::{
    BookAdvancedDna, BookBase, BookCombo, BookCoverage, BookDetailLevel, BookDnaLevel,
    BookDocEvidence, BookExportMode, BookGenStage, BookGenerationResult, BookOrganization,
    BookOutputFormat, BookScope, BookType, BookUncertainData, BookVisualMaterial,
};

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub(crate) enum BookMsg {
    ExportFamilyGroupSheet(String),
    // ── Vista simple (F1) ─────────────────────────────────────────────────────
    SetBookType(BookType),
    SetBookBase(BookBase),
    SetBookScope(BookScope),
    SetBookDetail(BookDetailLevel),
    TogglePhotos,
    ToggleDocs,
    ToggleTree,
    SetDnaLevel(BookDnaLevel),
    SetOutputFormat(BookOutputFormat),
    ToggleAdvanced,
    SetCombo(BookCombo),
    Generate,
    // ── Panel avanzado (F2) ───────────────────────────────────────────────────
    SetOrganization(BookOrganization),
    SetCoverage(BookCoverage),
    SetUncertainData(BookUncertainData),
    SetDocEvidence(BookDocEvidence),
    SetVisualMaterial(BookVisualMaterial),
    SetAdvancedDna(BookAdvancedDna),
    SetExportMode(BookExportMode),
    // ── F7: progreso ──────────────────────────────────────────────────────────
    ProgressUpdate {
        stage: BookGenStage,
        current: usize,
        total: usize,
    },
    GenerationDone(BookGenerationResult),
    CancelGeneration,
}
