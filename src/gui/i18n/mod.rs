#![allow(dead_code)]

mod es;
mod en;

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
    pub dna_tab_ethnicity: &'static str,
    pub dna_tab_matches: &'static str,
    pub dna_tab_painter: &'static str,
    pub dna_tab_haplogroups: &'static str,
    pub dna_tab_traits: &'static str,
    pub dna_no_traits: &'static str,
    pub dna_ethnicity_section: &'static str,
    pub dna_tab_markers: &'static str,
    pub dna_tab_trait_db: &'static str,
    pub dna_tab_kinship: &'static str,
    pub dna_tab_chr_browser: &'static str,
    pub dna_tab_clusters: &'static str,
    pub dna_tab_calc: &'static str,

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

    // ── Tree view toolbar ─────────────────────────────────────────────────────
    pub all_spouses: &'static str,
    pub fullscreen_enter: &'static str,
    pub fullscreen_exit: &'static str,
    pub print: &'static str,
}

/// Returns the translations for the given language.
pub fn t(lang: Lang) -> &'static Translations {
    match lang {
        Lang::Es => &es::ES,
        Lang::En => &en::EN,
    }
}
