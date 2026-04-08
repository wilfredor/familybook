use gpui::Context;

use super::messages::{
    AppMessage, BookMsg, DnaMsg, ExplorerMsg, FactsMsg, HistoricalMsg, MediaMsg, NotesMsg,
    ProjectMsg, SourcesMsg, SyncMsg, TreeMsg, UiMsg,
};
use super::{GpuiRoot, PendingProjectAction, View, i18n};

impl GpuiRoot {
    pub(crate) fn handle_dna_msg(&mut self, msg: AppMessage, cx: &mut Context<Self>) {
        match msg {
            // ─── DNA ─────────────────────────────────────────────────────────────
            AppMessage::SetMatchesFilter(f) => {
                self.dna.matches_ui.filter = f;
                self.dna.matches_ui.page = 0;
                self.dna.matches_ui.selected = None;
                cx.notify();
            }
            AppMessage::SetMatchesSort(col) => {
                if self.dna.matches_ui.sort_col == col {
                    self.dna.matches_ui.sort_asc = !self.dna.matches_ui.sort_asc;
                } else {
                    self.dna.matches_ui.sort_col = col;
                    // cM defaults descending; everything else ascending
                    self.dna.matches_ui.sort_asc = col != 0;
                }
                self.dna.matches_ui.page = 0;
                self.dna.matches_ui.selected = None;
                cx.notify();
            }
            AppMessage::SetMatchesPage(p) => {
                self.dna.matches_ui.page = p;
                cx.notify();
            }
            AppMessage::SelectMatch(name) => {
                self.dna.matches_ui.selected = name;
                // Clear link candidates when selection changes
                self.dna.matches_ui.link_candidates = Vec::new();
                self.dna.matches_ui.link_loading = false;
                cx.notify();
            }
            AppMessage::SetMatchesViewMode(mode) => {
                self.dna.matches_ui.view_mode = mode;
                cx.notify();
            }
            AppMessage::SetChromosomesViewMode(mode) => {
                self.dna.chr_ui.view_mode = mode;
                // Auto-load SNP markers when switching to table mode for the first time.
                if mode == 1 && self.dna.chr_ui.rows.is_empty() && !self.dna.chr_ui.loading {
                    if self.dna.person_id.is_some() {
                        self.load_snp_markers(String::new(), 0, cx);
                    }
                }
                cx.notify();
            }
            AppMessage::SetAnalysisSubTab(sub) => {
                self.dna.analysis_ui.sub_tab = sub;
                // Auto-load ROH on first visit if DNA is loaded.
                if sub == 2 && !self.dna.analysis_ui.roh_loaded && !self.dna.analysis_ui.roh_loading
                {
                    if self.dna.person_id.is_some() {
                        self.load_roh(cx);
                    }
                }
                cx.notify();
            }
            AppMessage::LoadDnaForPerson(pid) => {
                self.load_dna_for_person(pid, cx);
            }
            AppMessage::SetDnaTab(tab) => {
                self.dna.tab = tab;
                // SNP markers are now loaded via SetChromosomesViewMode when user switches to
                // table mode inside the Chromosomes tab (tab 4). No auto-load here.
                // Auto-load trait DB on first visit to Tab 5.
                if tab == 5 && self.dna.trait_ui.rows.is_empty() && !self.dna.trait_ui.loading {
                    self.load_trait_db(String::new(), 0, cx);
                }
                // Auto-load SNP Library on first visit to Tab 8.
                if tab == 8 && self.dna.snp_lib_ui.rows.is_empty() && !self.dna.snp_lib_ui.loading {
                    self.load_snp_library(String::new(), String::new(), 0, cx);
                }
                // Auto-load research cases on first visit to Tab 9.
                if tab == 9 && !self.dna.cases_ui.loaded && !self.dna.cases_ui.loading {
                    if let Some(pid) = self.dna.person_id.clone() {
                        self.load_cases_for_person(pid, cx);
                    }
                }
                // Refresh haplogroup DB stats when visiting the Origins tab (tab 1).
                if tab == 1
                    && self.dna.haplo_ui.y_db_count == 0
                    && self.dna.haplo_ui.mt_db_count == 0
                {
                    self.refresh_haplo_db_stats(cx);
                }
                cx.notify();
            }
            AppMessage::ImportDnaSegments => {
                if let Err(e) = self.import_dna_segments(cx) {
                    self.set_error(format!("import DNA segments: {e:#}"));
                } else {
                    cx.notify();
                }
            }
            AppMessage::ImportDnaRawSnps => {
                if let Err(e) = self.import_dna_raw_snps(cx) {
                    self.set_error(format!("import raw SNPs: {e:#}"));
                    cx.notify();
                }
            }
            AppMessage::ToggleDnaPersonPicker => {
                self.dna.person_picker_open = !self.dna.person_picker_open;
                cx.notify();
            }
            AppMessage::ToggleDnaImportMenu => {
                self.dna.import_menu_open = !self.dna.import_menu_open;
                self.dna.tab_overflow_open = false;
                cx.notify();
            }
            AppMessage::ToggleDnaTabOverflow => {
                self.dna.tab_overflow_open = !self.dna.tab_overflow_open;
                self.dna.import_menu_open = false;
                self.dna.export_menu_open = false;
                cx.notify();
            }
            AppMessage::OpenDnaImportPicker(import_type) => {
                self.dna.import_menu_open = false;
                self.dna.import_pending_type = import_type;
                // If a person is already selected in the Explorer, use them directly
                // without showing the picker — the user already chose who they're working on.
                if let Some(pid) = self.explorer.selected_person_id.clone() {
                    if let Err(e) = self.run_pending_dna_import(pid, import_type, cx) {
                        self.set_error(format!("Error importando ADN: {e:#}"));
                    }
                    cx.notify();
                    return;
                }
                // No person selected — fall back to the picker
                self.dna.import_picker_open = true;
                self.dna.person_search.update(cx, |i, _| i.set_content(""));
                cx.notify();
            }
            AppMessage::DnaImportPickerSelectPerson(pid) => {
                self.dna.import_picker_open = false;
                self.dna.person_search.update(cx, |i, _| i.set_content(""));
                let pending = self.dna.import_pending_type;
                if let Err(e) = self.run_pending_dna_import(pid, pending, cx) {
                    self.set_error(format!("Error importando ADN: {e:#}"));
                }
                cx.notify();
            }
            AppMessage::LoadSnpMarkers { filter, page } => {
                self.load_snp_markers(filter, page, cx);
            }
            AppMessage::SetSnpPage(page) => {
                let filter = self.dna.chr_ui.filter.clone();
                self.load_snp_markers(filter, page, cx);
            }
            AppMessage::SelectChromosome(chr_opt) => match chr_opt {
                Some(chr) => {
                    self.load_chromosome_detail(chr, cx);
                }
                None => {
                    self.dna.chr_ui.selected_chr = None;
                    self.dna.chr_ui.chr_snps = Vec::new();
                    self.dna.chr_ui.selected_snp_idx = None;
                    cx.notify();
                }
            },
            AppMessage::SelectSnpRow(idx) => {
                self.dna.chr_ui.selected_snp_idx = idx;
                cx.notify();
            }
            AppMessage::LoadRoh => {
                self.load_roh(cx);
            }
            AppMessage::LoadTraitDb { filter, page } => {
                self.load_trait_db(filter, page, cx);
            }
            AppMessage::SetTraitDbPage(page) => {
                let filter = self.dna.trait_ui.filter.clone();
                self.load_trait_db(filter, page, cx);
            }
            AppMessage::SelectTraitRow(idx) => {
                self.dna.trait_ui.selected = idx;
                cx.notify();
            }
            AppMessage::OpenTraitForm(idx) => {
                self.open_trait_form(idx, cx);
            }
            AppMessage::CloseTraitForm => {
                self.dna.trait_ui.form_open = false;
                self.dna.trait_ui.form_error = None;
                cx.notify();
            }
            AppMessage::SaveTraitForm => {
                self.save_trait_form(cx);
            }
            AppMessage::DeleteTrait {
                rsid,
                category,
                trait_name,
                allele,
            } => {
                self.delete_trait(rsid, category, trait_name, allele, cx);
            }
            AppMessage::SetTraitFormCategory(cat) => {
                self.dna.trait_ui.form_category = cat;
                cx.notify();
            }
            AppMessage::SelectKinshipMatch(idx) => {
                self.dna.analysis_ui.kinship_selected = idx;
                cx.notify();
            }
            AppMessage::ComputeTriangulation => {
                if let Some(ref matches_resp) = self.dna.matches {
                    let groups =
                        familybook::dna::kinship::find_triangulation_groups(&matches_resp.items);
                    self.dna.analysis_ui.tri_groups = groups;
                    self.dna.analysis_ui.tri_computed = true;
                    self.dna.analysis_ui.kinship_show_tri = true;
                }
                cx.notify();
            }
            AppMessage::ToggleKinshipPanel => {
                self.dna.analysis_ui.kinship_show_tri = !self.dna.analysis_ui.kinship_show_tri;
                cx.notify();
            }
            AppMessage::ImportTraitsCsv => {
                self.import_traits_csv(cx);
            }
            AppMessage::DismissTraitImportResult => {
                self.dna.trait_ui.import_result = None;
                cx.notify();
            }
            AppMessage::LoadSnpGenomeStats => {
                self.load_snp_genome_stats(cx);
            }
            AppMessage::ComputeClusters => {
                if let Some(ref resp) = self.dna.matches {
                    let min_match = self.dna.analysis_ui.cluster_min_match_cm;
                    let min_seg = self.dna.analysis_ui.cluster_min_seg_cm;
                    let (clusters, _stats) = familybook::dna::clustering::compute_clusters(
                        &resp.items,
                        min_match,
                        min_seg,
                    );
                    self.dna.analysis_ui.clusters = clusters;
                    self.dna.analysis_ui.clusters_computed = true;
                    self.dna.analysis_ui.cluster_selected = None;
                }
                cx.notify();
            }
            AppMessage::SelectCluster(idx) => {
                self.dna.analysis_ui.cluster_selected = idx;
                cx.notify();
            }
            AppMessage::ToggleClusterSingletons => {
                self.dna.analysis_ui.cluster_show_singletons =
                    !self.dna.analysis_ui.cluster_show_singletons;
                cx.notify();
            }
            AppMessage::BeginRenameCluster(cid) => {
                // Pre-fill input with existing label or empty string.
                let current = self
                    .dna
                    .analysis_ui
                    .clusters
                    .iter()
                    .find(|c| c.cluster_id == cid)
                    .and_then(|c| c.user_label.clone())
                    .unwrap_or_default();
                self.dna
                    .analysis_ui
                    .cluster_rename_input
                    .update(cx, |input, _cx| {
                        input.set_content(current);
                    });
                self.dna.analysis_ui.cluster_renaming = Some(cid);
                cx.notify();
            }
            AppMessage::ConfirmRenameCluster(cid) => {
                let label = self
                    .dna
                    .analysis_ui
                    .cluster_rename_input
                    .read(cx)
                    .content()
                    .trim()
                    .to_string();
                if let Some(cluster) = self
                    .dna
                    .analysis_ui
                    .clusters
                    .iter_mut()
                    .find(|c| c.cluster_id == cid)
                {
                    cluster.user_label = if label.is_empty() { None } else { Some(label) };
                }
                self.dna.analysis_ui.cluster_renaming = None;
                cx.notify();
            }
            AppMessage::CancelRenameCluster => {
                self.dna.analysis_ui.cluster_renaming = None;
                cx.notify();
            }
            AppMessage::SetClusterBranch { cluster_id, branch } => {
                if let Some(cluster) = self
                    .dna
                    .analysis_ui
                    .clusters
                    .iter_mut()
                    .find(|c| c.cluster_id == cluster_id)
                {
                    cluster.branch = if branch.is_empty() {
                        None
                    } else {
                        Some(branch)
                    };
                }
                cx.notify();
            }
            AppMessage::ToggleMatchExcluded(match_name) => {
                if !self.dna.analysis_ui.cluster_excluded.remove(&match_name) {
                    self.dna.analysis_ui.cluster_excluded.insert(match_name);
                }
                cx.notify();
            }
            // ── Tree-link (Fase 2) ───────────────────────────────────────────
            AppMessage::SuggestMatchLinks { match_name } => {
                self.suggest_match_links(match_name, cx);
            }
            AppMessage::AcceptMatchLink {
                match_name,
                candidate_person_id,
            } => {
                self.accept_match_link(match_name, candidate_person_id, cx);
            }
            AppMessage::RejectMatchLink {
                match_name,
                candidate_person_id,
            } => {
                self.reject_match_link(match_name, candidate_person_id, cx);
            }
            AppMessage::DeferMatchLink { match_name } => {
                self.defer_match_links(match_name, cx);
            }
            AppMessage::MatchLinksLoaded {
                match_name,
                candidates,
                status_map,
            } => {
                // Only apply if the match is still selected.
                if self.dna.matches_ui.selected.as_deref() == Some(&match_name) {
                    self.dna.matches_ui.link_candidates = candidates;
                }
                self.dna.matches_ui.link_status_map = status_map;
                self.dna.matches_ui.link_loading = false;
                cx.notify();
            }
            // ── X-DNA filter (Fase 8) ────────────────────────────────────────
            AppMessage::ToggleXDnaFilter => {
                self.dna.matches_ui.x_dna_filter = !self.dna.matches_ui.x_dna_filter;
                self.dna.matches_ui.page = 0;
                cx.notify();
            }
            // ── Kit Comparator (Fase 13) ─────────────────────────────────────
            AppMessage::AddCompareKit { person_id, name } => {
                if self.dna.compare_ui.kits.len() < 6
                    && !self.dna.compare_ui.kits.contains(&person_id)
                {
                    self.dna.compare_ui.kits.push(person_id);
                    self.dna.compare_ui.kit_names.push(name);
                    self.dna.compare_ui.picker_open = false;
                    self.dna
                        .compare_ui
                        .picker_query
                        .update(cx, |i, _| i.clear());
                    self.reload_compare_segments(cx);
                } else {
                    cx.notify();
                }
            }
            AppMessage::RemoveCompareKit(idx) => {
                if idx < self.dna.compare_ui.kits.len() {
                    self.dna.compare_ui.kits.remove(idx);
                    self.dna.compare_ui.kit_names.remove(idx);
                    self.reload_compare_segments(cx);
                } else {
                    cx.notify();
                }
            }
            AppMessage::SetCompareChrFilter(chr) => {
                self.dna.compare_ui.chr_filter = chr;
                cx.notify();
            }
            AppMessage::CompareKitsLoaded(segs) => {
                self.dna.compare_ui.segments = segs;
                self.dna.compare_ui.loading = false;
                cx.notify();
            }
            // ── Match prioritizer (Fase 3) ───────────────────────────────────
            AppMessage::ToggleMatchWorkQueue => {
                self.dna.matches_ui.work_queue_mode = !self.dna.matches_ui.work_queue_mode;
                // Auto-trigger recalculation when entering queue mode for the first time.
                if self.dna.matches_ui.work_queue_mode
                    && self.dna.matches_ui.priority_scores.is_empty()
                    && !self.dna.matches_ui.priorities_loading
                {
                    if let Some(pid) = self.dna.person_id.clone() {
                        self.recalculate_match_priorities(pid, cx);
                        return;
                    }
                }
                cx.notify();
            }
            AppMessage::RecalculateMatchPriorities { person_id } => {
                self.recalculate_match_priorities(person_id, cx);
            }
            AppMessage::MatchPrioritiesLoaded {
                person_id,
                scores,
                reasons,
                analyzed,
            } => {
                if self.dna.person_id.as_deref() == Some(&person_id) {
                    self.dna.matches_ui.priority_scores = scores;
                    self.dna.matches_ui.priority_reasons = reasons;
                    self.dna.matches_ui.analyzed_set = analyzed;
                }
                self.dna.matches_ui.priorities_loading = false;
                cx.notify();
            }
            AppMessage::ToggleMatchAnalyzed {
                person_id,
                match_name,
            } => {
                self.toggle_match_analyzed(person_id, match_name, cx);
            }

            AppMessage::SelectBrowserChromosome(chr) => {
                self.dna.chr_ui.browser_chr = chr;
                cx.notify();
            }
            AppMessage::DownloadSnpAnnotations => {
                self.start_snp_annotation_download(cx);
            }
            AppMessage::SnpAnnotationProgress(done, total) => {
                self.dna.chr_ui.annot_progress = Some((done, total));
                cx.notify();
            }
            AppMessage::DismissSnpAnnotResult => {
                self.dna.chr_ui.annot_result = None;
                self.dna.chr_ui.annot_progress = None;
                cx.notify();
            }
            AppMessage::LoadSnpLibrary {
                filter,
                category,
                page,
            } => {
                self.load_snp_library(filter, category, page, cx);
            }
            AppMessage::SetSnpLibPage(page) => {
                let filter = self.dna.snp_lib_ui.filter.clone();
                let category = self.dna.snp_lib_ui.category.clone();
                self.load_snp_library(filter, category, page, cx);
            }
            AppMessage::SetSnpLibCategory(cat) => {
                let filter = self.dna.snp_lib_ui.filter.clone();
                self.dna.snp_lib_ui.category = cat.clone();
                self.dna.snp_lib_ui.page = 0;
                self.dna.snp_lib_ui.selected = None;
                self.load_snp_library(filter, cat, 0, cx);
            }
            AppMessage::SelectSnpLibEntry(idx) => {
                self.dna.snp_lib_ui.selected = idx;
                cx.notify();
            }
            AppMessage::FetchSnpediaPage(rsid) => {
                self.fetch_snpedia_page(rsid, cx);
            }
            AppMessage::SnpediaPageResult { .. } => {
                // State already patched in book_dna_ops; notify is enough.
                cx.notify();
            }
            AppMessage::ExportDnaCsv => {
                self.export_dna_csv(cx);
            }
            AppMessage::ExportDnaMatchesCsv => {
                self.export_dna_matches_csv(cx);
            }
            AppMessage::ExportDnaSegmentsCsv => {
                self.export_dna_segments_csv(cx);
            }
            AppMessage::ExportDnaTraitsCsv => {
                self.export_dna_traits_csv(cx);
            }
            AppMessage::ExportDnaEthnicityCsv => {
                self.export_dna_ethnicity_csv(cx);
            }
            AppMessage::ToggleDnaExportMenu => {
                self.dna.export_menu_open = !self.dna.export_menu_open;
                self.dna.import_menu_open = false; // close the other menu
                cx.notify();
            }
            AppMessage::DnaExportDone(_msg) => {
                // export_result already set in book_dna_ops; just notify.
                cx.notify();
            }

            // ─── Research cases (Fase 4) ──────────────────────────────────────────
            AppMessage::LoadCases { person_id } => {
                self.load_cases_for_person(person_id, cx);
            }
            AppMessage::CasesLoaded { person_id, cases } => {
                if self.dna.person_id.as_deref() == Some(&person_id) {
                    self.dna.cases_ui.cases = cases;
                    self.dna.cases_ui.loading = false;
                    self.dna.cases_ui.loaded = true;
                    // Reload matches for the selected case, if any.
                    if let Some(idx) = self.dna.cases_ui.selected {
                        if let Some(c) = self.dna.cases_ui.cases.get(idx) {
                            let cid = c.id;
                            self.load_case_matches(cid, cx);
                        }
                    }
                    cx.notify();
                }
            }
            AppMessage::NewCase {
                person_id,
                title,
                objective,
            } => {
                self.create_case(person_id, title, objective, cx);
            }
            AppMessage::CaseCreated { case } => {
                // Prepend the new case and select it.
                self.dna.cases_ui.cases.insert(0, case.clone());
                self.dna.cases_ui.selected = Some(0);
                self.dna.cases_ui.form_open = false;
                self.dna.cases_ui.form_error = None;
                self.load_case_matches(case.id, cx);
                self.mark_project_dirty();
                cx.notify();
            }
            AppMessage::SetCaseStatus { case_id, status } => {
                self.set_case_status_async(case_id, status, cx);
            }
            AppMessage::SelectCase { index } => {
                self.dna.cases_ui.selected = index;
                self.dna.cases_ui.case_matches.clear();
                self.dna.cases_ui.history.clear();
                if let Some(idx) = index {
                    if let Some(c) = self.dna.cases_ui.cases.get(idx) {
                        let cid = c.id;
                        self.load_case_matches(cid, cx);
                        self.handle_message(DnaMsg::LoadCaseHistory { case_id: cid }, cx);
                    }
                }
                cx.notify();
            }
            AppMessage::AddMatchToCase {
                case_id,
                match_name,
            } => {
                self.add_match_to_case_async(case_id, match_name, cx);
            }
            AppMessage::RemoveMatchFromCase {
                case_id,
                match_name,
            } => {
                self.remove_match_from_case_async(case_id, match_name, cx);
            }
            AppMessage::CaseMatchesLoaded { case_id, matches } => {
                // Only apply if the loaded case is still the selected one.
                let current_id = self
                    .dna
                    .cases_ui
                    .selected
                    .and_then(|i| self.dna.cases_ui.cases.get(i))
                    .map(|c| c.id);
                if current_id == Some(case_id) {
                    self.dna.cases_ui.case_matches = matches;
                    cx.notify();
                }
            }
            AppMessage::ToggleCaseForm => {
                self.dna.cases_ui.form_open = !self.dna.cases_ui.form_open;
                self.dna.cases_ui.form_error = None;
                cx.notify();
            }

            // ─── Case History (Fase 14) ───────────────────────────────────────────
            AppMessage::LoadCaseHistory { case_id } => {
                self.load_case_history(case_id, cx);
            }
            AppMessage::CaseHistoryLoaded { case_id, events } => {
                let current_id = self
                    .dna
                    .cases_ui
                    .selected
                    .and_then(|i| self.dna.cases_ui.cases.get(i))
                    .map(|c| c.id);
                if current_id == Some(case_id) {
                    self.dna.cases_ui.history = events;
                    self.dna.cases_ui.history_loading = false;
                    cx.notify();
                }
            }
            AppMessage::AddCaseNote { case_id, text } => {
                self.add_case_note_async(case_id, text, cx);
            }

            // ─── Conflict detector (Fase 5) ──────────────────────────────────────
            AppMessage::RunConflictDetection { person_id } => {
                self.run_conflict_detection(person_id, cx);
            }
            AppMessage::ConflictsLoaded {
                person_id,
                conflicts,
            } => {
                if self.dna.person_id.as_deref() == Some(&person_id) {
                    self.dna.conflicts_ui.conflicts = conflicts;
                    self.dna.conflicts_ui.loading = false;
                    self.dna.conflicts_ui.loaded = true;
                    cx.notify();
                }
            }
            AppMessage::SetConflictStatus {
                conflict_id,
                status,
            } => {
                self.set_conflict_status(conflict_id, status, cx);
            }

            // ─── MRCA Hypotheses (Fase 6) ─────────────────────────────────────────
            AppMessage::GenerateMrcaHypotheses { case_id, person_id } => {
                self.generate_mrca_hypotheses(case_id, person_id, cx);
            }
            AppMessage::MrcaHypothesesLoaded {
                case_id,
                hypotheses,
            } => {
                // Accept result only if it matches the active case.
                let active_case_id = self
                    .dna
                    .cases_ui
                    .selected
                    .and_then(|i| self.dna.cases_ui.cases.get(i))
                    .map(|c| c.id);
                if active_case_id == Some(case_id) || self.dna.hypotheses_ui.loading {
                    self.dna.hypotheses_ui.hypotheses = hypotheses;
                    self.dna.hypotheses_ui.loading = false;
                    self.dna.hypotheses_ui.loaded = true;
                    self.dna.hypotheses_ui.selected = None;
                    self.dna.hypotheses_ui.compare_with = None;
                    cx.notify();
                }
            }
            AppMessage::SetHypothesisStatus {
                hypothesis_id,
                status,
            } => {
                self.set_hypothesis_status(hypothesis_id, status, cx);
            }
            AppMessage::SelectHypothesis { index } => {
                self.dna.hypotheses_ui.selected = index;
                // Clear compare if deselecting primary.
                if index.is_none() {
                    self.dna.hypotheses_ui.compare_with = None;
                }
                cx.notify();
            }
            AppMessage::SetCompareHypothesis { index } => {
                self.dna.hypotheses_ui.compare_with = index;
                cx.notify();
            }
            AppMessage::SetHypothesesFilter { filter } => {
                self.dna.hypotheses_ui.filter = filter;
                self.dna.hypotheses_ui.selected = None;
                self.dna.hypotheses_ui.compare_with = None;
                cx.notify();
            }

            // ─── Haplogroup determination ─────────────────────────────────────────
            AppMessage::ImportHaplogroupDb(haplo_type) => {
                self.import_haplo_db(haplo_type, cx);
            }
            AppMessage::HaplogroupDbImported(msg) => {
                self.dna.haplo_ui.db_loading = false;
                self.dna.haplo_ui.db_result = Some(msg);
                self.mark_project_dirty();
                // Refresh DB counts so UI shows the new size.
                self.refresh_haplo_db_stats(cx);
                cx.notify();
            }
            AppMessage::ComputeHaplogroups => {
                self.compute_haplogroups(cx);
            }
            AppMessage::HaplogroupsComputed(result) => {
                self.dna.haplo_ui.computing = false;
                match result {
                    Ok(msg) => self.dna.haplo_ui.compute_result = Some(msg),
                    Err(err) => self.dna.haplo_ui.compute_result = Some(format!("Error: {err}")),
                }
                cx.notify();
            }
            AppMessage::DismissHaplogroupResult => {
                self.dna.haplo_ui.compute_result = None;
                self.dna.haplo_ui.db_result = None;
                cx.notify();
            }

            // ─── Dedupe ──────────────────────────────────────────────────────────
            AppMessage::MergeDuplicates { keep_id, drop_id } => {
                self.do_merge_duplicates(keep_id, drop_id, cx);
            }
            AppMessage::SkipDuplicate { keep_id, drop_id } => {
                self.ignore_dedupe_pair(keep_id, drop_id, cx);
            }
            AppMessage::SetDedupePage(page) => {
                self.dedupe_page = page;
                cx.notify();
            }
            AppMessage::ReloadDedupe => {
                self.dedupe_loaded = false;
                self.load_dedupe_if_needed(cx);
            }

            _ => {}
        }
    }
}
