#![allow(dead_code)]

mod en;
mod es;

/// Supported UI languages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    Es,
    En,
}

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Lang::Es => "es",
            Lang::En => "en",
        }
    }

    pub fn from_code(code: &str) -> Self {
        match code {
            "en" => Lang::En,
            _ => Lang::Es,
        }
    }
}

/// All translatable UI strings.
pub struct Translations {
    // ── App menu ──────────────────────────────────────────────────────────────
    pub menu_settings: &'static str,
    pub menu_quit: &'static str,
    pub menu_file: &'static str,
    pub menu_goto: &'static str,
    pub menu_tools: &'static str,
    pub menu_help: &'static str,
    pub menu_people: &'static str,
    pub menu_tree: &'static str,
    pub menu_relationship: &'static str,
    pub menu_events: &'static str,
    pub menu_dna: &'static str,
    pub menu_sync: &'static str,
    pub menu_duplicates: &'static str,
    pub menu_book: &'static str,
    pub menu_data: &'static str,
    pub menu_info: &'static str,
    pub menu_new_project: &'static str,
    pub menu_open_project: &'static str,
    pub menu_recent_projects: &'static str,
    pub menu_save: &'static str,
    pub menu_save_as: &'static str,
    pub menu_close_project: &'static str,
    pub menu_report_bug: &'static str,
    pub menu_request_feature: &'static str,

    // ── Common ────────────────────────────────────────────────────────────────
    pub loading: &'static str,
    pub save: &'static str,
    pub cancel: &'static str,
    pub edit: &'static str,
    pub delete: &'static str,
    pub back: &'static str,
    pub yes_delete: &'static str,
    pub yes_unlink: &'static str,

    // ── Info view ─────────────────────────────────────────────────────────────
    pub about_title: &'static str,
    pub about_subtitle: &'static str,
    pub counts_title: &'static str,
    pub loading_stats: &'static str,
    pub people_in_memory: &'static str,
    pub database_label: &'static str,

    // ── Book view ─────────────────────────────────────────────────────────────
    pub book_title: &'static str,
    pub book_loading: &'static str,
    pub book_empty: &'static str,
    pub book_regen: &'static str,
    pub book_regenerating: &'static str,
    pub book_save_pdf: &'static str,

    // ── Settings view ─────────────────────────────────────────────────────────
    pub settings_title: &'static str,
    pub db_config: &'static str,
    pub db_path_label: &'static str,
    pub tree_root_label: &'static str,
    pub family_tree: &'static str,
    pub pedigree_depth: &'static str,
    pub apply_root: &'static str,
    pub applying_root: &'static str,
    pub appearance: &'static str,
    pub app_theme: &'static str,
    pub section_actions: &'static str,
    pub language_label: &'static str,
    pub language_es: &'static str,
    pub language_en: &'static str,
    pub theme_dark: &'static str,
    pub theme_light: &'static str,
    pub theme_win95: &'static str,

    // ── FamilySearch ──────────────────────────────────────────────────────────
    pub fs_integration: &'static str,
    pub fs_inactive: &'static str,
    pub fs_connecting: &'static str,
    pub fs_waiting_callback: &'static str,
    pub fs_connected_prefix: &'static str,
    pub fs_disconnect: &'static str,
    pub fs_connect: &'static str,
    pub fs_complete_callback: &'static str,

