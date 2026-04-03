use gpui::Context;

use super::GpuiRoot;
use super::messages::AppMessage;

impl GpuiRoot {
    pub(crate) fn handle_message(&mut self, msg: AppMessage, cx: &mut Context<Self>) {
        match msg {
            // ─── Navigation ────────────────────────────────────────────────────
            AppMessage::NavigateTo(view) => {
                self.active_view = view;
                cx.notify();
            }

            // ─── Person / Explorer ─────────────────────────────────────────────
            AppMessage::SelectPerson(pid) => {
                self.select_person_from_list(pid, cx);
            }
            AppMessage::NavigateToPerson(pid) => {
                self.load_person_detail_for_id(pid, cx);
            }
            AppMessage::NavigateBack => {
                self.navigate_back(cx);
            }
            AppMessage::RefreshPersonDetail => {
                if let Some(pid) = self
                    .explorer.person_detail
                    .as_ref()
                    .map(|d| d.person.person_id.clone())
                {
                    self.load_person_detail_internal(pid, cx);
                }
            }
            AppMessage::BeginPersonEdit => {
                self.begin_person_edit(cx);
            }
            AppMessage::CancelPersonEdit => {
                self.cancel_person_edit(cx);
            }
            AppMessage::SavePersonEdit => {
                self.save_person_edits(cx);
            }
            AppMessage::ConfirmDeletePerson(pid) => {
                self.explorer.person_delete_confirm = Some(pid);
                cx.notify();
            }
            AppMessage::DismissDeletePersonConfirm => {
                self.explorer.person_delete_confirm = None;
                cx.notify();
            }
            AppMessage::DeletePerson(_pid) => {
                self.do_delete_person(cx);
            }

            // ─── Relationship management ────────────────────────────────────────
            // NOTE: OpenRelLinkMode was removed from AppMessage because
            // open_rel_link_mode requires a &mut Window arg that is not available
            // here. Call this.open_rel_link_mode(...) directly from view listeners.
            AppMessage::CloseRelLinkMode => {
                self.rel_link.mode = None;
                self.rel_link.input.update(cx, |i, _| i.clear());
                cx.notify();
            }
            AppMessage::DoLinkExistingPerson(related_pid) => {
                self.do_link_existing_person(related_pid, cx);
            }
            AppMessage::ConfirmDeleteRel {
                person_id,
                relation_type,
                related_person_id,
            } => {
                self.explorer.rel_delete_confirm = Some((person_id, relation_type, related_person_id));
                cx.notify();
            }
            AppMessage::DismissDeleteRelConfirm => {
                self.explorer.rel_delete_confirm = None;
                cx.notify();
            }
            AppMessage::DeleteRel { .. } => {
                self.do_delete_relationship(cx);
            }

            // ─── Person form (modal) ─────────────────────────────────────────────
            AppMessage::OpenPersonForm(context) => {
                self.open_person_form(context, cx);
            }
            AppMessage::ClosePersonForm => {
                self.close_person_form(cx);
            }
            AppMessage::SubmitPersonForm => {
                self.person_form_save(cx);
            }

            // ─── People list / search ────────────────────────────────────────────
            AppMessage::SetPeopleFilter(filter) => {
                self.explorer.people_last_filter = filter;
                self.explorer.people_page = 0;
                cx.notify();
            }
            AppMessage::SetPeoplePage(page) => {
                self.explorer.people_page = page;
                cx.notify();
            }

            // ─── Tree ────────────────────────────────────────────────────────────
            AppMessage::LoadTreeForRoot(root_id) => {
                self.load_tree_for_root_async(root_id, false, cx);
            }
            AppMessage::ReloadTree => {
                let root = self.explorer.root_person_id.clone();
                self.load_tree_for_root_async(root, false, cx);
            }
            AppMessage::ExpandSiblings(pid) => {
                self.toggle_siblings_for_node(pid, cx);
            }
            AppMessage::CollapseSiblings(pid) => {
                self.tree.expanded_siblings.remove(&pid);
                cx.notify();
            }
            AppMessage::ToggleAncestors(pid) => {
                self.expand_parents_from(pid, cx);
            }
            AppMessage::ToggleChildren(pid) => {
                self.expand_children_from(pid, cx);
            }
            AppMessage::SetActiveSpouse(spouse_id) => {
                self.set_active_spouse(spouse_id, cx);
            }
            AppMessage::ToggleSpouseMenu => {
                self.tree.spouse_menu_open = !self.tree.spouse_menu_open;
                cx.notify();
            }
            AppMessage::OpenNodeAddMenu(pid) => {
                self.tree.node_add_menu_open = Some(pid);
                cx.notify();
            }
            AppMessage::CloseNodeAddMenu => {
                self.tree.node_add_menu_open = None;
                cx.notify();
            }
            AppMessage::SetPedigreeDepth(depth) => {
                self.tree.pedigree_depth = depth;
                cx.notify();
            }
            AppMessage::SetHandTool(enabled) => {
                self.tree.hand_tool_enabled = enabled;
                cx.notify();
            }
            AppMessage::ExportTreeSvg => {
                if let Err(e) = self.export_svg() {
                    self.set_error(format!("export SVG: {e:#}"));
                    cx.notify();
                }
            }
            AppMessage::ExportTreePdf => {
                if let Err(e) = self.export_pdf() {
                    self.set_error(format!("export PDF: {e:#}"));
                    cx.notify();
                }
            }
            AppMessage::PrintTree => {
                if let Err(e) = self.print_tree() {
                    self.set_error(format!("print tree: {e:#}"));
                    cx.notify();
                }
            }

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

            // ─── Backup / Data ───────────────────────────────────────────────────
            AppMessage::BackupSqlite => {
                if let Err(e) = self.backup_db_sqlite() {
                    self.set_error(format!("backup SQLite: {e:#}"));
                    cx.notify();
                }
            }
            AppMessage::BackupZip => {
                if let Err(e) = self.backup_full_zip() {
                    self.set_error(format!("backup ZIP: {e:#}"));
                    cx.notify();
                }
            }
            AppMessage::BackupFull7z => {
                if let Err(e) = self.backup_full_7z() {
                    self.set_error(format!("backup 7z: {e:#}"));
                    cx.notify();
                }
            }
            AppMessage::ExportGedcom => {
                if let Err(e) = self.export_gedcom() {
                    self.set_error(format!("export GEDCOM: {e:#}"));
                    cx.notify();
                }
            }
            AppMessage::ExportFbook => {
                self.export_fbook(cx);
            }
            AppMessage::ImportBackup => {
                if let Err(e) = self.import_backup() {
                    self.set_error(format!("import backup: {e:#}"));
                    cx.notify();
                }
            }
            AppMessage::ImportFbook => {
                if let Err(e) = self.import_fbook(cx) {
                    self.set_error(format!("import .fbook: {e:#}"));
                }
                cx.notify();
            }
            AppMessage::ImportGedcom => {
                self.import_gedcom_file(cx);
            }
            AppMessage::RestoreAutoBackup(path) => {
                self.auto_backup_restore_confirm = Some(path);
                cx.notify();
            }
            AppMessage::ConfirmAutoBackupRestore => {
                if let Some(path) = self.auto_backup_restore_confirm.take() {
                    if let Err(e) = self.restore_auto_backup(path) {
                        self.set_error(format!("restore backup: {e:#}"));
                    }
                    cx.notify();
                }
            }
            AppMessage::DismissAutoBackupRestore => {
                self.auto_backup_restore_confirm = None;
                cx.notify();
            }

            // ─── DNA ─────────────────────────────────────────────────────────────
            AppMessage::SetMatchesFilter(f) => {
                self.dna.matches_filter   = f;
                self.dna.matches_page     = 0;
                self.dna.matches_selected = None;
                cx.notify();
            }
            AppMessage::SetMatchesSort(col) => {
                if self.dna.matches_sort_col == col {
                    self.dna.matches_sort_asc = !self.dna.matches_sort_asc;
                } else {
                    self.dna.matches_sort_col = col;
                    // cM defaults descending; everything else ascending
                    self.dna.matches_sort_asc = col != 0;
                }
                self.dna.matches_page     = 0;
                self.dna.matches_selected = None;
                cx.notify();
            }
            AppMessage::SetMatchesPage(p) => {
                self.dna.matches_page = p;
                cx.notify();
            }
            AppMessage::SelectMatch(name) => {
                self.dna.matches_selected = name;
                cx.notify();
            }
            AppMessage::LoadDnaForPerson(pid) => {
                self.load_dna_for_person(pid, cx);
            }
            AppMessage::SetDnaTab(tab) => {
                self.dna.tab = tab;
                // Auto-load SNP markers when entering the Markers tab for the first time.
                if tab == 6 && self.dna.snp_rows.is_empty() && !self.dna.snp_loading {
                    if self.dna.person_id.is_some() {
                        self.load_snp_markers(String::new(), 0, cx);
                    }
                }
                // Auto-load trait DB on first visit to Tab 7.
                if tab == 7 && self.dna.trait_db_rows.is_empty() && !self.dna.trait_db_loading {
                    self.load_trait_db(String::new(), 0, cx);
                }
                cx.notify();
            }
            AppMessage::ImportDnaSegments => {
                if let Err(e) = self.import_dna_segments(cx) {
                    self.set_error(format!("import DNA segments: {e:#}"));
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
            AppMessage::LoadSnpMarkers { filter, page } => {
                self.load_snp_markers(filter, page, cx);
            }
            AppMessage::SetSnpPage(page) => {
                let filter = self.dna.snp_filter.clone();
                self.load_snp_markers(filter, page, cx);
            }
            AppMessage::SelectChromosome(chr_opt) => {
                match chr_opt {
                    Some(chr) => {
                        self.load_chromosome_detail(chr, cx);
                    }
                    None => {
                        self.dna.selected_chromosome = None;
                        self.dna.chr_snps = Vec::new();
                        self.dna.selected_snp_idx = None;
                        cx.notify();
                    }
                }
            }
            AppMessage::SelectSnpRow(idx) => {
                self.dna.selected_snp_idx = idx;
                cx.notify();
            }
            AppMessage::LoadRoh => {
                self.load_roh(cx);
            }
            AppMessage::LoadTraitDb { filter, page } => {
                self.load_trait_db(filter, page, cx);
            }
            AppMessage::SetTraitDbPage(page) => {
                let filter = self.dna.trait_db_filter.clone();
                self.load_trait_db(filter, page, cx);
            }
            AppMessage::SelectTraitRow(idx) => {
                self.dna.trait_db_selected = idx;
                cx.notify();
            }
            AppMessage::OpenTraitForm(idx) => {
                self.open_trait_form(idx, cx);
            }
            AppMessage::CloseTraitForm => {
                self.dna.trait_form_open = false;
                self.dna.trait_form_error = None;
                cx.notify();
            }
            AppMessage::SaveTraitForm => {
                self.save_trait_form(cx);
            }
            AppMessage::DeleteTrait { rsid, category, trait_name, allele } => {
                self.delete_trait(rsid, category, trait_name, allele, cx);
            }
            AppMessage::SetTraitFormCategory(cat) => {
                self.dna.trait_form_category = cat;
                cx.notify();
            }
            AppMessage::SelectKinshipMatch(idx) => {
                self.dna.kinship_selected = idx;
                cx.notify();
            }
            AppMessage::ComputeTriangulation => {
                if let Some(ref matches_resp) = self.dna.matches {
                    let groups = familybook::dna::kinship::find_triangulation_groups(
                        &matches_resp.items,
                    );
                    self.dna.tri_groups   = groups;
                    self.dna.tri_computed = true;
                    self.dna.kinship_show_tri = true;
                }
                cx.notify();
            }
            AppMessage::ToggleKinshipPanel => {
                self.dna.kinship_show_tri = !self.dna.kinship_show_tri;
                cx.notify();
            }
            AppMessage::ImportTraitsCsv => {
                self.import_traits_csv(cx);
            }
            AppMessage::DismissTraitImportResult => {
                self.dna.trait_import_result = None;
                cx.notify();
            }
            AppMessage::LoadSnpGenomeStats => {
                self.load_snp_genome_stats(cx);
            }
            AppMessage::ComputeClusters => {
                if let Some(ref resp) = self.dna.matches {
                    let min_match = self.dna.cluster_min_match_cm;
                    let min_seg   = self.dna.cluster_min_seg_cm;
                    let (clusters, _stats) =
                        familybook::dna::clustering::compute_clusters(&resp.items, min_match, min_seg);
                    self.dna.clusters          = clusters;
                    self.dna.clusters_computed = true;
                    self.dna.cluster_selected  = None;
                }
                cx.notify();
            }
            AppMessage::SelectCluster(idx) => {
                self.dna.cluster_selected = idx;
                cx.notify();
            }
            AppMessage::ToggleClusterSingletons => {
                self.dna.cluster_show_singletons = !self.dna.cluster_show_singletons;
                cx.notify();
            }
            AppMessage::SelectBrowserChromosome(chr) => {
                self.dna.browser_selected_chr = chr;
                cx.notify();
            }
            AppMessage::DownloadSnpAnnotations => {
                self.start_snp_annotation_download(cx);
            }
            AppMessage::SnpAnnotationProgress(done, total) => {
                self.dna.snp_annot_progress = Some((done, total));
                cx.notify();
            }
            AppMessage::DismissSnpAnnotResult => {
                self.dna.snp_annot_result   = None;
                self.dna.snp_annot_progress = None;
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

            // ─── Sync / FamilySearch ──────────────────────────────────────────────
            AppMessage::StartSync => {
                if let Err(e) = self.start_sync_worker(crate::gui::FsWorkerMode::Sync, cx) {
                    self.set_error(format!("start sync: {e:#}"));
                    cx.notify();
                }
            }
            AppMessage::CancelSync => {
                self.request_stop_sync_worker();
            }
            AppMessage::StartTreeImport => {
                if let Err(e) = self.start_sync_worker(crate::gui::FsWorkerMode::ImportTree, cx) {
                    self.set_error(format!("start tree import: {e:#}"));
                    cx.notify();
                }
            }
            AppMessage::StartStubSync => {
                if let Err(e) = self.start_sync_worker(crate::gui::FsWorkerMode::StubSync, cx) {
                    self.set_error(format!("start stub sync: {e:#}"));
                    cx.notify();
                }
            }
            AppMessage::SyncSinglePerson(pid) => {
                self.sync_single_person(pid, cx);
            }
            AppMessage::ReloadSyncView => {
                self.sync.loaded = false;
                self.load_sync_if_needed(cx);
            }

            // ─── FamilySearch auth / settings ─────────────────────────────────────
            AppMessage::FsStartAuth => {
                if let Err(e) = self.start_fs_auth(cx) {
                    self.set_error(format!("start FS auth: {e:#}"));
                    cx.notify();
                }
            }
            AppMessage::FsCancelAuth => {
                self.cancel_fs_auth(cx);
            }
            AppMessage::FsSubmitCallback => {
                if let Err(e) = self.complete_fs_auth_from_callback(cx) {
                    self.set_error(format!("FS callback: {e:#}"));
                    cx.notify();
                }
            }
            AppMessage::FsLogout => {
                if let Err(e) = self.disconnect_familysearch(cx) {
                    self.set_error(format!("FS logout: {e:#}"));
                    cx.notify();
                }
            }
            AppMessage::FsSaveConfig => {
                if let Err(e) = self.save_fs_settings(cx) {
                    self.set_error(format!("save FS config: {e:#}"));
                    cx.notify();
                }
            }
            AppMessage::SaveSettingsRootPerson => {
                self.apply_root_from_settings(cx);
            }

            // ─── Connections view ──────────────────────────────────────────────────
            AppMessage::FindConnection => {
                self.find_connection(cx);
            }
            AppMessage::SetConnectionHubMode(hub_mode) => {
                self.conn.hub_mode = hub_mode;
                cx.notify();
            }
            AppMessage::FindHubConnections => {
                self.find_hub_connections(cx);
            }
            AppMessage::AddHubPerson(pid) => {
                if !self.conn.hub_people.contains(&pid) {
                    self.conn.hub_people.push(pid);
                    cx.notify();
                }
            }
            AppMessage::RemoveHubPerson(pid) => {
                self.conn.hub_people.retain(|p| p != &pid);
                cx.notify();
            }

            // ─── Status / Info ─────────────────────────────────────────────────────
            AppMessage::ReloadDbStatus => {
                self.db_status = None;
                self.db_status_loading = false;
                self.load_db_status_if_needed(cx);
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
            AppMessage::DismissNotice => {
                self.notice = None;
                cx.notify();
            }
        }
    }
}
