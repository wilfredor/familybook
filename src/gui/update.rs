use gpui::Context;

use super::messages::{
    AppMessage, BookMsg, DnaMsg, ExplorerMsg, FactsMsg, HistoricalMsg, MediaMsg, NotesMsg,
    ProjectMsg, SourcesMsg, SyncMsg, TreeMsg, UiMsg,
};
use super::{GpuiRoot, PendingProjectAction, View, i18n};

impl GpuiRoot {
    pub(crate) fn handle_message(&mut self, msg: impl Into<AppMessage>, cx: &mut Context<Self>) {
        let msg = msg.into();
        match msg {
            // ─── Navigation / Explorer / Person / Places ────────────────────────
            AppMessage::Ui(UiMsg::NavigateTo(_))
            | AppMessage::NavigateTo(_)
            | AppMessage::Explorer(_)
            | AppMessage::SelectPerson(_)
            | AppMessage::NavigateToPerson(_)
            | AppMessage::NavigateBack
            | AppMessage::RefreshPersonDetail
            | AppMessage::BeginPersonEdit
            | AppMessage::CancelPersonEdit
            | AppMessage::SavePersonEdit
            | AppMessage::ConfirmDeletePerson(_)
            | AppMessage::DismissDeletePersonConfirm
            | AppMessage::DeletePerson(_)
            | AppMessage::CloseRelLinkMode
            | AppMessage::DoLinkExistingPerson(_)
            | AppMessage::ToggleHistoricalEvent(_)
            | AppMessage::HoverRelative(_)
            | AppMessage::ConfirmDeleteRel { .. }
            | AppMessage::DismissDeleteRelConfirm
            | AppMessage::DeleteRel { .. }
            | AppMessage::OpenPersonForm(_)
            | AppMessage::ClosePersonForm
            | AppMessage::SubmitPersonForm
            | AppMessage::SetPeopleFilter(_)
            | AppMessage::SetPeoplePage(_)
            | AppMessage::ToggleBatchMode
            | AppMessage::BatchTogglePerson(_)
            | AppMessage::BatchSelectAll
            | AppMessage::BatchClearSelection
            | AppMessage::BatchApplyDeathPlace(_)
            | AppMessage::BatchMarkDeceased
            | AppMessage::QuickSetBirthPlace(_, _)
            | AppMessage::QuickSetDeathPlace(_, _)
            | AppMessage::PlacesSearchBirth(_)
            | AppMessage::PlacesSearchDeath(_)
            | AppMessage::PlacesSelectBirth(_)
            | AppMessage::PlacesSelectDeath(_)
            | AppMessage::PlacesDismiss => self.handle_explorer_msg(msg, cx),

            // ─── Tree ────────────────────────────────────────────────────────────
            AppMessage::Tree(_)
            | AppMessage::LoadTreeForRoot(_)
            | AppMessage::ReloadTree
            | AppMessage::ExpandSiblings(_)
            | AppMessage::CollapseSiblings(_)
            | AppMessage::ToggleAncestors(_)
            | AppMessage::ToggleChildren(_)
            | AppMessage::SetActiveSpouse(_)
            | AppMessage::ToggleSpouseMenu
            | AppMessage::OpenNodeAddMenu(_)
            | AppMessage::CloseNodeAddMenu
            | AppMessage::SetPedigreeDepth(_)
            | AppMessage::SetTreeLayoutMode(_)
            | AppMessage::SetTreeFanChartStyle(_)
            | AppMessage::ExportTreeSvg
            | AppMessage::ExportTreePdf
            | AppMessage::PrintTree => self.handle_tree_msg(msg, cx),

            // ─── Media ───────────────────────────────────────────────────────────
            AppMessage::SetMediaFilter(filter) => {
                self.explorer.person_media_filter = filter;
                self.explorer.person_media_page = 0;
                cx.notify();
            }
            AppMessage::SetMediaPage(page) => {
                self.explorer.person_media_page = page;
                cx.notify();
            }
            AppMessage::SelectMedia(key) => {
                self.explorer.person_media_selected_key = key;
                cx.notify();
            }
            AppMessage::Media(MediaMsg::ImportLocalMediaFile(person_id))
            | AppMessage::ImportLocalMediaFile(person_id) => {
                self.import_local_media_file(person_id, cx);
            }
            AppMessage::Media(MediaMsg::DeleteLocalMediaItem(person_id, media_key))
            | AppMessage::DeleteLocalMediaItem(person_id, media_key) => {
                self.delete_local_media_item(person_id, media_key, cx);
            }
            AppMessage::HoverMediaBlob(id) => {
                self.explorer.hovered_media_blob = id;
                cx.notify();
            }
            AppMessage::Media(MediaMsg::ConfirmDeleteMediaBlob { person_id, blob_id })
            | AppMessage::ConfirmDeleteMediaBlob { person_id, blob_id } => {
                self.explorer.confirm_delete_media_blob = Some((person_id, blob_id));
                cx.notify();
            }
            AppMessage::Media(MediaMsg::DismissDeleteMediaBlobConfirm)
            | AppMessage::DismissDeleteMediaBlobConfirm => {
                self.explorer.confirm_delete_media_blob = None;
                cx.notify();
            }
            AppMessage::Media(MediaMsg::ExecuteDeleteMediaBlob { person_id, blob_id })
            | AppMessage::ExecuteDeleteMediaBlob { person_id, blob_id } => {
                self.execute_delete_media_blob(person_id, blob_id, cx);
            }
            AppMessage::Media(MediaMsg::SetProfileMedia { person_id, blob_id })
            | AppMessage::SetProfileMedia { person_id, blob_id } => {
                self.set_profile_media(person_id, blob_id, cx);
            }
            AppMessage::Media(MediaMsg::ClearProfileMedia { person_id })
            | AppMessage::ClearProfileMedia { person_id } => {
                self.clear_profile_media(person_id, cx);
            }
            AppMessage::Media(MediaMsg::PromoteMediaToSource { person_id, blob_id })
            | AppMessage::PromoteMediaToSource { person_id, blob_id } => {
                self.promote_media_to_source(person_id, blob_id, cx);
            }
            AppMessage::Media(MediaMsg::OpenMediaBlob { person_id, blob_id })
            | AppMessage::OpenMediaBlob { person_id, blob_id } => {
                self.open_media_blob(person_id, blob_id, cx);
            }

            // ─── Backup / Data ───────────────────────────────────────────────────
            AppMessage::Project(ProjectMsg::BackupSqlite) | AppMessage::BackupSqlite => {
                if let Err(e) = self.backup_db_sqlite() {
                    self.set_error(format!("backup SQLite: {e:#}"));
                    cx.notify();
                }
            }
            AppMessage::Project(ProjectMsg::BackupZip) | AppMessage::BackupZip => {
                if let Err(e) = self.backup_full_zip() {
                    self.set_error(format!("backup ZIP: {e:#}"));
                    cx.notify();
                }
            }
            AppMessage::Project(ProjectMsg::BackupFull7z) | AppMessage::BackupFull7z => {
                if let Err(e) = self.backup_full_7z() {
                    self.set_error(format!("backup 7z: {e:#}"));
                    cx.notify();
                }
            }
            AppMessage::Project(ProjectMsg::ExportGedcom) | AppMessage::ExportGedcom => {
                if let Err(e) = self.export_gedcom() {
                    self.set_error(format!("export GEDCOM: {e:#}"));
                    cx.notify();
                }
            }
            AppMessage::Project(ProjectMsg::ExportFbook) | AppMessage::ExportFbook => {
                if !self.workspace_active {
                    return;
                }
                self.export_fbook(cx);
            }
            AppMessage::Project(ProjectMsg::ImportBackup) | AppMessage::ImportBackup => {
                if self.startup_recovery_blocks_project_replacement(cx) {
                    return;
                }
                if let Err(e) = self.import_backup(cx) {
                    self.set_error(format!("import backup: {e:#}"));
                    cx.notify();
                }
            }
            AppMessage::ImportFbook => {
                if self.startup_recovery_blocks_project_replacement(cx) {
                    return;
                }
                if let Err(e) = self.import_fbook(cx) {
                    self.set_error(format!("import .fbook: {e:#}"));
                }
                cx.notify();
            }
            AppMessage::Project(ProjectMsg::OpenFbook) | AppMessage::OpenFbook => {
                if self.startup_recovery_blocks_project_replacement(cx) {
                    return;
                }
                if let Err(e) = self.import_fbook(cx) {
                    self.set_error(format!("open fbook: {e:#}"));
                    cx.notify();
                }
            }
            AppMessage::Project(ProjectMsg::StartFamilySearchProject)
            | AppMessage::StartFamilySearchProject => {
                if self.startup_recovery_blocks_project_replacement(cx) {
                    return;
                }
                if self.workspace_active {
                    self.handle_message(UiMsg::NavigateTo(View::Sync), cx);
                } else {
                    self.start_familysearch_import_from_startup(cx);
                }
            }
            AppMessage::Project(ProjectMsg::ShowRecentFbooks) | AppMessage::ShowRecentFbooks => {
                self.showing_recent_fbooks = true;
                cx.notify();
            }
            AppMessage::Project(ProjectMsg::OpenRecentFbook(path))
            | AppMessage::OpenRecentFbook(path) => {
                if self.startup_recovery_blocks_project_replacement(cx) {
                    return;
                }
                self.showing_recent_fbooks = false;
                if let Err(e) = self.open_recent_fbook(path, cx) {
                    self.set_error(format!("open recent: {e:#}"));
                    cx.notify();
                }
            }
            AppMessage::Project(ProjectMsg::QuitApp) | AppMessage::QuitApp => {
                self.request_app_quit(cx);
            }
            AppMessage::Project(ProjectMsg::SaveProject) | AppMessage::SaveProject => {
                if !self.workspace_active {
                    return;
                }
                if let Some(path) = self.current_fbook_path.clone() {
                    self.save_fbook_to_path(path, cx);
                } else {
                    self.export_fbook(cx);
                }
            }
            AppMessage::Project(ProjectMsg::NewProject) | AppMessage::NewProject => {
                if self.startup_recovery_blocks_project_replacement(cx) {
                    return;
                }
                self.begin_new_project_flow(cx);
            }
            AppMessage::Project(ProjectMsg::CloseProject) | AppMessage::CloseProject => {
                if self.workspace_active {
                    if self.project_dirty {
                        // Unsaved changes — ask the user what to do
                        self.pending_project_action = Some(PendingProjectAction::CloseProject);
                        self.continue_pending_project_action_after_save = false;
                        self.confirm_close_project = true;
                        cx.notify();
                    } else {
                        // Nothing unsaved — close silently
                        if let Err(e) = self.close_and_new_project(cx) {
                            self.set_error(format!("cerrar proyecto: {e:#}"));
                            cx.notify();
                        }
                    }
                }
            }
            AppMessage::Project(ProjectMsg::ConfirmCloseProject)
            | AppMessage::ConfirmCloseProject => {
                if let Some(action) = self.pending_project_action.take() {
                    self.execute_project_action(action, cx);
                } else {
                    self.confirm_close_project = false;
                    if let Err(e) = self.close_and_new_project(cx) {
                        self.set_error(format!("nuevo proyecto: {e:#}"));
                        cx.notify();
                    }
                }
            }
            AppMessage::Project(ProjectMsg::DismissCloseProjectConfirm)
            | AppMessage::DismissCloseProjectConfirm => {
                self.confirm_close_project = false;
                self.clear_pending_project_action();
                cx.notify();
            }
            AppMessage::Project(ProjectMsg::ImportGedcom) | AppMessage::ImportGedcom => {
                if self.startup_recovery_blocks_project_replacement(cx) {
                    return;
                }
                self.import_gedcom_file(cx);
            }
            AppMessage::Project(ProjectMsg::ResumeStartupRecovery)
            | AppMessage::ResumeStartupRecovery => {
                if let Err(e) = self.resume_startup_recovery(cx) {
                    self.set_error(format!("resume recovery: {e:#}"));
                    cx.notify();
                }
            }
            AppMessage::Project(ProjectMsg::OpenSavedProjectFromRecovery)
            | AppMessage::OpenSavedProjectFromRecovery => {
                if let Err(e) = self.open_saved_project_from_recovery(cx) {
                    self.set_error(format!("open saved project: {e:#}"));
                    cx.notify();
                }
            }
            AppMessage::Project(ProjectMsg::DiscardStartupRecovery)
            | AppMessage::DiscardStartupRecovery => {
                self.discard_startup_recovery();
                cx.notify();
            }
            AppMessage::Project(ProjectMsg::RestoreAutoBackup(path))
            | AppMessage::RestoreAutoBackup(path) => {
                self.auto_backup_restore_confirm = Some(path);
                cx.notify();
            }
            AppMessage::Project(ProjectMsg::ConfirmAutoBackupRestore)
            | AppMessage::ConfirmAutoBackupRestore => {
                if let Some(path) = self.auto_backup_restore_confirm.take() {
                    if let Err(e) = self.restore_auto_backup(path, cx) {
                        self.set_error(format!("restore backup: {e:#}"));
                    }
                    cx.notify();
                }
            }
            AppMessage::Project(ProjectMsg::DismissAutoBackupRestore)
            | AppMessage::DismissAutoBackupRestore => {
                self.auto_backup_restore_confirm = None;
                cx.notify();
            }

            // ─── DNA ─────────────────────────────────────────────────────────────
            AppMessage::SetMatchesFilter(_)
            | AppMessage::SetMatchesSort(_)
            | AppMessage::SetMatchesPage(_)
            | AppMessage::SelectMatch(_)
            | AppMessage::SetMatchesViewMode(_)
            | AppMessage::SetChromosomesViewMode(_)
            | AppMessage::SetAnalysisSubTab(_)
            | AppMessage::LoadDnaForPerson(_)
            | AppMessage::SetDnaTab(_)
            | AppMessage::ImportDnaSegments
            | AppMessage::ImportDnaRawSnps
            | AppMessage::ToggleDnaPersonPicker
            | AppMessage::ToggleDnaImportMenu
            | AppMessage::ToggleDnaTabOverflow
            | AppMessage::OpenDnaImportPicker(_)
            | AppMessage::DnaImportPickerSelectPerson(_)
            | AppMessage::LoadSnpMarkers { .. }
            | AppMessage::SetSnpPage(_)
            | AppMessage::SelectChromosome(_)
            | AppMessage::SelectSnpRow(_)
            | AppMessage::LoadRoh
            | AppMessage::LoadTraitDb { .. }
            | AppMessage::SetTraitDbPage(_)
            | AppMessage::SelectTraitRow(_)
            | AppMessage::OpenTraitForm(_)
            | AppMessage::CloseTraitForm
            | AppMessage::SaveTraitForm
            | AppMessage::DeleteTrait { .. }
            | AppMessage::SetTraitFormCategory(_)
            | AppMessage::SelectKinshipMatch(_)
            | AppMessage::ComputeTriangulation
            | AppMessage::ToggleKinshipPanel
            | AppMessage::ImportTraitsCsv
            | AppMessage::DismissTraitImportResult
            | AppMessage::LoadSnpGenomeStats
            | AppMessage::ComputeClusters
            | AppMessage::SelectCluster(_)
            | AppMessage::ToggleClusterSingletons
            | AppMessage::BeginRenameCluster(_)
            | AppMessage::ConfirmRenameCluster(_)
            | AppMessage::CancelRenameCluster
            | AppMessage::SetClusterBranch { .. }
            | AppMessage::ToggleMatchExcluded(_)
            | AppMessage::SuggestMatchLinks { .. }
            | AppMessage::AcceptMatchLink { .. }
            | AppMessage::RejectMatchLink { .. }
            | AppMessage::DeferMatchLink { .. }
            | AppMessage::MatchLinksLoaded { .. }
            | AppMessage::ToggleXDnaFilter
            | AppMessage::AddCompareKit { .. }
            | AppMessage::RemoveCompareKit(_)
            | AppMessage::SetCompareChrFilter(_)
            | AppMessage::CompareKitsLoaded(_)
            | AppMessage::ToggleMatchWorkQueue
            | AppMessage::RecalculateMatchPriorities { .. }
            | AppMessage::MatchPrioritiesLoaded { .. }
            | AppMessage::ToggleMatchAnalyzed { .. }
            | AppMessage::SelectBrowserChromosome(_)
            | AppMessage::DownloadSnpAnnotations
            | AppMessage::SnpAnnotationProgress(_, _)
            | AppMessage::DismissSnpAnnotResult
            | AppMessage::LoadSnpLibrary { .. }
            | AppMessage::SetSnpLibPage(_)
            | AppMessage::SetSnpLibCategory(_)
            | AppMessage::SelectSnpLibEntry(_)
            | AppMessage::FetchSnpediaPage(_)
            | AppMessage::SnpediaPageResult { .. }
            | AppMessage::ExportDnaCsv
            | AppMessage::ExportDnaMatchesCsv
            | AppMessage::ExportDnaSegmentsCsv
            | AppMessage::ExportDnaTraitsCsv
            | AppMessage::ExportDnaEthnicityCsv
            | AppMessage::ToggleDnaExportMenu
            | AppMessage::DnaExportDone(_)
            | AppMessage::LoadCases { .. }
            | AppMessage::CasesLoaded { .. }
            | AppMessage::NewCase { .. }
            | AppMessage::CaseCreated { .. }
            | AppMessage::SetCaseStatus { .. }
            | AppMessage::SelectCase { .. }
            | AppMessage::AddMatchToCase { .. }
            | AppMessage::RemoveMatchFromCase { .. }
            | AppMessage::CaseMatchesLoaded { .. }
            | AppMessage::ToggleCaseForm
            | AppMessage::LoadCaseHistory { .. }
            | AppMessage::CaseHistoryLoaded { .. }
            | AppMessage::AddCaseNote { .. }
            | AppMessage::RunConflictDetection { .. }
            | AppMessage::ConflictsLoaded { .. }
            | AppMessage::SetConflictStatus { .. }
            | AppMessage::GenerateMrcaHypotheses { .. }
            | AppMessage::MrcaHypothesesLoaded { .. }
            | AppMessage::SetHypothesisStatus { .. }
            | AppMessage::SelectHypothesis { .. }
            | AppMessage::SetCompareHypothesis { .. }
            | AppMessage::SetHypothesesFilter { .. }
            | AppMessage::ImportHaplogroupDb(_)
            | AppMessage::HaplogroupDbImported(_)
            | AppMessage::ComputeHaplogroups
            | AppMessage::HaplogroupsComputed(_)
            | AppMessage::DismissHaplogroupResult
            | AppMessage::MergeDuplicates { .. }
            | AppMessage::SkipDuplicate { .. }
            | AppMessage::SetDedupePage(_)
            | AppMessage::ReloadDedupe => self.handle_dna_msg(msg, cx),

            // ─── Historical events ────────────────────────────────────────────────
            AppMessage::ShowHistoricalForm => {
                self.historical.form_show = true;
                cx.notify();
            }
            AppMessage::HideHistoricalForm => {
                self.historical.form_show = false;
                cx.notify();
            }
            AppMessage::SaveHistoricalForm => {
                self.save_historical_form(cx);
            }
            AppMessage::DeleteHistoricalEvent(id) => {
                self.delete_historical_event(id, cx);
            }
            AppMessage::SyncHistoricalEvents => {
                self.sync_historical_from_service(cx);
            }
            AppMessage::SetHistoricalPage(page) => {
                self.historical.page = page;
                cx.notify();
            }
            AppMessage::Historical(HistoricalMsg::YearSliderMouseDown { thumb, screen_x })
            | AppMessage::YearSliderMouseDown { thumb, screen_x } => {
                use crate::gui::state::historical_state::{
                    YEAR_SLIDER_MAX, YEAR_SLIDER_MIN, YEAR_SLIDER_WIDTH,
                };
                let year_range = (YEAR_SLIDER_MAX - YEAR_SLIDER_MIN) as f32;
                let frac = if thumb == 0 {
                    (self.historical.year_from - YEAR_SLIDER_MIN) as f32 / year_range
                } else {
                    (self.historical.year_to - YEAR_SLIDER_MIN) as f32 / year_range
                };
                self.historical.year_slider_bar_left_x = screen_x - frac * YEAR_SLIDER_WIDTH;
                self.historical.year_slider_dragging = Some(thumb);
                cx.notify();
            }
            AppMessage::Historical(HistoricalMsg::YearSliderMouseMove { screen_x })
            | AppMessage::YearSliderMouseMove { screen_x } => {
                use crate::gui::state::historical_state::{
                    YEAR_SLIDER_MAX, YEAR_SLIDER_MIN, YEAR_SLIDER_WIDTH,
                };
                let Some(thumb) = self.historical.year_slider_dragging else {
                    return;
                };
                let year_range = (YEAR_SLIDER_MAX - YEAR_SLIDER_MIN) as f32;
                let frac = ((screen_x - self.historical.year_slider_bar_left_x)
                    / YEAR_SLIDER_WIDTH)
                    .clamp(0.0, 1.0);
                const MAX_YEAR_SPAN: i32 = 80;
                let year = YEAR_SLIDER_MIN + (frac * year_range).round() as i32;
                if thumb == 0 {
                    let clamped = year
                        .min(self.historical.year_to)
                        .max(self.historical.year_to - MAX_YEAR_SPAN);
                    self.historical.year_from = clamped;
                    self.historical.sync_input_year_from.update(cx, |i, _| {
                        i.set_content(clamped.to_string());
                    });
                } else {
                    let clamped = year
                        .max(self.historical.year_from)
                        .min(self.historical.year_from + MAX_YEAR_SPAN);
                    self.historical.year_to = clamped;
                    self.historical.sync_input_year_to.update(cx, |i, _| {
                        i.set_content(clamped.to_string());
                    });
                }
                cx.notify();
            }
            AppMessage::Historical(HistoricalMsg::YearSliderMouseUp)
            | AppMessage::YearSliderMouseUp => {
                self.historical.year_slider_dragging = None;
                cx.notify();
            }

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
            // ─── Sync / FamilySearch ──────────────────────────────────────────────
            AppMessage::Sync(_)
            | AppMessage::StartSync
            | AppMessage::CancelSync
            | AppMessage::StartTreeImport
            | AppMessage::StartStubSync
            | AppMessage::SyncSinglePerson(_)
            | AppMessage::ReloadSyncView
            | AppMessage::FsStartAuth
            | AppMessage::FsCancelAuth
            | AppMessage::FsSubmitCallback
            | AppMessage::FsLogout
            | AppMessage::FsSaveConfig
            | AppMessage::SaveSettingsRootPerson
            | AppMessage::FindConnection
            | AppMessage::SetConnectionHubMode(_)
            | AppMessage::FindHubConnections
            | AppMessage::AddHubPerson(_)
            | AppMessage::RemoveHubPerson(_) => self.handle_sync_msg(msg, cx),

            // ─── Sources CRUD (Fase 17) ────────────────────────────────────────────
            AppMessage::Sources(SourcesMsg::AddPersonSource(person_id))
            | AppMessage::AddPersonSource(person_id) => {
                let ed = &mut self.explorer.source_editor;
                ed.open = true;
                ed.editing_key = None;
                ed.source_type = "unknown".to_string();
                ed.confidence = "medium".to_string();
                ed.error = None;
                ed.fact_links.clear();
                ed.library_results.clear();
                ed.save_to_library_pending = false;
                let _ = person_id;
                for inp in [
                    ed.title_input.clone(),
                    ed.author_input.clone(),
                    ed.publisher_input.clone(),
                    ed.year_input.clone(),
                    ed.url_input.clone(),
                    ed.page_input.clone(),
                    ed.repository_input.clone(),
                    ed.date_accessed_input.clone(),
                    ed.notes_input.clone(),
                ] {
                    inp.update(cx, |i, _| i.set_content(""));
                }
                cx.notify();
            }
            AppMessage::Sources(SourcesMsg::EditPersonSource {
                person_id,
                source_key,
            })
            | AppMessage::EditPersonSource {
                person_id,
                source_key,
            } => {
                let _ = person_id;
                if let Some(src) = self
                    .explorer
                    .person_sources
                    .iter()
                    .find(|s| s.source_key == source_key)
                    .cloned()
                {
                    let ed = &mut self.explorer.source_editor;
                    ed.editing_key = Some(source_key);
                    ed.source_type = src.source_type.clone();
                    ed.confidence = src.confidence.clone();
                    ed.error = None;
                    ed.fact_links.clear();
                    ed.library_results.clear();
                    ed.save_to_library_pending = false;
                    let title = src.title.clone();
                    let author = src.author.clone().unwrap_or_default();
                    let publisher = src.publisher.clone().unwrap_or_default();
                    let year = src
                        .year_published
                        .map(|y| y.to_string())
                        .unwrap_or_default();
                    let url = src.url.clone().unwrap_or_default();
                    let page = src.page_reference.clone().unwrap_or_default();
                    let repo = src.repository.clone().unwrap_or_default();
                    let da = src.date_accessed.clone().unwrap_or_default();
                    let notes = src.notes.clone().unwrap_or_default();
                    ed.title_input.update(cx, |i, _| i.set_content(&title));
                    ed.author_input.update(cx, |i, _| i.set_content(&author));
                    ed.publisher_input
                        .update(cx, |i, _| i.set_content(&publisher));
                    ed.year_input.update(cx, |i, _| i.set_content(&year));
                    ed.url_input.update(cx, |i, _| i.set_content(&url));
                    ed.page_input.update(cx, |i, _| i.set_content(&page));
                    ed.repository_input.update(cx, |i, _| i.set_content(&repo));
                    ed.date_accessed_input.update(cx, |i, _| i.set_content(&da));
                    ed.notes_input.update(cx, |i, _| i.set_content(&notes));
                    ed.open = true;
                    cx.notify();
                }
            }
            AppMessage::Sources(SourcesMsg::CancelPersonSource)
            | AppMessage::CancelPersonSource => {
                self.explorer.source_editor.open = false;
                cx.notify();
            }
            AppMessage::Sources(SourcesMsg::SetSourceType(st)) | AppMessage::SetSourceType(st) => {
                self.explorer.source_editor.source_type = st;
                cx.notify();
            }
            AppMessage::Sources(SourcesMsg::SetSourceConfidence(c))
            | AppMessage::SetSourceConfidence(c) => {
                self.explorer.source_editor.confidence = c;
                cx.notify();
            }
            AppMessage::Sources(SourcesMsg::SavePersonSource {
                person_id,
                source_key,
                form,
            })
            | AppMessage::SavePersonSource {
                person_id,
                source_key,
                form,
            } => {
                self.save_person_source(person_id, source_key, form, cx);
            }
            AppMessage::Sources(SourcesMsg::ConfirmDeletePersonSource {
                person_id,
                source_key,
            })
            | AppMessage::ConfirmDeletePersonSource {
                person_id,
                source_key,
            } => {
                self.explorer.source_delete_confirm = Some((person_id, source_key));
                cx.notify();
            }
            AppMessage::Sources(SourcesMsg::DeletePersonSource {
                person_id,
                source_key,
            })
            | AppMessage::DeletePersonSource {
                person_id,
                source_key,
            } => {
                self.delete_person_source(person_id, source_key, cx);
            }
            AppMessage::PersonSourceSaved(_) => {
                cx.notify();
            }
            AppMessage::Sources(SourcesMsg::SearchSourceLibrary(q))
            | AppMessage::SearchSourceLibrary(q) => {
                self.search_source_library(q, cx);
            }
            AppMessage::Sources(SourcesMsg::SourceLibraryResults(results))
            | AppMessage::SourceLibraryResults(results) => {
                self.explorer.source_editor.library_results = results;
                cx.notify();
            }
            AppMessage::Sources(SourcesMsg::ImportFromLibrary(lk))
            | AppMessage::ImportFromLibrary(lk) => {
                self.import_library_entry(lk, cx);
            }
            AppMessage::Sources(SourcesMsg::SaveSourceToLibrary)
            | AppMessage::SaveSourceToLibrary => {
                self.explorer.source_editor.save_to_library_pending = true;
                self.save_source_to_library(cx);
            }
            AppMessage::Sources(SourcesMsg::ToggleFactLink { fact_type })
            | AppMessage::ToggleFactLink { fact_type } => {
                // Only works if a source is being edited for a known person.
                if let (Some(sk), Some(pid)) = (
                    self.explorer.source_editor.editing_key.clone(),
                    self.explorer.selected_person_id.clone(),
                ) {
                    let already = self
                        .explorer
                        .source_editor
                        .fact_links
                        .iter()
                        .any(|fl| fl.fact_type.as_deref() == Some(&fact_type));
                    if already {
                        self.explorer
                            .source_editor
                            .fact_links
                            .retain(|fl| fl.fact_type.as_deref() != Some(&fact_type));
                    } else {
                        let db_path = self.db_path.clone();
                        let ft = fact_type.clone();
                        let sk2 = sk.clone();
                        let pid2 = pid.clone();
                        cx.spawn(
                            move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                                let mut cx = cx.clone();
                                async move {
                                    let _ = cx
                                        .background_executor()
                                        .spawn(async move {
                                            let conn = familybook::db::open_connection(&db_path)?;
                                            familybook::db::sources::link_source_to_fact(
                                                &conn, &pid2, &sk2, &ft, None,
                                            )
                                        })
                                        .await;
                                    this.update(&mut cx, |_this, cx: &mut gpui::Context<Self>| {
                                        cx.notify();
                                    })
                                    .ok();
                                }
                            },
                        )
                        .detach();
                        // Optimistic update
                        self.explorer.source_editor.fact_links.push(
                            familybook::db::sources::SourceFactLink {
                                id: 0,
                                source_key: sk,
                                fact_type: Some(fact_type),
                                fact_id: None,
                            },
                        );
                    }
                    cx.notify();
                }
            }

            // ─── Notes CRUD (Fase 16) ──────────────────────────────────────────────
            AppMessage::Notes(NotesMsg::AddPersonNote(person_id))
            | AppMessage::AddPersonNote(person_id) => {
                self.explorer.note_editor.open = true;
                self.explorer.note_editor.editing_key = None;
                self.explorer.note_editor.note_type = "general".to_string();
                self.explorer.note_editor.error = None;
                self.explorer
                    .note_editor
                    .subject_input
                    .update(cx, |inp, _| inp.set_content(""));
                self.explorer
                    .note_editor
                    .body_input
                    .update(cx, |inp, _| inp.set_content(""));
                let _ = person_id; // current person implied by selected_person_id
                cx.notify();
            }
            AppMessage::Notes(NotesMsg::EditPersonNote {
                person_id,
                note_key,
            })
            | AppMessage::EditPersonNote {
                person_id,
                note_key,
            } => {
                let _ = person_id;
                // Find the note in the loaded list and pre-fill the editor.
                if let Some(note) = self
                    .explorer
                    .person_notes
                    .iter()
                    .find(|n| n.note_key == note_key)
                    .cloned()
                {
                    let subject = note.subject.clone().unwrap_or_default();
                    let body = note.text_value.clone().unwrap_or_default();
                    let note_type = note.note_type.clone();
                    self.explorer.note_editor.editing_key = Some(note_key);
                    self.explorer.note_editor.note_type = note_type;
                    self.explorer.note_editor.error = None;
                    self.explorer
                        .note_editor
                        .subject_input
                        .update(cx, |inp, _| inp.set_content(&subject));
                    self.explorer
                        .note_editor
                        .body_input
                        .update(cx, |inp, _| inp.set_content(&body));
                    self.explorer.note_editor.open = true;
                    cx.notify();
                }
            }
            AppMessage::Notes(NotesMsg::CancelPersonNote) | AppMessage::CancelPersonNote => {
                self.explorer.note_editor.open = false;
                cx.notify();
            }
            AppMessage::Notes(NotesMsg::SetNoteType(nt)) | AppMessage::SetNoteType(nt) => {
                self.explorer.note_editor.note_type = nt;
                cx.notify();
            }
            AppMessage::Notes(NotesMsg::SavePersonNote {
                person_id,
                note_key,
                subject,
                body,
                note_type,
            })
            | AppMessage::SavePersonNote {
                person_id,
                note_key,
                subject,
                body,
                note_type,
            } => {
                self.save_person_note(person_id, note_key, subject, body, note_type, cx);
            }
            AppMessage::Notes(NotesMsg::ConfirmDeletePersonNote {
                person_id,
                note_key,
            })
            | AppMessage::ConfirmDeletePersonNote {
                person_id,
                note_key,
            } => {
                self.explorer.note_delete_confirm = Some((person_id, note_key));
                cx.notify();
            }
            AppMessage::Notes(NotesMsg::DeletePersonNote {
                person_id,
                note_key,
            })
            | AppMessage::DeletePersonNote {
                person_id,
                note_key,
            } => {
                self.delete_person_note(person_id, note_key, cx);
            }
            AppMessage::PersonNoteSaved(_person_id) => {
                cx.notify();
            }

            // ─── Status / Info ─────────────────────────────────────────────────────
            AppMessage::Ui(UiMsg::ReloadDbStatus) | AppMessage::ReloadDbStatus => {
                self.db_status = None;
                self.db_status_loading = false;
                self.extended_stats = None;
                self.extended_stats_loading = false;
                self.load_db_status_if_needed(cx);
                self.load_extended_stats(cx);
            }
            AppMessage::LoadExtendedStats => {
                self.load_extended_stats(cx);
            }
            AppMessage::Ui(UiMsg::ExtendedStatsLoaded(stats))
            | AppMessage::ExtendedStatsLoaded(stats) => {
                self.extended_stats = Some(stats);
                self.extended_stats_loading = false;
                cx.notify();
            }
            AppMessage::Ui(UiMsg::ToggleStatsSection(idx))
            | AppMessage::ToggleStatsSection(idx) => {
                match idx {
                    0 => self.stats_geo_expanded = !self.stats_geo_expanded,
                    1 => self.stats_longevity_expanded = !self.stats_longevity_expanded,
                    _ => self.stats_surnames_expanded = !self.stats_surnames_expanded,
                }
                cx.notify();
            }

            // ─── UI / Theme / Language ──────────────────────────────────────────────
            AppMessage::ToggleTheme => {
                self.cycle_theme_mode(cx);
            }
            AppMessage::SetTheme(mode) => {
                self.set_theme_mode(mode, cx);
            }
            AppMessage::ToggleThemeCombo => {
                self.theme_combo_open = !self.theme_combo_open;
                cx.notify();
            }
            AppMessage::SetLanguage(lang) => {
                self.set_lang(lang, cx);
            }
            AppMessage::ToggleLangCombo => {
                self.lang_combo_open = !self.lang_combo_open;
                cx.notify();
            }
            AppMessage::Ui(UiMsg::DismissNotice) | AppMessage::DismissNotice => {
                self.notice = None;
                cx.notify();
            }
            AppMessage::Ui(UiMsg::SetReopenLastProject(enabled))
            | AppMessage::SetReopenLastProject(enabled) => {
                self.reopen_last_project = enabled;
                let db_path = self.db_path.clone();
                let val = if enabled { "1" } else { "0" };
                cx.background_executor()
                    .spawn(async move {
                        if let Ok(conn) = familybook::db::open_connection(&db_path) {
                            let _ =
                                familybook::db::metadata::set(&conn, "reopen_last_project", val);
                        }
                    })
                    .detach();
                cx.notify();
            }
            AppMessage::Ui(UiMsg::ToggleGlobalSearch) | AppMessage::ToggleGlobalSearch => {
                self.global_search_open = !self.global_search_open;
                if !self.global_search_open {
                    self.global_search_input
                        .update(cx, |i, _| i.set_content(""));
                }
                cx.notify();
            }
            AppMessage::Ui(UiMsg::ToggleShortcutsOverlay) | AppMessage::ToggleShortcutsOverlay => {
                self.shortcuts_overlay_open = !self.shortcuts_overlay_open;
                cx.notify();
            }
            AppMessage::UndoPersonEdit => {
                self.undo_person_edit(cx);
            }
            AppMessage::RedoPersonEdit => {
                self.redo_person_edit(cx);
            }
            AppMessage::Ui(UiMsg::GlobalSearchNavigate(pid))
            | AppMessage::GlobalSearchNavigate(pid) => {
                self.global_search_open = false;
                self.global_search_input
                    .update(cx, |i, _| i.set_content(""));
                // If the node is visible in the current tree layout, navigate to Tree
                // and pan/highlight it. Otherwise fall back to Explorer.
                let in_tree = self
                    .tree
                    .layout
                    .as_ref()
                    .map(|l| l.nodes.iter().any(|n| n.person_id == pid))
                    .unwrap_or(false);
                if in_tree {
                    self.active_view = View::Tree;
                    // Highlight just this node using the existing path-highlight mechanism.
                    self.tree.highlighted_path_ids = std::iter::once(pid.clone()).collect();
                    // Pan to center the node.
                    if let Some(node) = self
                        .tree
                        .layout
                        .as_ref()
                        .and_then(|l| l.nodes.iter().find(|n| n.person_id == pid))
                    {
                        let tx = -node.center.x * self.tree.zoom;
                        let ty = -node.center.y * self.tree.zoom;
                        self.animate_pan_to(tx, ty, cx);
                    }
                    self.explorer.selected_person_id = Some(pid.clone());
                    self.load_person_detail_for_id(pid, cx);
                } else {
                    self.active_view = View::Explorer;
                    self.handle_message(ExplorerMsg::SelectPerson(pid), cx);
                }
            }
            AppMessage::ImportDnaMatchesFromFs => {
                let pid = self.dna.person_id.clone().unwrap_or_default();
                if pid.is_empty() {
                    self.set_error(i18n::t(self.lang).status_no_dna_person.to_string());
                } else if !self.fs.fs_connected {
                    self.set_error(i18n::t(self.lang).status_connect_fs_first.to_string());
                } else {
                    self.import_dna_matches_from_fs(pid, cx);
                }
            }
            AppMessage::Ui(UiMsg::HighlightPathInTree(ids))
            | AppMessage::HighlightPathInTree(ids) => {
                self.tree.highlighted_path_ids = ids.into_iter().collect();
                self.active_view = View::Tree;
                cx.notify();
            }
            AppMessage::Ui(UiMsg::ClearTreePathHighlight) | AppMessage::ClearTreePathHighlight => {
                self.tree.highlighted_path_ids.clear();
                cx.notify();
            }

            // ─── GEDCOM Import Preview (F26) ──────────────────────────────────
            AppMessage::Project(ProjectMsg::GedcomSetResolution { xref, resolution })
            | AppMessage::GedcomSetResolution { xref, resolution } => {
                self.gedcom_conflict_resolutions.insert(xref, resolution);
                cx.notify();
            }
            AppMessage::Project(ProjectMsg::GedcomConfirmImport)
            | AppMessage::GedcomConfirmImport => {
                self.confirm_gedcom_import(cx);
            }
            AppMessage::Project(ProjectMsg::GedcomCancelPreview)
            | AppMessage::GedcomCancelPreview => {
                self.gedcom_pending_import = None;
                self.gedcom_conflict_resolutions.clear();
                cx.notify();
            }

            // ── Explorer Advanced Filters (F29) ───────────────────────────
            AppMessage::Explorer(ExplorerMsg::ToggleExplorerFilterPanel)
            | AppMessage::ToggleExplorerFilterPanel => {
                self.explorer.filter_panel_open = !self.explorer.filter_panel_open;
                cx.notify();
            }
            AppMessage::Explorer(ExplorerMsg::SetFilterDeceased(val))
            | AppMessage::SetFilterDeceased(val) => {
                self.explorer.filter_deceased = val;
                self.explorer.people_page = 0;
                cx.notify();
            }
            AppMessage::Explorer(ExplorerMsg::SetFilterGender(val))
            | AppMessage::SetFilterGender(val) => {
                self.explorer.filter_gender = val;
                self.explorer.people_page = 0;
                cx.notify();
            }
            AppMessage::Explorer(ExplorerMsg::ClearExplorerFilters)
            | AppMessage::ClearExplorerFilters => {
                self.explorer.filter_deceased = 0;
                self.explorer.filter_gender = None;
                self.explorer.people_page = 0;
                cx.notify();
            }

            // ── Fact Editor (F30) ─────────────────────────────────────────
            AppMessage::Facts(FactsMsg::OpenFactEditor(fact_id_opt))
            | AppMessage::OpenFactEditor(fact_id_opt) => {
                match fact_id_opt {
                    None => {
                        // New fact — clear inputs
                        self.explorer.fact_editor.editing_id = None;
                        self.explorer.fact_editor.fact_type = "occupation".to_string();
                        self.explorer.fact_editor.error = None;
                        self.explorer
                            .fact_editor
                            .date_input
                            .update(cx, |i, _| i.set_content(""));
                        self.explorer
                            .fact_editor
                            .place_input
                            .update(cx, |i, _| i.set_content(""));
                        self.explorer
                            .fact_editor
                            .value_input
                            .update(cx, |i, _| i.set_content(""));
                    }
                    Some(fact_id) => {
                        // Edit existing — find in person_detail.facts
                        let found = self.explorer.person_detail.as_ref().and_then(|d| {
                            d.facts.iter().find(|f| f.fact_id == Some(fact_id)).cloned()
                        });
                        if let Some(fact) = found {
                            self.explorer.fact_editor.editing_id = Some(fact_id);
                            self.explorer.fact_editor.fact_type = fact.fact_type.clone();
                            self.explorer.fact_editor.error = None;
                            let date = fact.date_original.clone().unwrap_or_default();
                            let place = fact.place_original.clone().unwrap_or_default();
                            let value = fact.fact_value.clone().unwrap_or_default();
                            self.explorer
                                .fact_editor
                                .date_input
                                .update(cx, |i, _| i.set_content(&date));
                            self.explorer
                                .fact_editor
                                .place_input
                                .update(cx, |i, _| i.set_content(&place));
                            self.explorer
                                .fact_editor
                                .value_input
                                .update(cx, |i, _| i.set_content(&value));
                        } else {
                            return; // fact not found, ignore
                        }
                    }
                }
                self.explorer.fact_editor.open = true;
                cx.notify();
            }
            AppMessage::Facts(FactsMsg::CloseFactEditor) | AppMessage::CloseFactEditor => {
                self.explorer.fact_editor.open = false;
                cx.notify();
            }
            AppMessage::Facts(FactsMsg::SetFactEditorType(ft))
            | AppMessage::SetFactEditorType(ft) => {
                self.explorer.fact_editor.fact_type = ft;
                cx.notify();
            }
            AppMessage::Facts(FactsMsg::SaveFact) | AppMessage::SaveFact => {
                let Some(person_id) = self.explorer.selected_person_id.clone() else {
                    return;
                };
                let fact_type = self.explorer.fact_editor.fact_type.clone();
                let date_val = self
                    .explorer
                    .fact_editor
                    .date_input
                    .read(cx)
                    .content()
                    .to_string();
                let place_val = self
                    .explorer
                    .fact_editor
                    .place_input
                    .read(cx)
                    .content()
                    .to_string();
                let value_val = self
                    .explorer
                    .fact_editor
                    .value_input
                    .read(cx)
                    .content()
                    .to_string();
                let editing_id = self.explorer.fact_editor.editing_id;
                let db_path = self.db_path.clone();

                let date_opt = if date_val.trim().is_empty() {
                    None
                } else {
                    Some(date_val.trim().to_string())
                };
                let place_opt = if place_val.trim().is_empty() {
                    None
                } else {
                    Some(place_val.trim().to_string())
                };
                let value_opt = if value_val.trim().is_empty() {
                    None
                } else {
                    Some(value_val.trim().to_string())
                };

                cx.spawn(
                    move |this: gpui::WeakEntity<GpuiRoot>, cx: &mut gpui::AsyncApp| {
                        let mut cx = cx.clone();
                        async move {
                            let result = cx
                                .background_executor()
                                .spawn(async move {
                                    let conn = familybook::db::open_connection(&db_path)?;
                                    if let Some(id) = editing_id {
                                        familybook::db::person_facts_v2::update_fact(
                                            &conn,
                                            id,
                                            &fact_type,
                                            date_opt.as_deref(),
                                            place_opt.as_deref(),
                                            value_opt.as_deref(),
                                        )?;
                                    } else {
                                        familybook::db::person_facts_v2::insert_raw_fact(
                                            &conn,
                                            &person_id,
                                            &fact_type,
                                            date_opt.as_deref(),
                                            place_opt.as_deref(),
                                            value_opt.as_deref(),
                                        )?;
                                    }
                                    anyhow::Ok(())
                                })
                                .await;
                            let _ = this.update(&mut cx, |root, cx| {
                                root.explorer.fact_editor.open = false;
                                match result {
                                    Ok(_) => root.handle_message(AppMessage::FactSaved, cx),
                                    Err(e) => {
                                        root.explorer.fact_editor.error = Some(format!("{e:#}"));
                                        root.explorer.fact_editor.open = true;
                                        cx.notify();
                                    }
                                }
                            });
                        }
                    },
                )
                .detach();
            }
            AppMessage::FactSaved => {
                // Reload person detail to pick up the new/updated fact
                if let Some(pid) = self.explorer.selected_person_id.clone() {
                    self.load_person_detail_for_id(pid, cx);
                }
                cx.notify();
            }
            AppMessage::Facts(FactsMsg::ConfirmDeleteFact(person_id, fact_id))
            | AppMessage::ConfirmDeleteFact(person_id, fact_id) => {
                self.explorer.fact_delete_confirm = Some((person_id, fact_id));
                cx.notify();
            }
            AppMessage::Facts(FactsMsg::DeleteFact(person_id, fact_id))
            | AppMessage::DeleteFact(person_id, fact_id) => {
                let db_path = self.db_path.clone();
                cx.spawn(
                    move |this: gpui::WeakEntity<GpuiRoot>, cx: &mut gpui::AsyncApp| {
                        let mut cx = cx.clone();
                        async move {
                            let result = cx
                                .background_executor()
                                .spawn(async move {
                                    let conn = familybook::db::open_connection(&db_path)?;
                                    familybook::db::person_facts_v2::delete_fact(&conn, fact_id)?;
                                    anyhow::Ok(person_id)
                                })
                                .await;
                            let _ = this.update(&mut cx, |root, cx| {
                                root.explorer.fact_delete_confirm = None;
                                match result {
                                    Ok(_) => root.handle_message(AppMessage::FactDeleted, cx),
                                    Err(e) => root.set_error(format!("delete fact: {e:#}")),
                                }
                            });
                        }
                    },
                )
                .detach();
            }
            AppMessage::Facts(FactsMsg::CancelDeleteFact) | AppMessage::CancelDeleteFact => {
                self.explorer.fact_delete_confirm = None;
                cx.notify();
            }
            AppMessage::FactDeleted => {
                if let Some(pid) = self.explorer.selected_person_id.clone() {
                    self.load_person_detail_for_id(pid, cx);
                }
                cx.notify();
            }
            AppMessage::Facts(FactsMsg::AttachBlobToFact(blob_id, fact_id))
            | AppMessage::AttachBlobToFact(blob_id, fact_id) => {
                let db_path = self.db_path.clone();
                cx.spawn(
                    move |this: gpui::WeakEntity<GpuiRoot>, cx: &mut gpui::AsyncApp| {
                        let mut cx = cx.clone();
                        async move {
                            let result = cx
                                .background_executor()
                                .spawn(async move {
                                    let conn = familybook::db::open_connection(&db_path)?;
                                    familybook::db::media_blobs::set_blob_fact(
                                        &conn,
                                        blob_id,
                                        Some(fact_id),
                                    )?;
                                    anyhow::Ok(())
                                })
                                .await;
                            let _ = this.update(&mut cx, |root, cx| {
                                if let Err(e) = result {
                                    root.set_error(format!("attach media: {e:#}"));
                                }
                                // Reload media blobs list
                                if let Some(pid) = root.explorer.selected_person_id.clone() {
                                    root.load_person_detail_for_id(pid, cx);
                                }
                                cx.notify();
                            });
                        }
                    },
                )
                .detach();
            }
            AppMessage::Facts(FactsMsg::DetachBlobFromFact(blob_id))
            | AppMessage::DetachBlobFromFact(blob_id) => {
                let db_path = self.db_path.clone();
                cx.spawn(
                    move |this: gpui::WeakEntity<GpuiRoot>, cx: &mut gpui::AsyncApp| {
                        let mut cx = cx.clone();
                        async move {
                            let result = cx
                                .background_executor()
                                .spawn(async move {
                                    let conn = familybook::db::open_connection(&db_path)?;
                                    familybook::db::media_blobs::set_blob_fact(
                                        &conn, blob_id, None,
                                    )?;
                                    anyhow::Ok(())
                                })
                                .await;
                            let _ = this.update(&mut cx, |root, cx| {
                                if let Err(e) = result {
                                    root.set_error(format!("detach media: {e:#}"));
                                }
                                if let Some(pid) = root.explorer.selected_person_id.clone() {
                                    root.load_person_detail_for_id(pid, cx);
                                }
                                cx.notify();
                            });
                        }
                    },
                )
                .detach();
            }

            // ── Marriage editor (F32) ─────────────────────────────────────
            AppMessage::Facts(FactsMsg::LoadMarriageFacts) | AppMessage::LoadMarriageFacts => {
                let Some(pid) = self.explorer.selected_person_id.clone() else {
                    return;
                };
                let db_path = self.db_path.clone();
                cx.spawn(
                    move |this: gpui::WeakEntity<GpuiRoot>, cx: &mut gpui::AsyncApp| {
                        let mut cx = cx.clone();
                        async move {
                            let result = cx
                                .background_executor()
                                .spawn(async move {
                                    let conn = familybook::db::open_connection(&db_path)?;
                                    familybook::db::relationship_facts::list_for_person(&conn, &pid)
                                })
                                .await;
                            let _ = this.update(&mut cx, |root, cx| match result {
                                Ok(facts) => {
                                    root.handle_message(FactsMsg::MarriageFactsLoaded(facts), cx)
                                }
                                Err(e) => root.set_error(format!("load marriage facts: {e:#}")),
                            });
                        }
                    },
                )
                .detach();
            }
            AppMessage::Facts(FactsMsg::MarriageFactsLoaded(facts))
            | AppMessage::MarriageFactsLoaded(facts) => {
                self.explorer.marriage_facts = facts;
                cx.notify();
            }
            AppMessage::Tree(TreeMsg::ToggleDescendantsSection)
            | AppMessage::ToggleDescendantsSection => {
                if self.explorer.descendants_loading {
                    return;
                }
                if self.explorer.person_descendants.is_some() {
                    self.explorer.descendants_expanded = !self.explorer.descendants_expanded;
                    cx.notify();
                    return;
                }
                let person_id = self
                    .explorer
                    .person_detail
                    .as_ref()
                    .map(|d| d.person.person_id.clone());
                let Some(person_id) = person_id else {
                    return;
                };
                self.explorer.descendants_loading = true;
                self.explorer.descendants_expanded = true;
                cx.notify();
                let db_path = self.db_path.clone();
                cx.spawn(|this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                    let mut cx = cx.clone();
                    async move {
                        let pid = person_id.clone();
                        let result = cx
                            .background_executor()
                            .spawn(async move {
                                let conn = familybook::db::open_connection(&db_path)?;
                                familybook::db::tree::load_descendants_tree(&conn, &pid, 6)
                            })
                            .await;
                        this.update(&mut cx, |this, cx| {
                            this.explorer.descendants_loading = false;
                            match result {
                                Ok(tree) => {
                                    this.handle_message(
                                        AppMessage::DescendantsLoaded(std::sync::Arc::new(tree)),
                                        cx,
                                    );
                                }
                                Err(err) => {
                                    this.explorer.descendants_expanded = false;
                                    this.set_error(format!("load descendants: {err:#}"));
                                    cx.notify();
                                }
                            }
                        })
                        .ok();
                    }
                })
                .detach();
            }
            AppMessage::DescendantsLoaded(tree) => {
                self.explorer.person_descendants = Some(tree);
                self.explorer.descendants_loading = false;
                cx.notify();
            }
            AppMessage::Explorer(ExplorerMsg::ToggleHistoricalGroup)
            | AppMessage::ToggleHistoricalGroup => {
                if self.explorer.hist_events_loading {
                    return; // already in-flight
                }
                if self.explorer.hist_events_loaded {
                    // Just toggle expand/collapse
                    self.explorer.hist_events_expanded = !self.explorer.hist_events_expanded;
                    cx.notify();
                    return;
                }
                // First expand: load historical events then expand
                let person_id = self
                    .explorer
                    .person_detail
                    .as_ref()
                    .map(|d| d.person.person_id.clone())
                    .or_else(|| self.explorer.selected_person_id.clone());
                let Some(person_id) = person_id else {
                    return;
                };
                self.explorer.hist_events_loading = true;
                self.explorer.hist_events_expanded = true; // optimistic
                cx.notify();
                let db_path = self.db_path.clone();
                cx.spawn(|this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                    let mut cx = cx.clone();
                    async move {
                        let pid = person_id.clone();
                        let result = cx
                            .background_executor()
                            .spawn(async move {
                                let conn = familybook::db::open_connection(&db_path)?;
                                familybook::db::timeline::get_person_historical_events(&conn, &pid)
                            })
                            .await;
                        this.update(&mut cx, |this, cx| {
                            this.explorer.hist_events_loading = false;
                            match result {
                                Ok(entries) => {
                                    this.handle_message(
                                        AppMessage::HistoricalEventsLoaded(entries),
                                        cx,
                                    );
                                }
                                Err(err) => {
                                    this.explorer.hist_events_expanded = false;
                                    this.set_error(format!("load historical events: {err:#}"));
                                    cx.notify();
                                }
                            }
                        })
                        .ok();
                    }
                })
                .detach();
            }
            AppMessage::HistoricalEventsLoaded(entries) => {
                self.explorer.person_hist_events = entries;
                self.explorer.hist_events_loaded = true;
                self.explorer.hist_events_loading = false;
                cx.notify();
            }
            AppMessage::Facts(FactsMsg::OpenMarriageEditor(spouse_id))
            | AppMessage::OpenMarriageEditor(spouse_id) => {
                // Pre-fill if a marriage fact already exists
                let existing = self
                    .explorer
                    .marriage_facts
                    .iter()
                    .find(|f| f.related_person_id == spouse_id && f.fact_type == "marriage")
                    .cloned();
                let date = existing
                    .as_ref()
                    .and_then(|f| f.date_original.clone())
                    .unwrap_or_default();
                let place = existing
                    .as_ref()
                    .and_then(|f| f.place_original.clone())
                    .unwrap_or_default();
                self.explorer
                    .marriage_editor
                    .date_input
                    .update(cx, |i, _| i.set_content(&date));
                self.explorer
                    .marriage_editor
                    .place_input
                    .update(cx, |i, _| i.set_content(&place));
                self.explorer.marriage_editor.spouse_id = Some(spouse_id);
                self.explorer.marriage_editor.error = None;
                self.explorer.marriage_editor.open = true;
                cx.notify();
            }
            AppMessage::Facts(FactsMsg::CloseMarriageEditor) | AppMessage::CloseMarriageEditor => {
                self.explorer.marriage_editor.open = false;
                cx.notify();
            }
            AppMessage::Facts(FactsMsg::SaveMarriageFact) | AppMessage::SaveMarriageFact => {
                let Some(person_id) = self.explorer.selected_person_id.clone() else {
                    return;
                };
                let Some(spouse_id) = self.explorer.marriage_editor.spouse_id.clone() else {
                    return;
                };
                let date_val = self
                    .explorer
                    .marriage_editor
                    .date_input
                    .read(cx)
                    .content()
                    .trim()
                    .to_string();
                let place_val = self
                    .explorer
                    .marriage_editor
                    .place_input
                    .read(cx)
                    .content()
                    .trim()
                    .to_string();
                let db_path = self.db_path.clone();
                let date_opt = if date_val.is_empty() {
                    None
                } else {
                    Some(date_val)
                };
                let place_opt = if place_val.is_empty() {
                    None
                } else {
                    Some(place_val)
                };

                cx.spawn(
                    move |this: gpui::WeakEntity<GpuiRoot>, cx: &mut gpui::AsyncApp| {
                        let mut cx = cx.clone();
                        async move {
                            let result = cx
                                .background_executor()
                                .spawn(async move {
                                    let conn = familybook::db::open_connection(&db_path)?;
                                    // Upsert for both directions of the relationship
                                    familybook::db::relationship_facts::upsert_marriage_fact(
                                        &conn,
                                        &person_id,
                                        &spouse_id,
                                        date_opt.as_deref(),
                                        place_opt.as_deref(),
                                    )?;
                                    familybook::db::relationship_facts::upsert_marriage_fact(
                                        &conn,
                                        &spouse_id,
                                        &person_id,
                                        date_opt.as_deref(),
                                        place_opt.as_deref(),
                                    )?;
                                    anyhow::Ok(())
                                })
                                .await;
                            let _ = this.update(&mut cx, |root, cx| {
                                root.explorer.marriage_editor.open = false;
                                match result {
                                    Ok(_) => {
                                        root.mark_project_dirty();
                                        root.handle_message(FactsMsg::MarriageFactSaved, cx);
                                    }
                                    Err(e) => {
                                        root.explorer.marriage_editor.error =
                                            Some(format!("{e:#}"));
                                        root.explorer.marriage_editor.open = true;
                                        cx.notify();
                                    }
                                }
                            });
                        }
                    },
                )
                .detach();
            }
            AppMessage::Facts(FactsMsg::MarriageFactSaved) | AppMessage::MarriageFactSaved => {
                if let Some(pid) = self.explorer.selected_person_id.clone() {
                    self.handle_message(FactsMsg::LoadMarriageFacts, cx);
                    let _ = pid; // marriage facts reload is sufficient, no need to reload full detail
                }
                cx.notify();
            }

            // ── Anniversaries (F28) ────────────────────────────────────────
            AppMessage::Historical(HistoricalMsg::LoadAnniversaries)
            | AppMessage::LoadAnniversaries => {
                if self.anniversaries_loading {
                    return;
                }
                self.anniversaries_loading = true;
                self.anniversaries_loaded = false;
                cx.notify();
                let db_path = self.db_path.clone();
                let window = self.anniversaries_window;
                cx.spawn(
                    move |this: gpui::WeakEntity<GpuiRoot>, cx: &mut gpui::AsyncApp| {
                        let mut cx = cx.clone();
                        async move {
                            let result = cx
                                .background_executor()
                                .spawn(async move {
                                    let conn = familybook::db::open_connection(&db_path)?;
                                    let (today_month, today_day) = get_today_month_day(&conn)?;
                                    familybook::db::anniversaries::get_upcoming_anniversaries(
                                        &conn,
                                        today_month,
                                        today_day,
                                        window,
                                    )
                                })
                                .await;
                            let _ = this.update(&mut cx, |root, cx| {
                                root.anniversaries_loading = false;
                                match result {
                                    Ok(entries) => root.handle_message(
                                        AppMessage::AnniversariesLoaded(entries),
                                        cx,
                                    ),
                                    Err(err) => root.set_error(format!("anniversaries: {err:#}")),
                                }
                                cx.notify();
                            });
                        }
                    },
                )
                .detach();
            }
            AppMessage::AnniversariesLoaded(entries) => {
                self.anniversaries = entries;
                self.anniversaries_loaded = true;
                self.anniversaries_loading = false;
                cx.notify();
            }
            AppMessage::Historical(HistoricalMsg::AnniversariesSetWindow(days))
            | AppMessage::AnniversariesSetWindow(days) => {
                self.anniversaries_window = days;
                self.anniversaries_loaded = false;
                self.handle_message(HistoricalMsg::LoadAnniversaries, cx);
            }
        }
    }
}

fn get_today_month_day(conn: &rusqlite::Connection) -> anyhow::Result<(u32, u32)> {
    let date_str: String =
        conn.query_row("SELECT strftime('%m-%d', 'now', 'localtime')", [], |row| {
            row.get(0)
        })?;
    let parts: Vec<&str> = date_str.splitn(2, '-').collect();
    let month = parts
        .first()
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(1);
    let day = parts
        .get(1)
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(1);
    Ok((month, day))
}