    // ── Explorer view ─────────────────────────────────────────────────────────
    pub people_loading: &'static str,
    pub people_new: &'static str,
    pub tree_empty: &'static str,
    pub select_person: &'static str,
    pub add_first_person: &'static str,
    pub no_data: &'static str,
    pub no_photo: &'static str,
    pub local_label: &'static str,
    pub not_synced: &'static str,
    pub open_in_fs: &'static str,
    pub edit_person: &'static str,
    pub name_label: &'static str,
    pub gender_label: &'static str,
    pub male: &'static str,
    pub female: &'static str,
    pub desc_label: &'static str,
    pub birth_date: &'static str,
    pub birth_place: &'static str,
    pub death_date: &'static str,
    pub death_place: &'static str,
    pub facts_title: &'static str,
    pub fact_birth: &'static str,
    pub fact_death: &'static str,
    pub no_facts: &'static str,
    pub incomplete_warning: &'static str,
    pub parents_section: &'static str,
    pub spouse_section: &'static str,
    pub children_section: &'static str,
    pub no_results: &'static str,
    pub no_parents: &'static str,
    pub no_spouse: &'static str,
    pub no_children: &'static str,
    pub biography_tab: &'static str,
    pub timeline_tab: &'static str,
    pub notes_tab: &'static str,
    pub sources_tab: &'static str,
    pub memories_tab: &'static str,
    pub media_gallery: &'static str,
    pub no_items_filter: &'static str,
    pub play_media: &'static str,
    pub remote_label: &'static str,
    pub open_file: &'static str,
    pub download_from_fs: &'static str,
    pub connect_fs_to_download: &'static str,
    pub relationship_label: &'static str,

    // ── Sync view ─────────────────────────────────────────────────────────────
    pub sync_title: &'static str,
    pub sync_reload: &'static str,
    pub sync_reloading: &'static str,
    pub worker_actions: &'static str,
    pub start_sync: &'static str,
    pub sync_missing: &'static str,
    pub stop_process: &'static str,
    pub import_tree: &'static str,
    pub ancestors: &'static str,
    pub collateral: &'static str,
    pub descendants: &'static str,
    pub import_tree_btn: &'static str,
    pub import_log: &'static str,
    pub loading_sync: &'static str,
    pub no_sync_runs: &'static str,

    // ── Data view ─────────────────────────────────────────────────────────────
    pub data_title: &'static str,
    pub export_data: &'static str,
    pub export_gedcom: &'static str,
    pub backup_db: &'static str,
    pub backup_zip: &'static str,
    pub backup_7z: &'static str,
    pub export_fbook: &'static str,
    pub select_backup: &'static str,
    pub import_backup: &'static str,
    pub import_fbook: &'static str,
    pub import_gedcom: &'static str,
    pub select_gedcom: &'static str,
    pub auto_backups: &'static str,

    // ── Historical view ───────────────────────────────────────────────────────
    pub new_event: &'static str,
    pub sync_from_wikipedia: &'static str,
    pub year_from: &'static str,
    pub year_to: &'static str,
    pub local_country: &'static str,
    pub syncing_label: &'static str,
    pub sync_service: &'static str,

    // ── Dedupe view ───────────────────────────────────────────────────────────
    pub loading_dupes: &'static str,
    pub no_dupes: &'static str,

    // ── DNA view ──────────────────────────────────────────────────────────────
    pub dna_available: &'static str,
    pub dna_unavailable: &'static str,
    pub dna_person: &'static str,
    pub dna_change: &'static str,
    pub dna_no_matches: &'static str,
    pub dna_import: &'static str,
    // DNA tabs
    pub dna_tab_summary: &'static str,
    pub dna_tab_origins: &'static str,
    pub dna_tab_ethnicity: &'static str,
    pub dna_tab_matches: &'static str,
    pub dna_tab_painter: &'static str,
    pub dna_tab_haplogroups: &'static str,
    pub dna_tab_traits: &'static str,
    pub dna_no_traits: &'static str,
    pub dna_ethnicity_section: &'static str,
    pub dna_tab_markers: &'static str,
    pub dna_tab_chromosomes: &'static str,
    pub dna_tab_trait_db: &'static str,
    pub dna_tab_kinship: &'static str,
    pub dna_tab_chr_browser: &'static str,
    pub dna_tab_clusters: &'static str,
    pub dna_tab_analysis: &'static str,
    pub dna_tab_calc: &'static str,
    pub dna_tab_snp_library: &'static str,

    // ── Connections view ──────────────────────────────────────────────────────
    pub conn_relationship: &'static str,
    pub conn_hub: &'static str,
    pub conn_source: &'static str,

    // ── Person form ───────────────────────────────────────────────────────────
    pub saving: &'static str,
    pub not_dup: &'static str,
    pub possible_dups: &'static str,
    pub likely_dup_warning: &'static str,

    // ── Sync progress ─────────────────────────────────────────────────────────
    pub no_progress_detail: &'static str,

