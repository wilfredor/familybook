mod book_i18n;
mod book_labels;
mod builder;
pub mod page_model;
mod queries;
pub(super) mod renderer;
mod structured;

pub use builder::generate_book_markdown;
pub use page_model::{BookPersonView, BookStructuredView};
pub use structured::generate_book_structured;
