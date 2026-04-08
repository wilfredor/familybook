use gpui::Context;

use super::messages::{
    AppMessage, BookMsg, DnaMsg, ExplorerMsg, FactsMsg, HistoricalMsg, MediaMsg, NotesMsg,
    ProjectMsg, SourcesMsg, SyncMsg, TreeMsg, UiMsg,
};
use super::{GpuiRoot, PendingProjectAction, View, i18n};

impl GpuiRoot {
    pub(crate) fn handle_book_msg(&mut self, msg: AppMessage, cx: &mut Context<Self>) {
        match msg {
            // ─── Book ─────────────────────────────────────────────────────────────
            AppMessage::ReloadBook => {
                self.book_loaded = false;
                self.load_book_if_needed(cx);
            }
            AppMessage::ExportBookPdf => {
                if let Err(e) = self.export_book_pdf() {
                    self.set_error(format!("export book PDF: {e:#}"));
                    cx.notify();
                }
            }
            AppMessage::ExportBookFormatted => {
                if let Err(e) = self.export_book_with_format() {
                    self.set_error(format!("export book: {e:#}"));
                    cx.notify();
                }
            }
            AppMessage::Book(BookMsg::ExportFamilyGroupSheet(pid))
            | AppMessage::ExportFamilyGroupSheet(pid) => {
                self.export_family_group_sheet_async(pid, cx);
            }
            AppMessage::Book(BookMsg::SetBookType(v)) => {
                self.book_config.book_type = v;
                cx.notify();
            }
            AppMessage::Book(BookMsg::SetBookBase(v)) => {
                self.book_config.base = v;
                cx.notify();
            }
            AppMessage::Book(BookMsg::SetBookScope(v)) => {
                self.book_config.scope = v;
                cx.notify();
            }
            AppMessage::Book(BookMsg::SetBookDetail(v)) => {
                self.book_config.detail = v;
                cx.notify();
            }
            AppMessage::Book(BookMsg::TogglePhotos) => {
                self.book_config.include_photos = !self.book_config.include_photos;
                cx.notify();
            }
            AppMessage::Book(BookMsg::ToggleDocs) => {
                self.book_config.include_docs = !self.book_config.include_docs;
                cx.notify();
            }
            AppMessage::Book(BookMsg::ToggleTree) => {
                self.book_config.include_tree = !self.book_config.include_tree;
                cx.notify();
            }
            AppMessage::Book(BookMsg::SetDnaLevel(v)) => {
                self.book_config.dna_level = v;
                cx.notify();
            }
            AppMessage::Book(BookMsg::SetOutputFormat(v)) => {
                self.book_config.output_format = v;
                cx.notify();
            }
            AppMessage::Book(BookMsg::ToggleAdvanced) => {
                self.book_config.advanced_open = !self.book_config.advanced_open;
                cx.notify();
            }
            AppMessage::Book(BookMsg::SetCombo(combo)) => {
                use crate::gui::state::book_state::BookCombo;
                self.book_open_combo = if self.book_open_combo == combo {
                    BookCombo::None
                } else {
                    combo
                };
                cx.notify();
            }
            AppMessage::Book(BookMsg::Generate) => {
                self.book_loaded = false;
                self.load_book_if_needed(cx);
            }
            AppMessage::Book(BookMsg::SetOrganization(v)) => {
                self.book_config.organization = v;
                cx.notify();
            }
            AppMessage::Book(BookMsg::SetCoverage(v)) => {
                self.book_config.coverage = v;
                cx.notify();
            }
            AppMessage::Book(BookMsg::SetUncertainData(v)) => {
                self.book_config.uncertain_data = v;
                cx.notify();
            }
            AppMessage::Book(BookMsg::SetDocEvidence(v)) => {
                self.book_config.doc_evidence = v;
                cx.notify();
            }
            AppMessage::Book(BookMsg::SetVisualMaterial(v)) => {
                self.book_config.visual_material = v;
                cx.notify();
            }
            AppMessage::Book(BookMsg::SetAdvancedDna(v)) => {
                self.book_config.advanced_dna = v;
                cx.notify();
            }
            AppMessage::Book(BookMsg::SetExportMode(v)) => {
                self.book_config.export_mode = v;
                cx.notify();
            }
            AppMessage::Book(BookMsg::ProgressUpdate { stage, current, total }) => {
                self.book_progress.stage = stage;
                self.book_progress.current = current;
                self.book_progress.total = total;
                cx.notify();
            }
            AppMessage::Book(BookMsg::GenerationDone(result)) => {
                use crate::gui::state::book_state::BookGenStage;
                self.book_progress.stage = BookGenStage::Done;
                self.book_progress.current = result.persons_included;
                self.book_progress.total = result.persons_included;
                self.book_result = Some(result);
                cx.notify();
            }
            AppMessage::Book(BookMsg::CancelGeneration) => {
                self.book_progress.cancelled = true;
                cx.notify();
            }
            _ => {}
        }
    }
}