    // ── Tree view ─────────────────────────────────────────────────────────────
    pub tree_root_prefix: &'static str,

    // ── Status messages (set_info / set_error) ────────────────────────────────
    pub status_svg_exported: &'static str,
    pub status_pdf_exported: &'static str,
    pub status_gedcom_exported: &'static str,
    pub status_backup_sqlite: &'static str,
    pub status_backup_zip: &'static str,
    pub status_backup_7z: &'static str,
    pub status_fbook_exported: &'static str,
    pub status_fbook_imported: &'static str,
    pub status_dna_segments_imported: &'static str,
    pub status_snps_imported: &'static str,
    pub status_haplogroups_imported: &'static str,
    pub status_matches_imported: &'static str,
    // GEDCOM import result component labels
    pub gedcom_imported_label: &'static str,
    pub gedcom_created: &'static str,
    pub gedcom_updated: &'static str,
    pub gedcom_skipped: &'static str,
    pub gedcom_errors_label: &'static str,
    pub siblings_shown: &'static str,
    pub parents_shown: &'static str,
    pub children_shown: &'static str,

    // ── DNA Network Graph ─────────────────────────────────────────────────────
    pub dna_graph_load_hint: &'static str,
    pub dna_graph_no_matches: &'static str,
    pub dna_graph_no_threshold: &'static str,
    pub dna_graph_nodes: &'static str,
    pub dna_graph_clusters: &'static str,
    pub dna_graph_singletons: &'static str,
    pub dna_graph_threshold: &'static str,
    pub dna_graph_cluster_label: &'static str,
    pub dna_graph_singleton: &'static str,

    // ── Global search ─────────────────────────────────────────────────────────
    pub search_placeholder: &'static str,
    pub search_no_results: &'static str,
    pub search_open_hint: &'static str,
    pub search_close_hint: &'static str,
    pub search_born_prefix: &'static str,
    pub search_died_prefix: &'static str,

    // ── Connections pair ──────────────────────────────────────────────────────
    pub conn_destination: &'static str,
    pub conn_searching: &'static str,
    pub conn_loading_people: &'static str,
    pub conn_find_btn: &'static str,
    pub conn_view_tree: &'static str,
    pub conn_clear_highlight: &'static str,
    pub conn_find_hint: &'static str,

    // ── Tree node buttons ─────────────────────────────────────────────────────
    pub btn_add_son: &'static str,
    pub btn_add_daughter: &'static str,
    pub btn_add_father: &'static str,
    pub btn_add_mother: &'static str,
    pub btn_add_spouse: &'static str,

    // ── Tree UI ───────────────────────────────────────────────────────────────
    pub tree_no_data: &'static str,

    // ── DNA main view ─────────────────────────────────────────────────────────
    pub dna_section_label: &'static str,
    pub dna_no_data_short: &'static str,
    pub dna_import_btn: &'static str,
    pub dna_exporting: &'static str,
    pub dna_export_btn: &'static str,
    pub dna_search_living: &'static str,
    pub dna_by_person: &'static str,
    pub dna_global_ref: &'static str,
    pub dna_export_csv_btn: &'static str,
    pub dna_who_is_file: &'static str,
    pub dna_search_name: &'static str,

    // ── Backup ops ────────────────────────────────────────────────────────────
    pub status_pdf_opened: &'static str,

    // ── DNA Chr Browser ───────────────────────────────────────────────────────
    pub chr_browser_load_hint: &'static str,
    pub chr_browser_no_matches: &'static str,
    pub chr_browser_total_matches: &'static str,
    pub chr_browser_with_segments: &'static str,
    pub chr_browser_total_segments: &'static str,
    pub chr_browser_total_cm: &'static str,
    pub chr_browser_select_hint: &'static str,
    pub chr_browser_select_chr: &'static str,
    pub chr_browser_shared_chrs: &'static str,
    pub chr_browser_unknown: &'static str,
    pub chr_browser_back: &'static str,
    pub chr_browser_no_segments: &'static str,

