mod book_i18n;
mod book_labels;
mod builder;
mod dna_section;
pub mod page_model;
mod queries;
pub(super) mod renderer;
mod structured;

pub use builder::{
    generate_book_markdown, generate_book_markdown_with_progress, select_persons_for_book,
    GenerationSummary, ProgressStage,
};
pub use page_model::{
    BookDnaData, BookDnaMatch, BookMrcaHypothesis, BookPersonView, BookSelection,
    BookSelectionConfig, BookStructuredView, DataQuality, DnaBookLevel, SelectionDetail,
    SelectionScope, SelectionType, UncertainDataTreatment,
};
pub use structured::generate_book_structured;
