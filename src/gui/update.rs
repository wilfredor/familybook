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
            // ─── Navigation ────────────────────────────────────────────────────
            AppMessage::Ui(UiMsg::NavigateTo(view)) | AppMessage::NavigateTo(view) => {
                if !self.workspace_active {
                    return;
                }
                self.active_view = view;
                if view == View::Map && !self.map_people_loaded {
                    self.load_map_people_async(cx);
                }
                if view == View::Anniversaries && !self.anniversaries_loaded {
                    self.handle_message(HistoricalMsg::LoadAnniversaries, cx);
                }
                cx.notify();
            }

            // ─── Person / Explorer ─────────────────────────────────────────────
            AppMessage::Explorer(ExplorerMsg::SelectPerson(pid))
            | AppMessage::SelectPerson(pid) => {
                self.select_person_from_list(pid, cx);
            }
            AppMessage::Explorer(ExplorerMsg::NavigateToPerson(pid))
            | AppMessage::NavigateToPerson(pid) => {
                self.load_person_detail_for_id(pid, cx);
            }
            AppMessage::Explorer(ExplorerMsg::NavigateBack) | AppMessage::NavigateBack => {
                self.navigate_back(cx);
            }
            AppMessage::RefreshPersonDetail => {
                if let Some(pid) = self
                    .explorer
                    .person_detail
                    .as_ref()
                    .map(|d| d.person.person_id.clone())
                {
                    self.load_person_detail_internal(pid, cx);
                }
            }
            AppMessage::Explorer(ExplorerMsg::BeginPersonEdit) | AppMessage::BeginPersonEdit => {
                self.begin_person_edit(cx);
            }
            AppMessage::Explorer(ExplorerMsg::CancelPersonEdit) | AppMessage::CancelPersonEdit => {
                self.cancel_person_edit(cx);
            }
            AppMessage::Explorer(ExplorerMsg::SavePersonEdit) | AppMessage::SavePersonEdit => {
                self.save_person_edits(cx);
            }
            AppMessage::Explorer(ExplorerMsg::ConfirmDeletePerson(pid))
            | AppMessage::ConfirmDeletePerson(pid) => {
                self.explorer.person_delete_confirm = Some(pid);
                cx.notify();
            }
            AppMessage::Explorer(ExplorerMsg::DismissDeletePersonConfirm)
            | AppMessage::DismissDeletePersonConfirm => {
                self.explorer.person_delete_confirm = None;
                cx.notify();
            }
            AppMessage::Explorer(ExplorerMsg::DeletePerson(_pid))
            | AppMessage::DeletePerson(_pid) => {
                self.do_delete_person(cx);
            }

            // ─── Relationship management ────────────────────────────────────────
            // NOTE: OpenRelLinkMode was removed from AppMessage because
            // open_rel_link_mode requires a &mut Window arg that is not available
            // here. Call this.open_rel_link_mode(...) directly from view listeners.
            AppMessage::Explorer(ExplorerMsg::CloseRelLinkMode) | AppMessage::CloseRelLinkMode => {
                self.rel_link.mode = None;
                self.rel_link.input.update(cx, |i, _| i.clear());
                cx.notify();
            }
            AppMessage::Explorer(ExplorerMsg::DoLinkExistingPerson(related_pid))
            | AppMessage::DoLinkExistingPerson(related_pid) => {
                self.do_link_existing_person(related_pid, cx);
            }
            AppMessage::ToggleHistoricalEvent(key) => {
                if self.explorer.expanded_historical_events.contains(&key) {
                    self.explorer.expanded_historical_events.remove(&key);
                } else {
                    self.explorer.expanded_historical_events.insert(key);
                }
                cx.notify();
            }
            AppMessage::HoverRelative(pid) => {
                self.explorer.hovered_relative = pid;
                cx.notify();
            }
            AppMessage::Explorer(ExplorerMsg::ConfirmDeleteRel {
                person_id,
                relation_type,
                related_person_id,
            })
            | AppMessage::ConfirmDeleteRel {
                person_id,
                relation_type,
                related_person_id,
            } => {
                self.explorer.rel_delete_confirm =
                    Some((person_id, relation_type, related_person_id));
                cx.notify();
            }
            AppMessage::Explorer(ExplorerMsg::DismissDeleteRelConfirm)
            | AppMessage::DismissDeleteRelConfirm => {
                self.explorer.rel_delete_confirm = None;
                cx.notify();
            }
            AppMessage::Explorer(ExplorerMsg::DeleteRel {
                person_id,
                relation_type,
                related_person_id,
            })
            | AppMessage::DeleteRel {
                person_id,
                relation_type,
                related_person_id,
            } => {
                let _ = (person_id, relation_type, related_person_id);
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
            AppMessage::Explorer(ExplorerMsg::SetPeoplePage(page))
            | AppMessage::SetPeoplePage(page) => {
                self.explorer.people_page = page;
                cx.notify();
            }
            AppMessage::Explorer(ExplorerMsg::ToggleBatchMode) | AppMessage::ToggleBatchMode => {
                self.explorer.batch_mode = !self.explorer.batch_mode;
                self.explorer.batch_selected.clear();
                cx.notify();
            }
            AppMessage::Explorer(ExplorerMsg::BatchTogglePerson(pid))
            | AppMessage::BatchTogglePerson(pid) => {
                if self.explorer.batch_selected.contains(&pid) {
                    self.explorer.batch_selected.remove(&pid);
                } else {
                    self.explorer.batch_selected.insert(pid);
                }
                cx.notify();
            }
            AppMessage::Explorer(ExplorerMsg::BatchSelectAll) | AppMessage::BatchSelectAll => {
                for p in &self.explorer.person_lookup {
                    self.explorer.batch_selected.insert(p.person_id.clone());
                }
                cx.notify();
            }
            AppMessage::Explorer(ExplorerMsg::BatchClearSelection)
            | AppMessage::BatchClearSelection => {
                self.explorer.batch_selected.clear();
                cx.notify();
            }
            AppMessage::Explorer(ExplorerMsg::BatchApplyDeathPlace(place))
            | AppMessage::BatchApplyDeathPlace(place) => {
                let ids: Vec<String> = self.explorer.batch_selected.iter().cloned().collect();
                let db_path = self.db_path.clone();
                let place_clone = place.clone();
                cx.spawn(
                    move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                        let mut cx = cx.clone();
                        async move {
                            let result = cx
                                .background_executor()
                                .spawn(async move {
                                    let conn = familybook::db::open_connection(&db_path)?;
                                    familybook::db::people::batch_set_death_place(
                                        &conn,
                                        &ids,
                                        &place_clone,
                                    )
                                })
                                .await;
                            let _ = this.update(&mut cx, |this, cx: &mut gpui::Context<Self>| {
                                match result {
                                    Ok(n) => {
                                        this.explorer.batch_selected.clear();
                                        this.explorer.batch_mode = false;
                                        this.load_people_lookup_async(false, cx);
                                        this.mark_project_dirty();
                                        this.set_info(format!(
                                            "Death place updated for {n} persons"
                                        ));
                                    }
                                    Err(e) => this.set_error(format!("batch death place: {e:#}")),
                                }
                                cx.notify();
                            });
                        }
                    },
                )
                .detach();
            }
            AppMessage::Explorer(ExplorerMsg::BatchMarkDeceased)
            | AppMessage::BatchMarkDeceased => {
                let ids: Vec<String> = self.explorer.batch_selected.iter().cloned().collect();
                let db_path = self.db_path.clone();
                cx.spawn(
                    move |this: gpui::WeakEntity<Self>, cx: &mut gpui::AsyncApp| {
                        let mut cx = cx.clone();
                        async move {
                            let result = cx
                                .background_executor()
                                .spawn(async move {
                                    let conn = familybook::db::open_connection(&db_path)?;
                                    familybook::db::people::batch_mark_deceased(&conn, &ids)
                                })
                                .await;
                            let _ = this.update(&mut cx, |this, cx: &mut gpui::Context<Self>| {
                                match result {
                                    Ok(n) => {
                                        this.explorer.batch_selected.clear();
                                        this.explorer.batch_mode = false;
                                        this.load_people_lookup_async(false, cx);
                                        this.mark_project_dirty();
                                        this.set_info(format!("Marked {n} persons as deceased"));
                                    }
                                    Err(e) => this.set_error(format!("batch mark deceased: {e:#}")),
                                }
                                cx.notify();
                            });
                        }
                    },
                )
                .detach();
            }

            AppMessage::Explorer(ExplorerMsg::QuickSetBirthPlace(person_id, place))
            | AppMessage::QuickSetBirthPlace(person_id, place) => {
                let (p_name, p_gender, p_birth_date, p_death_date, p_death_place) = {
                    let Some(d) = self.explorer.person_detail.as_ref() else {
                        return;
                    };
                    if d.person.person_id != person_id {
                        return;
                    }
                    (
                        d.person.name.clone(),
                        d.person.gender.clone(),
                        d.person.birth_date.clone(),
                        d.person.death_date.clone(),
                        d.person.death_place.clone(),
                    )
                };
                let new_place = if place.trim().is_empty() {
                    None
                } else {
                    Some(place.as_str())
                };
                let profile = familybook::db::people::PersonProfileUpdate {
                    name: p_name.as_deref(),
                    gender: p_gender.as_deref(),
                    birth_date: p_birth_date.as_deref(),
                    birth_place: new_place,
                    death_date: p_death_date.as_deref(),
                    death_place: p_death_place.as_deref(),
                };
                match familybook::db::open_connection(&self.db_path).and_then(|conn| {
                    familybook::db::people::update_person_profile(&conn, &person_id, profile)
                }) {
                    Ok(()) => {
                        self.mark_project_dirty();
                        self.load_person_detail_for_id(person_id, cx);
                    }
                    Err(e) => {
                        self.set_error(format!("set birth place: {e:#}"));
                        cx.notify();
                    }
                }
            }
            AppMessage::Explorer(ExplorerMsg::QuickSetDeathPlace(person_id, place))
            | AppMessage::QuickSetDeathPlace(person_id, place) => {
                let (p_name, p_gender, p_birth_date, p_birth_place, p_death_date) = {
                    let Some(d) = self.explorer.person_detail.as_ref() else {
                        return;
                    };
                    if d.person.person_id != person_id {
                        return;
                    }
                    (
                        d.person.name.clone(),
                        d.person.gender.clone(),
                        d.person.birth_date.clone(),
                        d.person.birth_place.clone(),
                        d.person.death_date.clone(),
                    )
                };
                let new_place = if place.trim().is_empty() {
                    None
                } else {
                    Some(place.as_str())
                };
                let profile = familybook::db::people::PersonProfileUpdate {
                    name: p_name.as_deref(),
                    gender: p_gender.as_deref(),
                    birth_date: p_birth_date.as_deref(),
                    birth_place: p_birth_place.as_deref(),
                    death_date: p_death_date.as_deref(),
                    death_place: new_place,
                };
                match familybook::db::open_connection(&self.db_path).and_then(|conn| {
                    familybook::db::people::update_person_profile(&conn, &person_id, profile)
                }) {
                    Ok(()) => {
                        self.mark_project_dirty();
                        self.load_person_detail_for_id(person_id, cx);
                    }
                    Err(e) => {
                        self.set_error(format!("set death place: {e:#}"));
                        cx.notify();
                    }
                }
            }

            // ─── Places autocomplete (Fase 24) ──────────────────────────────────
            AppMessage::Explorer(ExplorerMsg::PlacesSearchBirth(query))
            | AppMessage::PlacesSearchBirth(query) => {
                if query.trim().len() >= 2 {
                    if let Ok(conn) = familybook::db::open_connection(&self.db_path) {
                        self.explorer.places_birth_suggestions =
                            familybook::db::places::search_places(&conn, &query)
                                .unwrap_or_default();
                    }
                } else {
                    self.explorer.places_birth_suggestions.clear();
                }
                cx.notify();
            }
            AppMessage::Explorer(ExplorerMsg::PlacesSearchDeath(query))
            | AppMessage::PlacesSearchDeath(query) => {
                if query.trim().len() >= 2 {
                    if let Ok(conn) = familybook::db::open_connection(&self.db_path) {
                        self.explorer.places_death_suggestions =
                            familybook::db::places::search_places(&conn, &query)
                                .unwrap_or_default();
                    }
                } else {
                    self.explorer.places_death_suggestions.clear();
                }
                cx.notify();
            }
            AppMessage::Explorer(ExplorerMsg::PlacesSelectBirth(text))
            | AppMessage::PlacesSelectBirth(text) => {
                self.explorer
                    .person_edit
                    .input_birth_place
                    .update(cx, |i, _| i.set_content(text));
                self.explorer.places_birth_suggestions.clear();
                cx.notify();
            }
            AppMessage::Explorer(ExplorerMsg::PlacesSelectDeath(text))
            | AppMessage::PlacesSelectDeath(text) => {
                self.explorer
                    .person_edit
                    .input_death_place
                    .update(cx, |i, _| i.set_content(text));
                self.explorer.places_death_suggestions.clear();
                cx.notify();
            }
            AppMessage::PlacesDismiss => {
                self.explorer.places_birth_suggestions.clear();
                self.explorer.places_death_suggestions.clear();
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
            AppMessage::Tree(TreeMsg::SetTreeLayoutMode(mode))
            | AppMessage::SetTreeLayoutMode(mode) => {
                use crate::gui::views::tree::TreeLayoutMode;
                self.tree.layout_mode = mode;
                if mode == TreeLayoutMode::Descendants {
                    self.load_descendants_async(cx);
                } else {
                    self.set_layout_animated(self.compose_tree_graph_layout(), cx);
                }
                cx.notify();
            }
            AppMessage::Tree(TreeMsg::SetTreeFanChartStyle(style))
            | AppMessage::SetTreeFanChartStyle(style) => {
                self.tree.fan_chart_style = style;
                cx.notify();
            }
            AppMessage::Tree(TreeMsg::ExportTreeSvg) | AppMessage::ExportTreeSvg => {
                if let Err(e) = self.export_svg() {
                    self.set_error(format!("export SVG: {e:#}"));
                    cx.notify();
                }
            }
            AppMessage::Tree(TreeMsg::ExportTreePdf) | AppMessage::ExportTreePdf => {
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
            AppMessage::Sync(SyncMsg::StartSync) | AppMessage::StartSync => {
                if let Err(e) = self.start_sync_worker(crate::gui::FsWorkerMode::Sync, cx) {
                    self.set_error(format!("start sync: {e:#}"));
                    cx.notify();
                }
            }
            AppMessage::Sync(SyncMsg::CancelSync) | AppMessage::CancelSync => {
                self.request_stop_sync_worker();
            }
            AppMessage::Sync(SyncMsg::StartTreeImport) | AppMessage::StartTreeImport => {
                if let Err(e) = self.start_sync_worker(crate::gui::FsWorkerMode::ImportTree, cx) {
                    self.set_error(format!("start tree import: {e:#}"));
                    cx.notify();
                }
            }
            AppMessage::Sync(SyncMsg::StartStubSync) | AppMessage::StartStubSync => {
                if let Err(e) = self.start_sync_worker(crate::gui::FsWorkerMode::StubSync, cx) {
                    self.set_error(format!("start stub sync: {e:#}"));
                    cx.notify();
                }
            }
            AppMessage::Sync(SyncMsg::SyncSinglePerson(pid))
            | AppMessage::SyncSinglePerson(pid) => {
                self.sync_single_person(pid, cx);
            }
            AppMessage::Sync(SyncMsg::ReloadSyncView) | AppMessage::ReloadSyncView => {
                self.sync.loaded = false;
                self.load_sync_if_needed(cx);
            }

            // ─── FamilySearch auth / settings ─────────────────────────────────────
            AppMessage::Sync(SyncMsg::FsStartAuth) | AppMessage::FsStartAuth => {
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
            AppMessage::Sync(SyncMsg::FsLogout) | AppMessage::FsLogout => {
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