    // ── DNA Kinship extras ────────────────────────────────────────────────────
    pub kinship_chip_matches: &'static str,
    pub kinship_chip_total_cm: &'static str,
    pub kinship_chip_close: &'static str,
    pub kinship_chip_medium: &'static str,
    pub kinship_chip_distant: &'static str,
    pub kinship_chip_tri_groups: &'static str,
    pub kinship_chip_tri_3: &'static str,
    pub kinship_side_label: &'static str,
    pub kinship_total_cm_chip: &'static str,
    pub kinship_longest_seg: &'static str,
    pub col_mbp: &'static str,
    pub col_n: &'static str,

    // ── DNA Clustering extras ─────────────────────────────────────────────────
    pub cluster_threshold_label: &'static str,
    pub cluster_loaded_matches: &'static str,
    pub cluster_label: &'static str,
    pub cluster_chromosomes_label: &'static str,

    // ── DNA Markers extras ────────────────────────────────────────────────────
    pub markers_page_label: &'static str,
    pub markers_snps_chr: &'static str,
    pub markers_count: &'static str,
    pub markers_roh_progress: &'static str,
    pub markers_roh_btn: &'static str,
    pub markers_ensembl_progress: &'static str,
    pub markers_qc_label: &'static str,
    pub markers_qc_total: &'static str,
    pub markers_qc_called: &'static str,
    pub markers_qc_het: &'static str,
    pub markers_qc_nocall: &'static str,
    pub markers_qc_chrs: &'static str,
    pub markers_qc_with_trait: &'static str,
    pub markers_ensembl_downloading: &'static str,
    pub markers_chr_loading: &'static str,
    pub markers_chr_no_snps: &'static str,
    pub markers_ideogram_title: &'static str,
    pub markers_ideogram_legend: &'static str,
    pub markers_roh_summary_title: &'static str,
    pub markers_detail_hint: &'static str,
    pub col_rsid_short: &'static str,
    pub col_pos_bp: &'static str,

    // ── Render / modals ───────────────────────────────────────────────────────
    pub modal_close: &'static str,
    pub stop_process_btn: &'static str,
    pub no_recent_projects: &'static str,
    pub recent_projects_title: &'static str,
    pub open_other_fbook: &'static str,
    pub close_without_saving_title: &'static str,
    pub close_without_saving_msg: &'static str,
    pub save_first: &'static str,
    pub close_without_saving_btn: &'static str,

    // ── Update / status messages ──────────────────────────────────────────────
    pub status_no_dna_person: &'static str,
    pub status_connect_fs_first: &'static str,

    // ── Explorer dialogs / rels ────────────────────────────────────────────────
    pub delete_person_confirm: &'static str,
    pub delete_rel_confirm: &'static str,
    pub ignore_pair: &'static str,

    // ── Person form ───────────────────────────────────────────────────────────
    pub section_basic_info: &'static str,
    pub given_names_label: &'static str,
    pub surnames_label: &'static str,
    pub gender_unknown: &'static str,
    pub find_duplicates: &'static str,

    // ── Wizard ────────────────────────────────────────────────────────────────
    pub wizard_empty_tree: &'static str,
    pub wizard_import_gedcom_desc: &'static str,
    pub wizard_import_fs: &'static str,
    pub wizard_import_fs_desc: &'static str,
    pub wizard_goto_sync: &'static str,
    pub wizard_create_scratch: &'static str,
    pub wizard_create_scratch_desc: &'static str,
    pub wizard_goto_people: &'static str,

    // ── Settings panels ───────────────────────────────────────────────────────
    pub root_person_id_label: &'static str,
    pub reloading_people: &'static str,
    pub reload_people_list: &'static str,
    pub fs_optional_hint: &'static str,
    pub fs_client_id: &'static str,
    pub fs_auth_url: &'static str,
    pub fs_token_url: &'static str,
    pub fs_redirect_uri: &'static str,
    pub fs_callback_manual: &'static str,
    pub fs_callback_hint: &'static str,
    pub fs_reload: &'static str,
    pub fs_save_settings: &'static str,
    pub fs_processing_callback: &'static str,
    pub fs_complete_auth: &'static str,
    pub fs_cancel_auth: &'static str,

