use super::*;
use rusqlite::{OptionalExtension, params};

impl GpuiRoot {
    pub(crate) fn load_book_if_needed(&mut self, cx: &mut Context<Self>) {
        if self.book_loaded || self.book_loading {
            return;
        }
        self.book_loading = true;
        cx.notify();
        let db_path = self.db_path.clone();
        let root_person_id = self.explorer.root_person_id.clone();

        // Convertir BookConfig GUI → BookSelectionConfig DB (F3 + F5 + F6)
        use crate::gui::state::book_state::{
            BookAdvancedDna, BookDetailLevel, BookDnaLevel, BookScope, BookType, BookUncertainData,
        };
        use familybook::db::book::{
            BookSelectionConfig, DnaBookLevel, SelectionDetail, SelectionScope, SelectionType,
            UncertainDataTreatment,
        };
        let sel_config = BookSelectionConfig {
            scope: match self.book_config.scope {
                BookScope::Short => SelectionScope::Short,
                BookScope::Medium => SelectionScope::Medium,
                BookScope::Complete => SelectionScope::Complete,
            },
            detail: match self.book_config.detail {
                BookDetailLevel::Summary => SelectionDetail::Summary,
                BookDetailLevel::Standard => SelectionDetail::Standard,
                BookDetailLevel::Detailed => SelectionDetail::Detailed,
                BookDetailLevel::Documentary => SelectionDetail::Documentary,
            },
            book_type: match self.book_config.book_type {
                BookType::FamilyGeneral => SelectionType::FamilyGeneral,
                BookType::Ancestors => SelectionType::Ancestors,
                BookType::Descendants => SelectionType::Descendants,
                BookType::BySurname => SelectionType::BySurname,
                BookType::Chronological => SelectionType::Chronological,
                BookType::WithDna => SelectionType::WithDna,
            },
            include_photos: self.book_config.include_photos,
            include_docs: self.book_config.include_docs,
            include_tree: self.book_config.include_tree,
            uncertain_treatment: match self.book_config.uncertain_data {
                BookUncertainData::Hide => UncertainDataTreatment::Hide,
                BookUncertainData::ShowWithMark => UncertainDataTreatment::ShowWithMark,
                BookUncertainData::MoveToAppendix => UncertainDataTreatment::MoveToAppendix,
            },
            dna_level: {
                // Panel avanzado puede escalar a Technical
                let adv_technical = self.book_config.advanced_dna == BookAdvancedDna::Technical
                    && self.book_config.dna_level != BookDnaLevel::None;
                if adv_technical {
                    DnaBookLevel::Technical
                } else {
                    match self.book_config.dna_level {
                        BookDnaLevel::None => DnaBookLevel::None,
                        BookDnaLevel::Summary => DnaBookLevel::Summary,
                        BookDnaLevel::Extended => DnaBookLevel::Extended,
                    }
                }
            },
        };

        // Resetear progreso y resultado
        use crate::gui::state::book_state::{BookGenStage, BookGenerationResult};
        self.book_progress = Default::default();
        self.book_result = None;

        cx.spawn(|this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
            let mut cx = cx.clone();
            async move {
                // ── Etapa Selecting ───────────────────────────────────────────
                this.update(&mut cx, |root, cx| {
                    root.book_progress.stage = BookGenStage::Selecting;
                    cx.notify();
                })
                .ok();

                let result = cx
                    .background_executor()
                    .spawn(async move {
                        let conn = db::open_connection(&db_path)?;
                        let root_id: Option<&str> = if root_person_id.trim().is_empty() {
                            None
                        } else {
                            Some(root_person_id.as_str())
                        };

                        let (markdown, summary) =
                            db::book::generate_book_markdown_with_progress(
                                &conn,
                                root_id,
                                "es",
                                Some(&sel_config),
                                |_stage| {
                                    // El callback corre en el thread del executor.
                                    // El progreso detallado se refleja vía stages pre/post.
                                },
                            )
                            .context("generate book markdown")?;

                        Ok::<_, anyhow::Error>((markdown, summary))
                    })
                    .await;

                this.update(&mut cx, |this, cx| {
                    this.book_loading = false;
                    match result {
                        Ok((markdown, summary)) => {
                            this.book_markdown = Some(markdown);
                            this.book_loaded = true;
                            this.book_progress.stage = BookGenStage::Done;
                            this.book_result = Some(BookGenerationResult {
                                persons_included: summary.persons_included,
                                persons_appendix: summary.persons_appendix,
                                persons_excluded: summary.persons_excluded,
                                estimated_pages: summary.estimated_pages,
                                warnings: summary.warnings,
                            });
                            // Auto-export using the path chosen before generation started
                            if this.book_export_path.is_some() {
                                if let Err(e) = this.export_book_with_format() {
                                    this.set_error(format!("export: {e:#}"));
                                }
                            }
                        }
                        Err(err) => {
                            this.book_export_path = None;
                            this.book_progress.stage = BookGenStage::Idle;
                            this.set_error(format!("book: {err:#}"));
                        }
                    }
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }
}