    // ── Data view extras ──────────────────────────────────────────────────────
    pub data_export_hint: &'static str,
    pub data_generate_hint: &'static str,
    pub data_import_backup_hint: &'static str,
    pub data_import_gedcom_hint: &'static str,
    pub data_restore_hint: &'static str,
    pub data_restore_warning: &'static str,
    pub data_no_auto_backups: &'static str,
    pub data_confirm: &'static str,
    pub data_restore_btn: &'static str,
    pub data_confirm_restore_hint: &'static str,

    // ── Historical extras ─────────────────────────────────────────────────────
    pub historical_sync_hint: &'static str,
    pub historical_new_event_title: &'static str,
    pub historical_title_label: &'static str,
    pub historical_start_year: &'static str,
    pub historical_end_year: &'static str,
    pub historical_scope: &'static str,
    pub historical_global: &'static str,
    pub historical_local: &'static str,
    pub historical_description: &'static str,
    pub historical_source_url: &'static str,
    pub historical_match_terms: &'static str,
    pub historical_loading: &'static str,
    pub historical_none: &'static str,

    // ── Explorer media ────────────────────────────────────────────────────────
    pub media_find_download: &'static str,
    pub media_connect_fs: &'static str,

    // ── DNA tabs ──────────────────────────────────────────────────────────────
    pub dna_no_haplogroup: &'static str,
    pub dna_y_hap_label: &'static str,
    pub dna_mt_hap_label: &'static str,
    pub dna_no_genetic_traits: &'static str,
    pub dna_no_ethnicity_data: &'static str,
    pub col_region: &'static str,
    pub col_composition: &'static str,
    pub col_reference: &'static str,

    // ── DNA Calc ──────────────────────────────────────────────────────────────
    pub calc_shared_cm: &'static str,
    pub calc_calculate: &'static str,
    pub calc_no_results: &'static str,
    pub calc_likely_relation: &'static str,
    pub calc_probability: &'static str,
    pub calc_cm_range: &'static str,
    pub calc_gen: &'static str,
    pub calc_intro: &'static str,
    pub calc_intro_cont: &'static str,
    pub calc_example: &'static str,
    pub calc_relation: &'static str,
    pub calc_min_cm: &'static str,
    pub calc_avg_cm: &'static str,
    pub calc_max_cm: &'static str,
    pub calc_gen_label: &'static str,

    // ── Connections hub ───────────────────────────────────────────────────────
    pub hub_clear: &'static str,
    pub hub_no_person: &'static str,
    pub hub_hint: &'static str,

    // ── Connections pair helpers ───────────────────────────────────────────────
    pub pair_searching: &'static str,
    pub pair_loading: &'static str,
    pub pair_select_hint: &'static str,
    pub pair_not_found: &'static str,

    // ── Connections hub helpers ───────────────────────────────────────────────
    pub hub_searching: &'static str,
    pub hub_search_hint: &'static str,

    // ── Explorer ──────────────────────────────────────────────────────────────
    pub col_id: &'static str,

    // ── DNA Painter ───────────────────────────────────────────────────────────
    pub painter_no_segments: &'static str,
    pub painter_no_dna: &'static str,

    // ── Book ──────────────────────────────────────────────────────────────────
    pub book_pandoc_missing: &'static str,
    pub book_pdf_saved: &'static str,

    // ── Explorer header ───────────────────────────────────────────────────────
    pub col_fs_label: &'static str,

    // ── Trait DB guide ────────────────────────────────────────────────────────
    pub trait_guide_health: &'static str,
    pub trait_guide_physical: &'static str,
    pub trait_guide_behavior: &'static str,
    pub trait_guide_pk: &'static str,

    // ── Explorer empty state ──────────────────────────────────────────────────
    pub explorer_click_new: &'static str,

    // ── Status / ops messages ─────────────────────────────────────────────────
    pub status_fs_auth_canceled: &'static str,
    pub status_fs_auth_completed: &'static str,
    pub status_fs_callback_disconnected: &'static str,
    pub status_fs_oauth_mismatch: &'static str,
    pub status_fs_disconnected: &'static str,
    pub status_invalid_root_empty: &'static str,
    pub status_invalid_root_enter: &'static str,
    pub status_changing_root: &'static str,
    pub status_no_person_loaded: &'static str,
    pub status_exporting_fbook: &'static str,
    pub status_saving_project: &'static str,
    pub status_downloading_fs_matches: &'static str,
    pub status_event_saved: &'static str,
    pub status_event_title_required: &'static str,
    pub status_invalid_start_year: &'static str,
    pub status_invalid_end_year: &'static str,
    pub status_invalid_pair: &'static str,
    pub status_invalid_pair_ignore: &'static str,

    // ── Tree view toolbar ─────────────────────────────────────────────────────
    pub all_spouses: &'static str,
    pub fullscreen_enter: &'static str,
    pub fullscreen_exit: &'static str,
    pub print: &'static str,

    // ── DNA Summary ───────────────────────────────────────────────────────────
    pub dna_summary_title: &'static str,
    pub dna_source_prefix: &'static str,
    pub dna_source_unknown: &'static str,
    pub dna_data_label: &'static str,
    pub dna_top_matches_hint: &'static str,
    pub dna_no_matches_loaded: &'static str,
    pub dna_ethnicity_hint: &'static str,
    pub dna_no_ethnicity: &'static str,
    pub dna_haplogroups_label: &'static str,
    pub dna_y_paternal: &'static str,
    pub dna_mt_maternal: &'static str,
    pub dna_snps_annotated: &'static str,
    // Availability badge labels
    pub dna_badge_segments: &'static str,
    pub dna_badge_snps: &'static str,
    pub dna_badge_ethnicity: &'static str,
    pub dna_badge_haplogroups: &'static str,
    pub dna_badge_matches: &'static str,
    // Stat card labels
    pub dna_card_matches: &'static str,
    pub dna_card_snps: &'static str,
    pub dna_card_regions: &'static str,
    pub dna_card_roh: &'static str,
    pub dna_card_clusters: &'static str,
    pub dna_card_ibd_segments: &'static str,
    // Sub-label snippets (used in format! calls)
    pub dna_card_top_prefix: &'static str,
    pub dna_card_largest_cluster: &'static str,
    pub dna_card_total_cm: &'static str,
    // Missing-data shortcut
    pub dna_missing_import_hint: &'static str,

    // ── DNA Origins ───────────────────────────────────────────────────────────
    pub dna_ethnic_composition: &'static str,
    pub dna_haplogroup_engine: &'static str,
    pub dna_importing_db: &'static str,
    pub dna_calculating: &'static str,
    pub dna_calc_haplogroup: &'static str,
    pub dna_y_candidates: &'static str,
    pub dna_mt_candidates: &'static str,
    pub dna_import_y_db: &'static str,
    pub dna_import_mt_db: &'static str,

    // ── DNA Matches ───────────────────────────────────────────────────────────
    pub dna_view_table: &'static str,
    pub dna_view_painter: &'static str,
    pub dna_no_matches_data: &'static str,
    pub dna_filter_label: &'static str,
    pub dna_sort_label: &'static str,
    pub dna_sort_cm: &'static str,
    pub dna_sort_name: &'static str,
    pub dna_sort_segs: &'static str,
    pub dna_sort_relation: &'static str,
    pub dna_sort_side: &'static str,
    pub dna_sort_largest_seg: &'static str,
    pub col_number: &'static str,
    pub col_name: &'static str,
    pub col_cm: &'static str,
    pub col_segs: &'static str,
    pub col_relation: &'static str,
    pub col_inferred_rel: &'static str,
    pub col_side: &'static str,
    pub col_chr: &'static str,
    pub col_start: &'static str,
    pub col_end: &'static str,
    pub col_ancestry: &'static str,
    pub dna_no_filter_results: &'static str,
    pub dna_match_not_found: &'static str,
    pub dna_select_match: &'static str,
    pub dna_select_match_hint: &'static str,
    pub dna_no_segments: &'static str,
    pub dna_view_kinship: &'static str,
    pub dna_view_clusters: &'static str,
    pub dna_match_ethnicity_title: &'static str,
    pub dna_match_no_ethnicity: &'static str,

    // ── DNA Chromosomes ───────────────────────────────────────────────────────
    pub dna_view_ideogram: &'static str,
    pub dna_view_snp_table: &'static str,

    // ── DNA Analysis sub-tabs ─────────────────────────────────────────────────
    pub dna_sub_kinship: &'static str,
    pub dna_sub_clusters: &'static str,
    pub dna_sub_roh: &'static str,
    pub dna_sub_graph: &'static str,
    pub dna_roh_detecting: &'static str,
    pub dna_roh_select_hint: &'static str,
    pub dna_roh_no_raw: &'static str,
    pub dna_roh_segments: &'static str,
    pub dna_roh_total: &'static str,
    pub dna_roh_autozygosity: &'static str,
    pub dna_roh_gt10: &'static str,
    pub dna_roh_5_10: &'static str,
    pub dna_roh_2_5: &'static str,
    pub dna_roh_1_5_2: &'static str,
    pub col_start_mbp: &'static str,
    pub col_end_mbp: &'static str,
    pub col_length: &'static str,
    pub col_snps: &'static str,
    pub col_category: &'static str,

    // ── DNA Kinship ───────────────────────────────────────────────────────────
    pub dna_kinship_load_hint: &'static str,
    pub dna_kinship_no_matches: &'static str,
    pub dna_kinship_match_detail: &'static str,
    pub dna_kinship_triang_groups: &'static str,
    pub col_total_cm: &'static str,
    pub col_est_relation: &'static str,
    pub dna_select_match_segments: &'static str,
    pub dna_chr_coverage: &'static str,
    pub dna_shared_segments: &'static str,
    pub dna_no_triang: &'static str,
    pub dna_triang_hint: &'static str,
    pub dna_triang_groups_title: &'static str,
    pub dna_triang_desc: &'static str,
    pub dna_shared_cm_ref: &'static str,
    pub dna_shared_cm_source: &'static str,

    // ── DNA Clustering ────────────────────────────────────────────────────────
    pub dna_cluster_load_hint: &'static str,
    pub dna_cluster_recalc: &'static str,
    pub dna_cluster_calc: &'static str,
    pub dna_cluster_show_singletons: &'static str,
    pub dna_cluster_hide_singletons: &'static str,
    pub dna_cluster_run_hint: &'static str,
    pub dna_cluster_select_hint: &'static str,
    pub col_cluster: &'static str,
    pub col_matches: &'static str,
    pub col_chromosomes: &'static str,
    pub dna_cluster_no_results: &'static str,
    pub dna_cluster_not_found: &'static str,
    pub dna_cluster_coverage: &'static str,
    pub dna_cluster_rename: &'static str,
    pub dna_cluster_rename_placeholder: &'static str,
    pub dna_cluster_rename_confirm: &'static str,
    pub dna_cluster_rename_cancel: &'static str,
    pub dna_cluster_branch_label: &'static str,
    pub dna_cluster_branch_maternal: &'static str,
    pub dna_cluster_branch_paternal: &'static str,
    pub dna_cluster_branch_unknown: &'static str,
    pub dna_cluster_exclude_match: &'static str,
    pub dna_cluster_include_match: &'static str,
    pub dna_cluster_outlier_badge: &'static str,
    pub col_match: &'static str,
    pub col_pred_rel: &'static str,

    // ── DNA SNP Library ───────────────────────────────────────────────────────
    pub dna_snp_lib_empty: &'static str,
    pub dna_snp_lib_empty_hint: &'static str,
    pub dna_snp_search: &'static str,
    pub dna_filter_all: &'static str,
    pub dna_filter_health: &'static str,
    pub dna_filter_physical: &'static str,
    pub dna_filter_behavior: &'static str,
    pub dna_snp_select: &'static str,
    pub dna_snp_select_hint: &'static str,
    pub dna_snp_consequence: &'static str,
    pub dna_snp_minor_allele: &'static str,
    pub dna_snp_maf: &'static str,
    pub dna_snp_clinical: &'static str,
    pub dna_snp_no_traits: &'static str,
    pub dna_snpedia_label: &'static str,
    pub dna_snpedia_cached: &'static str,
    pub dna_snpedia_no_summary: &'static str,
    pub dna_snpedia_search: &'static str,
    pub dna_traits_count: &'static str,

    // ── DNA Trait DB ──────────────────────────────────────────────────────────
    pub dna_trait_db_empty: &'static str,
    pub dna_trait_db_empty_hint: &'static str,
    pub dna_trait_db_search: &'static str,
    pub dna_trait_db_new: &'static str,
    pub dna_trait_db_import_csv: &'static str,
    pub dna_trait_db_loading: &'static str,
    pub dna_trait_db_no_results: &'static str,
    pub col_rsid: &'static str,
    pub col_trait: &'static str,
    pub col_allele: &'static str,
    pub col_effect: &'static str,
    pub col_confidence: &'static str,
    pub col_actions: &'static str,
    pub dna_trait_edit_title: &'static str,
    pub dna_trait_new_title: &'static str,
    pub dna_trait_category_label: &'static str,
    pub trait_cat_health: &'static str,
    pub trait_cat_physical: &'static str,
    pub trait_cat_behavior: &'static str,
    pub dna_trait_confidence_label: &'static str,
    pub dna_trait_save: &'static str,
    pub dna_trait_add: &'static str,
    pub dna_trait_guide: &'static str,

    // ── DNA Markers ───────────────────────────────────────────────────────────
    pub dna_markers_search: &'static str,
    pub dna_markers_annotate: &'static str,
    pub dna_markers_qc_stats: &'static str,
    pub dna_markers_calc_roh: &'static str,
    pub dna_markers_load_hint: &'static str,
    pub dna_markers_loading: &'static str,
    pub dna_markers_no_results: &'static str,
    pub col_position: &'static str,
    pub col_genotype: &'static str,
    pub col_gene: &'static str,
    pub col_consequence_trait: &'static str,
    pub col_maf: &'static str,
    pub dna_markers_back_all: &'static str,

    // ── Info view (extended) ──────────────────────────────────────────────────
    pub info_no_births: &'static str,
    pub info_births_chart: &'static str,
    pub info_db_tables: &'static str,
    pub info_people_stats: &'static str,
    pub info_oldest_birth: &'static str,
    pub info_newest_birth: &'static str,
    pub info_dna_matches: &'static str,
    pub info_snps_loaded: &'static str,
    pub info_database_label: &'static str,

    // ── Explorer panels (extended) ────────────────────────────────────────────
    pub timeline_event_label: &'static str,
    pub event_type_life: &'static str,
    pub event_type_fact: &'static str,
    pub event_type_family: &'static str,
    pub event_type_history: &'static str,

    // ── Tree controls (extended) ──────────────────────────────────────────────
    pub tree_center_root: &'static str,
    pub tree_curves: &'static str,
    pub tree_straight: &'static str,
    pub tree_layout_label: &'static str,
    pub tree_layout_standard: &'static str,
    pub tree_layout_fan: &'static str,
    pub tree_layout_symbols: &'static str,
    pub tree_layout_landscape: &'static str,
    pub tree_fan_style_label: &'static str,
    pub tree_fan_style_traditional: &'static str,
    pub tree_fan_style_familysearch: &'static str,
    pub tree_clear: &'static str,
    pub tree_anc_prefix: &'static str,
    pub tree_add_anc: &'static str,
    pub tree_remove_anc: &'static str,
    pub tree_on_path: &'static str,
    pub tree_save_svg: &'static str,
    pub tree_save_pdf: &'static str,

    // ── DNA Tree-link panel ───────────────────────────────────────────────────
    pub link_section_title: &'static str,
    pub link_suggest_btn: &'static str,
    pub link_loading: &'static str,
    pub link_no_candidates: &'static str,
    pub link_accept_btn: &'static str,
    pub link_reject_btn: &'static str,
    pub link_defer_btn: &'static str,
    pub link_status_accepted: &'static str,
    pub link_status_pending: &'static str,
    pub link_status_deferred: &'static str,
    pub link_score_label: &'static str,
    pub link_reason_label: &'static str,
    pub link_birth_label: &'static str,
}

/// Returns the translations for the given language.
pub fn t(lang: Lang) -> &'static Translations {
    match lang {
        Lang::Es => &es::ES,
        Lang::En => &en::EN,
    }
}
