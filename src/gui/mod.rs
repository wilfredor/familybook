pub mod theme;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, TryRecvError};
use std::time::Duration;

use anyhow::{Context as AnyhowContext, Result, anyhow};
use familybook::db;
use familybook::db::dedupe::DupeCandidate;
use familybook::db::status::StatusPayload;
use familybook::db::tree::FamilyTree;
use familybook::domain::relationship::{RelationshipDraft, RelationshipType};
use familybook::sync::familysearch::FamilySearchClient;
use familybook::sync::oauth::{OAuthCallback, PkceChallenge, parse_oauth_callback_input};
use familybook::sync::queue::SyncProgressEvent;
use familybook::sync::tree_import::TreeImportRequest;
use gpui::{
    Context, Entity, FontWeight, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    Render, ScrollDelta, ScrollHandle, ScrollWheelEvent, SharedString, UniformListScrollHandle,
    Window, actions, div, prelude::*, px,
};

use tokio_util::sync::CancellationToken;

pub(crate) mod actions;
pub mod app_wiring;
pub(crate) mod dialog_windows;
pub(crate) mod keyboard;
pub(crate) use app_wiring::shared_worker_runtime;
pub use app_wiring::{run, run_with_error};
pub(crate) mod backup_import_ops;
pub(crate) mod backup_ops;
pub(crate) mod book_ops;
pub(crate) mod cases_ops;
pub(crate) mod compare_ops;
pub(crate) mod conflict_ops;
pub(crate) mod dedupe_ops;
pub(crate) mod dna_ops;
pub(crate) mod family_sheet_ops;
pub(crate) mod events_settings;
pub(crate) mod fs_auth;
pub(crate) mod fs_auth_events;
pub(crate) mod fs_config;
pub(crate) mod fs_settings;
pub(crate) mod historical_edit_ops;
pub(crate) mod historical_ops;
pub(crate) mod hypotheses_ops;
pub(crate) mod i18n;
pub(crate) mod input;
pub(crate) mod input_element;
pub(crate) mod link_ops;
pub(crate) mod map_ops;
pub(crate) mod media_ops;
pub(crate) mod messages;
pub(crate) mod notes_ops;
pub(crate) mod people_lookup_ops;
pub(crate) mod person_edit_ops;
pub(crate) mod person_link_ops;
pub(crate) mod person_ops;
pub(crate) mod priority_ops;
pub(crate) mod project_recovery;
pub(crate) mod recent_files;
pub(crate) mod render;
pub(crate) mod settings_window;
pub(crate) mod sources_ops;
pub(crate) mod state;
pub(crate) mod status_connection_ops;
pub(crate) mod sync_snapshot_ops;
pub(crate) mod sync_worker;
pub(crate) mod services;
pub(crate) mod theme_settings_ops;
pub(crate) mod tree_expansion;
pub(crate) mod tree_interaction;
pub(crate) mod tree_layout_cache;
pub(crate) mod tree_loading_ops;
pub(crate) mod tree_viewport;
pub(crate) mod ui;
pub(crate) mod update;
pub(crate) mod update_book;
pub(crate) mod update_dna;
pub(crate) mod update_explorer;
pub(crate) mod update_media;
pub(crate) mod update_settings;
pub(crate) mod update_sync;
pub(crate) mod update_tree;
pub(crate) mod views;

pub(crate) use input::{GpuiTextInput, GpuiTextInputStyle};

use fs_config::{
    FsConfigForm, FsRuntimeConfig, infer_fs_api_base_url_from_identity_urls,
    read_fs_runtime_config_blocking, write_fs_config_file,
};
use views::data::{
    backup_full_7z_archive, backup_full_zip_archive, ensure_assets_path, restore_full_7z_archive,
    restore_full_zip_archive,
};
use views::sync::parse_generation_input;
use views::tree::{NodePoint, family_level_nodes, layout_from_sources};

pub(crate) const SPINNER_FRAMES: [&str; 4] = ["⟳", "↻", "⟲", "↺"];

pub(crate) fn is_local_person(pid: &str) -> bool {
    pid.starts_with("GED-")
}

pub(crate) const NODE_RADIUS: f32 = 38.0;
pub(crate) const H_SPACING: f32 = 230.0;
pub(crate) const V_SPACING: f32 = 215.0;
/// Base card dimensions (at zoom=1.0). Rendered size scales with zoom.
pub(crate) const CARD_W: f32 = 140.0;
pub(crate) const CARD_H: f32 = 175.0;
/// Distance from the node's world-center (circle center) to the top of the card.
/// = accent_bar(4) + spacer(6) + NODE_RADIUS(38) = 48
pub(crate) const CARD_TOP_OFFSET: f32 = 48.0;
/// Distance from the world-center to the bottom of the card = CARD_H - CARD_TOP_OFFSET.
pub(crate) const CARD_BOT_OFFSET: f32 = CARD_H - CARD_TOP_OFFSET; // 127
pub(crate) const MIN_ZOOM: f32 = 0.35;
pub(crate) const MAX_ZOOM: f32 = 2.8;
pub(crate) const NAME_MAX_CHARS: usize = 40;
pub(crate) const NAME_LINE_CHARS: usize = 20;
pub(crate) const SIDEBAR_WIDTH: f32 = 0.0;
pub(crate) const ZED_MONO_FONT: &str = "SF Mono";
pub(crate) const FS_CONFIG_FILENAME: &str = "env.familysearch.beta";
#[allow(dead_code)] // used only in fs_config tests
pub(crate) const FS_CONFIG_LEGACY_FILENAME: &str = ".env.familysearch.beta";
pub(crate) const FS_DEFAULT_REDIRECT_URI: &str = "http://127.0.0.1:53682/callback";
static TREE_DEBUG_ACTION_SEQ: AtomicUsize = AtomicUsize::new(1);
actions!(
    familybook_app_menu,
    [
        MenuQuit,
        MenuGoExplorer,
        MenuGoTree,
        MenuGoConnections,
        MenuGoHistorical,
        MenuGoMap,
        MenuGoDna,
        MenuGoBook,
        MenuGoSync,
        MenuGoData,
        MenuGoDedupe,
        MenuGoInfo,
        MenuGoSettings,
        MenuReportBug,
        MenuRequestFeature,
        MenuOpenFbook,
        MenuSaveFbook,
        MenuSaveProject,
        MenuNewProject,
        MenuNewProjectFromGedcom,
        MenuNewProjectFromBackup,
        MenuNewProjectFromFamilySearch,
        MenuCloseProject,
        MenuRecentFbooks,
        MenuAbout,
        MenuEditUndo,
        MenuEditRedo,
        MenuEditCut,
        MenuEditCopy,
        MenuEditPaste,
        MenuEditSelectAll,
        MenuExportGedcom,
        MenuExportSqlite,
        MenuExportZip,
        MenuExportTreeSvg,
        MenuExportTreePdf,
        MenuExportDnaAll,
        MenuExportDnaMatches,
        MenuExportDnaSegments,
        MenuExportDnaTraits,
        MenuExportDnaEthnicity,
        MenuImportGedcom,
        MenuImportBackup,
        MenuImportFromFs,
        MenuVerifyDb,
        MenuGoAnniversaries
    ]
);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NoticeLevel {
    Info,
    Error,
}

/// Snapshot of a person's editable fields for undo/redo.
#[derive(Debug, Clone)]
pub(crate) struct PersonEditUndoEntry {
    pub(crate) person_id: String,
    pub(crate) name: Option<String>,
    pub(crate) gender: Option<String>,
    pub(crate) birth_date: Option<String>,
    pub(crate) birth_place: Option<String>,
    pub(crate) death_date: Option<String>,
    pub(crate) death_place: Option<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct Notice {
    pub(crate) level: NoticeLevel,
    pub(crate) message: String,
}

impl Notice {
    fn info(message: impl Into<String>) -> Self {
        Self {
            level: NoticeLevel::Info,
            message: message.into(),
        }
    }

    fn error(message: impl Into<String>) -> Self {
        Self {
            level: NoticeLevel::Error,
            message: message.into(),
        }
    }
}

pub(crate) const ITEMS_PER_PAGE: usize = 30;

// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum View {
    Explorer,
    Tree,
    Connections,
    Dna,
    Historical,
    Dedupe,
    Sync,
    Data,
    Book,
    Info,
    Settings,
    Map,
    Anniversaries,
}

impl View {
    #[allow(dead_code)]
    fn label(self) -> &'static str {
        match self {
            View::Explorer => "People",
            View::Tree => "Tree",
            View::Connections => "Relationship",
            View::Dna => "ADN",
            View::Historical => "Events",
            View::Dedupe => "Duplicates",
            View::Sync => "Sync",
            View::Data => "Data",
            View::Book => "Book",
            View::Info => "Information",
            View::Settings => "Settings",
            View::Map => "Map",
            View::Anniversaries => "Anniversaries",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum SettingsSection {
    #[default]
    General,
    Tree,
    Appearance,
    FamilySearch,
    Actions,
    Events,
}

impl SettingsSection {
    fn index(self) -> usize {
        match self {
            SettingsSection::General => 0,
            SettingsSection::Tree => 1,
            SettingsSection::Appearance => 2,
            SettingsSection::FamilySearch => 3,
            SettingsSection::Actions => 4,
            SettingsSection::Events => 5,
        }
    }

    fn label(self, t: &i18n::Translations) -> &'static str {
        match self {
            SettingsSection::General => t.settings_general,
            SettingsSection::Tree => t.family_tree,
            SettingsSection::Appearance => t.appearance,
            SettingsSection::FamilySearch => t.fs_integration,
            SettingsSection::Actions => t.section_actions,
            SettingsSection::Events => t.section_events,
        }
    }
}

/// Views in keyboard-shortcut order (cmd+1 … cmd+9)
pub(crate) const NAV_VIEWS: [View; 11] = [
    View::Explorer,    // cmd+1
    View::Tree,        // cmd+2
    View::Connections, // cmd+3
    View::Historical,  // cmd+4
    View::Dna,         // cmd+5
    View::Book,        // cmd+6
    View::Sync,        // cmd+7
    View::Data,        // cmd+8
    View::Dedupe,      // cmd+9
    View::Info,
    View::Settings,
];

#[derive(Debug, Clone)]
pub(crate) enum FsAuthEvent {
    Success { username: Option<String> },
    Failed(String),
}

// Re-export state types so sibling modules (which use `use super::*`) can
// continue to access them without changes.
pub(crate) use project_recovery::StartupRecoveryOffer;
pub(crate) use state::connection_state::ConnectionViewState;
pub(crate) use state::dna_state::DnaViewState;
pub(crate) use state::historical_state::HistoricalViewState;
pub(crate) use state::snapshots::{
    FsSessionSnapshot, PeopleLookupSnapshot, PersonDetailSnapshot, SyncSnapshot, TreeLoadSnapshot,
};
pub(crate) use state::sync_state::{FsWorkerMode, SyncLogEntry, SyncViewState};

#[derive(Debug, Clone)]
pub(crate) struct PendingFsAuth {
    pub(crate) config: FsRuntimeConfig,
    pub(crate) pkce: PkceChallenge,
}

/// State for the "Link existing person" panel in the Relationship section.
#[derive(Debug, Clone)]
pub(crate) struct RelLinkMode {
    /// ID of the current person (the one receiving the new link).
    pub current_pid: String,
    /// Type of link to create: "parent", "spouse", "child".
    pub link_type: String,
    /// Etiqueta legible para el encabezado del panel.
    pub link_type_label: String,
}

/// Inline validation state for the person edit form.
#[derive(Debug, Clone, Default)]
pub(crate) struct PersonEditValidation {
    pub blocking: Vec<String>,
    pub warnings: Vec<String>,
}

/// Sub-struct holding all person-edit-form state.
#[derive(Debug)]
pub(crate) struct PersonEditState {
    pub(crate) mode: bool,
    pub(crate) input_name: Entity<GpuiTextInput>,
    /// Separate given-name field (FamilySearch-style name parts).
    pub(crate) input_given_name: Entity<GpuiTextInput>,
    /// Separate surname field.
    pub(crate) input_surname: Entity<GpuiTextInput>,
    pub(crate) gender: String,
    pub(crate) input_birth_date: Entity<GpuiTextInput>,
    pub(crate) input_birth_place: Entity<GpuiTextInput>,
    pub(crate) input_death_date: Entity<GpuiTextInput>,
    pub(crate) input_death_place: Entity<GpuiTextInput>,
    pub(crate) validation: PersonEditValidation,
    pub(crate) auto_edit_after_load: bool,
}

/// Sub-struct holding rel-link (link existing person) state.
#[derive(Debug)]
pub(crate) struct RelLinkState {
    pub(crate) mode: Option<RelLinkMode>,
    pub(crate) input: Entity<GpuiTextInput>,
}

#[derive(Debug, Clone)]
pub(crate) enum PendingProjectAction {
    OpenProject {
        project_path: PathBuf,
    },
    NewEmptyProject {
        project_path: PathBuf,
    },
    NewProjectFromGedcom {
        project_path: PathBuf,
        gedcom_path: PathBuf,
    },
    NewProjectFromBackup {
        project_path: PathBuf,
        backup_path: PathBuf,
    },
    CloseProject,
    QuitApp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum ProjectSaveState {
    #[default]
    Idle,
    Saving,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ProjectSaveRequestKind {
    Save,
    Export,
}

#[derive(Debug, Clone)]
pub(crate) struct PendingProjectSave {
    pub(crate) path: PathBuf,
    pub(crate) kind: ProjectSaveRequestKind,
}

/// Holds parsed GEDCOM data + preview waiting for user confirmation before
/// the actual DB import is performed (F26).
#[derive(Debug, Clone)]
pub(crate) struct GedcomPendingImport {
    pub(crate) gedcom_path: PathBuf,
    pub(crate) project_path: PathBuf,
    pub(crate) source_label: String,
    pub(crate) preview: familybook::gedcom::importer::GedcomPreview,
}

#[allow(dead_code)]
pub(crate) struct GpuiRoot {
    // ─── Core / infrastructure ──────────────────────────────────────────────
    pub(crate) db_path: PathBuf,
    pub(crate) assets_path: PathBuf,
    pub(crate) scroll_handle: ScrollHandle,
    pub(crate) sync_log_scroll_handle: UniformListScrollHandle,
    pub(crate) notice: Option<Notice>,
    pub(crate) workspace_active: bool,
    pub(crate) active_view: View,
    pub(crate) search_input: Entity<GpuiTextInput>,
    pub(crate) tree_search_input: Entity<GpuiTextInput>,
    pub(crate) global_search_input: Entity<GpuiTextInput>,
    /// Map view filter: 0 = both birth+death, 1 = birth only, 2 = death only.
    pub(crate) map_filter: u8,
    /// Cached place data for the map view. Loaded lazily on first visit.
    pub(crate) map_people: Vec<familybook::db::people::PersonMapRow>,
    pub(crate) map_people_loaded: bool,
    /// In-memory geocache: normalized lookup key → (lat, lon).
    pub(crate) map_geocache: std::collections::HashMap<String, (f32, f32)>,
    /// Number of places still being geocoded (for progress display).
    pub(crate) map_geocoding_total: usize,
    pub(crate) map_geocoding_done: usize,
    pub(crate) map_geocoding_running: bool,
    /// A map-affecting data change happened while geocoding was still running.
    pub(crate) map_geocoding_refresh_pending: bool,
    /// ScrollHandle used to track the map viewport bounds in window space.
    pub(crate) map_scroll_handle: ScrollHandle,
    /// Pre-computed pin list: (person_id, lat, lon, is_birth).
    /// Rebuilt only when map_people or map_geocache changes — never per-frame.
    pub(crate) map_pins_all: Vec<(String, f32, f32, bool)>,
    /// Pre-rasterized RGBA world map image for current theme (generated once on background).
    /// Using img() element avoids per-zoom SVG rasterization entirely.
    pub(crate) map_world_image: Option<std::sync::Arc<gpui::RenderImage>>,
    pub(crate) map_world_image_theme: Option<crate::gui::theme::ThemeMode>,
    pub(crate) map_world_image_scale: u32,   // pixel scale used for current image
    pub(crate) map_world_image_loading: bool,
    /// Zoom level: 1.0 = full world, higher = zoomed in.
    pub(crate) map_zoom: f32,
    /// Pan offset in pixels at zoom=1.
    pub(crate) map_pan_x: f32,
    pub(crate) map_pan_y: f32,
    /// Drag state for map panning.
    pub(crate) map_drag_last: Option<gpui::Point<gpui::Pixels>>,
    /// Hovered pin person_id for tooltip display.
    pub(crate) map_hovered_person_id: Option<String>,
    pub(crate) settings_search_input: Entity<GpuiTextInput>,
    pub(crate) person_edit_undo_stack: Vec<PersonEditUndoEntry>,
    pub(crate) person_edit_redo_stack: Vec<PersonEditUndoEntry>,
    pub(crate) auto_backup_restore_confirm: Option<PathBuf>,
    pub(crate) startup_recovery_offer: Option<StartupRecoveryOffer>,

    // ─── UI layout / overlay state ─────────────────────────────────────────────
    pub(crate) layout: state::layout_state::LayoutState,

    // ─── Feature-area sub-structs ────────────────────────────────────────────
    pub(crate) tree: state::tree_state::TreeState,
    pub(crate) explorer: state::explorer_state::ExplorerState,
    pub(crate) fs: state::fs_state::FsState,

    // ─── Existing sub-structs (kept as-is) ──────────────────────────────────
    pub(crate) historical: HistoricalViewState,
    pub(crate) sync: SyncViewState,
    pub(crate) dna: DnaViewState,
    pub(crate) conn: ConnectionViewState,

    // ─── Rel-link (link existing person panel) ───────────────────────────────
    pub(crate) rel_link: RelLinkState,

    // ─── Dedupe ──────────────────────────────────────────────────────────────
    pub(crate) dedupe_candidates: Vec<DupeCandidate>,
    pub(crate) dedupe_page: usize,
    pub(crate) dedupe_loaded: bool,
    pub(crate) dedupe_loading: bool,

    // ─── Status (Info view) ──────────────────────────────────────────────────
    pub(crate) db_status: Option<StatusPayload>,
    pub(crate) db_status_loading: bool,
    pub(crate) extended_stats: Option<familybook::db::status::ExtendedDbStats>,
    pub(crate) extended_stats_loading: bool,

    // ─── Book (Fase 25 + F1 config + F7 progress) ───────────────────────────
    pub(crate) book_markdown: Option<String>,
    pub(crate) book_loaded: bool,
    pub(crate) book_loading: bool,
    pub(crate) book_config: state::book_state::BookConfig,
    pub(crate) book_progress: state::book_state::BookGenerationProgress,
    pub(crate) book_result: Option<state::book_state::BookGenerationResult>,
    pub(crate) book_open_combo: state::book_state::BookCombo,
    /// Path elegido antes de iniciar la generación — exportación automática al terminar.
    pub(crate) book_export_path: Option<std::path::PathBuf>,

    // ─── FBook I/O ───────────────────────────────────────────────────────────
    pub(crate) fbook_busy: bool,
    pub(crate) current_fbook_path: Option<std::path::PathBuf>,
    /// True when the workspace has unsaved changes relative to current_fbook_path.
    /// Cleared on successful save/open; set on any write operation.
    pub(crate) project_dirty: bool,
    pub(crate) project_save_state: ProjectSaveState,
    pub(crate) project_dirty_seq: u64,
    pub(crate) project_saved_seq: u64,
    pub(crate) project_active_save_seq: Option<u64>,
    pub(crate) pending_project_save: Option<PendingProjectSave>,
    pub(crate) workspace_recovery_mode: bool,
    /// When true, automatically reopen the last used .fbook project on app launch.
    pub(crate) reopen_last_project: bool,

    // ─── Events settings ─────────────────────────────────────────────────────
    /// Wikipedia domain used for historical events API (default: "wikipedia.org").
    pub(crate) events_wiki_domain: String,
    /// Text input bound to events_wiki_domain in the settings panel.
    pub(crate) settings_events_domain_input: Entity<GpuiTextInput>,

    // ─── Theme ───────────────────────────────────────────────────────────────
    pub(crate) theme: crate::gui::theme::AppTheme,

    // ─── Language ────────────────────────────────────────────────────────────
    pub(crate) lang: i18n::Lang,

    // ─── Person ID tooltip ───────────────────────────────────────────────────

    // ─── Recent projects modal ───────────────────────────────────────────────
    pub(crate) pending_project_action: Option<PendingProjectAction>,
    pub(crate) continue_pending_project_action_after_save: bool,

    // ─── GEDCOM import preview (F26) ─────────────────────────────────────────
    pub(crate) gedcom_pending_import: Option<GedcomPendingImport>,
    /// Per-conflict resolution choices: xref → ConflictResolution.
    pub(crate) gedcom_conflict_resolutions:
        std::collections::HashMap<String, familybook::gedcom::importer::ConflictResolution>,

    // ─── Anniversaries (F28) ─────────────────────────────────────────────────
    pub(crate) anniversaries: Vec<familybook::db::anniversaries::AnniversaryEntry>,
    pub(crate) anniversaries_loaded: bool,
    pub(crate) anniversaries_loading: bool,
    /// How many days ahead to show (7, 30, 90).
    pub(crate) anniversaries_window: u32,
}

impl GpuiRoot {
    fn new(
        db_path: PathBuf,
        assets_path: PathBuf,
        startup_error: Option<String>,
        initial_lang: i18n::Lang,
        cx: &mut Context<Self>,
    ) -> Self {
        let search_input = cx.new(|cx| GpuiTextInput::new(cx, "Search person..."));
        let tree_search_input = cx.new(|cx| GpuiTextInput::new(cx, "Search root by name or ID"));
        let global_search_input = cx.new(|cx| GpuiTextInput::new(cx, "Buscar persona…"));
        let settings_search_input = cx.new(|cx| {
            GpuiTextInput::new(cx, "Buscar en configuración…")
                .with_style(GpuiTextInputStyle::SettingsSearch)
                .with_max_width(None)
        });

        let settings_events_domain_input =
            cx.new(|cx| GpuiTextInput::new(cx, "wikipedia.org"));

        let explorer = state::explorer_state::ExplorerState::new(cx);
        let fs = state::fs_state::FsState::new(cx);
        let sync = SyncViewState::new(cx);
        let dna = DnaViewState::new(cx);
        let historical = HistoricalViewState::new(cx, initial_lang.code());
        let conn = ConnectionViewState::new(cx);

        let mut this = Self {
            db_path,
            assets_path,
            scroll_handle: ScrollHandle::new(),
            sync_log_scroll_handle: UniformListScrollHandle::new(),
            notice: startup_error.map(Notice::error),
            workspace_active: false,
            active_view: View::Explorer,
            search_input,
            tree_search_input,
            global_search_input,
            map_filter: 0,
            map_people: Vec::new(),
            map_people_loaded: false,
            map_geocache: std::collections::HashMap::new(),
            map_geocoding_total: 0,
            map_geocoding_done: 0,
            map_geocoding_running: false,
            map_geocoding_refresh_pending: false,
            map_zoom: 1.0,
            map_scroll_handle: ScrollHandle::new(),
            map_pins_all: Vec::new(),
            map_world_image: None,
            map_world_image_theme: None,
            map_world_image_scale: 0,
            map_world_image_loading: false,
            map_pan_x: 0.0,
            map_pan_y: 0.0,
            map_drag_last: None,
            map_hovered_person_id: None,
            settings_search_input,
            person_edit_undo_stack: Vec::new(),
            person_edit_redo_stack: Vec::new(),
            auto_backup_restore_confirm: None,
            startup_recovery_offer: None,
            layout: state::layout_state::LayoutState::default(),
            tree: state::tree_state::TreeState::new(),
            explorer,
            fs,
            historical,
            sync,
            dna,
            conn,
            rel_link: RelLinkState {
                mode: None,
                input: cx.new(|cx| GpuiTextInput::new(cx, "Search by name...")),
            },
            dedupe_candidates: Vec::new(),
            dedupe_page: 0,
            dedupe_loaded: false,
            dedupe_loading: false,
            db_status: None,
            db_status_loading: false,
            extended_stats: None,
            extended_stats_loading: false,
            book_markdown: None,
            book_loaded: false,
            book_loading: false,
            book_config: state::book_state::BookConfig::default(),
            book_progress: state::book_state::BookGenerationProgress::default(),
            book_result: None,
            book_open_combo: state::book_state::BookCombo::None,
            book_export_path: None,
            fbook_busy: false,
            current_fbook_path: None,
            project_dirty: false,
            project_save_state: ProjectSaveState::Idle,
            project_dirty_seq: 0,
            project_saved_seq: 0,
            project_active_save_seq: None,
            pending_project_save: None,
            workspace_recovery_mode: false,
            reopen_last_project: false,
            events_wiki_domain: "wikipedia.org".to_string(),
            settings_events_domain_input,
            theme: crate::gui::theme::AppTheme::new(crate::gui::theme::ThemeMode::Dark),
            lang: initial_lang,
            pending_project_action: None,
            continue_pending_project_action_after_save: false,
            gedcom_pending_import: None,
            gedcom_conflict_resolutions: std::collections::HashMap::new(),
            anniversaries: Vec::new(),
            anniversaries_loaded: false,
            anniversaries_loading: false,
            anniversaries_window: 30,
        };

        cx.set_global(crate::gui::theme::ThemeMode::Dark);
        cx.set_global(this.theme.clone());

        if let Err(err) = ensure_assets_path(&this.assets_path) {
            this.notice = Some(Notice::error(format!("prepare assets: {err:#}")));
        }

        if !this.explorer.root_person_id.trim().is_empty() {
            let root = this.explorer.root_person_id.clone();
            this.sync.input_root.update(cx, |input, _| {
                input.set_content(root);
            });
        }

        this.sync_settings_input_placeholders(cx);

        // Load reopen_last_project preference from DB.
        if let Ok(conn) = db::open_connection(&this.db_path) {
            if let Ok(Some(val)) = familybook::db::metadata::get(&conn, "reopen_last_project") {
                this.reopen_last_project = val == "1";
            }
            // Load events settings (wiki domain + preferred language).
            if let Ok(Some(domain)) = familybook::db::metadata::get(&conn, "events_wiki_domain") {
                if !domain.trim().is_empty() {
                    this.events_wiki_domain = domain.clone();
                    this.settings_events_domain_input.update(cx, |input, _| {
                        input.set_content(domain);
                    });
                }
            }
            if let Ok(Some(wiki_lang)) = familybook::db::metadata::get(&conn, "events_wiki_lang") {
                if !wiki_lang.trim().is_empty() {
                    this.historical.wiki_lang = wiki_lang;
                }
            }
        }

        this.startup_recovery_offer =
            project_recovery::detect_startup_recovery_offer(&this.db_path);

        // If the preference is set, auto-open the last known project path.
        if this.startup_recovery_offer.is_none() && this.reopen_last_project {
            let startup_path = db::open_connection(&this.db_path)
                .ok()
                .and_then(|conn| {
                    familybook::db::metadata::get(&conn, "last_open_project_path").ok()
                })
                .flatten()
                .map(PathBuf::from)
                .filter(|path| path.exists())
                .or_else(|| recent_files::load_recent().into_iter().next());
            if let Some(recent_path) = startup_path {
                let entity = cx.entity();
                cx.defer(move |cx| {
                    let _ = entity.update(cx, |this, cx| {
                        this.handle_message(messages::ProjectMsg::OpenRecentFbook(recent_path), cx);
                    });
                });
            }
        }

        // Run DB repair passes in the background so they never block the main thread.
        let repair_db_path = this.db_path.clone();
        cx.background_executor()
            .spawn(async move {
                if let Err(e) = familybook::db::run_startup_repairs(&repair_db_path) {
                    log::warn!("startup repairs failed (non-fatal): {e:#}");
                }
            })
            .detach();

        // Pre-rasterize the world map so it's ready before the user opens the map screen.
        let entity = cx.entity();
        cx.defer(move |cx| {
            let _ = entity.update(cx, |this, cx| {
                this.warmup_map_image(cx);
            });
        });

        this
    }

    fn set_error(&mut self, message: impl Into<String>) {
        self.notice = Some(Notice::error(message));
    }

    fn set_info(&mut self, message: impl Into<String>) {
        self.notice = Some(Notice::info(message));
    }

    fn persist_project_dirty_flag(&self, dirty: bool) {
        let Ok(conn) = db::open_connection(&self.db_path) else {
            return;
        };
        let value = if dirty { "1" } else { "0" };
        if let Err(e) = familybook::db::metadata::set(&conn, "workspace_project_dirty", value) {
            log::warn!("failed to persist project dirty flag: {e:#}");
        }
    }

    pub(crate) fn mark_project_dirty(&mut self) {
        let transitioned_to_dirty = !self.project_dirty;
        self.project_dirty = true;
        self.project_dirty_seq = self.project_dirty_seq.saturating_add(1);
        if transitioned_to_dirty {
            self.persist_project_dirty_flag(true);
        }
    }

    pub(crate) fn mark_project_clean(&mut self) {
        self.project_dirty = false;
        self.project_save_state = ProjectSaveState::Idle;
        self.project_saved_seq = self.project_dirty_seq;
        self.project_active_save_seq = None;
        self.pending_project_save = None;
        self.persist_project_dirty_flag(false);
    }

    pub(crate) fn mark_project_save_started(&mut self) {
        self.project_save_state = ProjectSaveState::Saving;
    }

    pub(crate) fn mark_project_save_failed(&mut self) {
        self.project_save_state = ProjectSaveState::Failed;
        self.project_active_save_seq = None;
    }

    pub(crate) fn begin_project_save_seq(&mut self) -> u64 {
        let seq = self.project_dirty_seq;
        self.project_active_save_seq = Some(seq);
        self.mark_project_save_started();
        seq
    }

    pub(crate) fn queue_project_save(&mut self, path: PathBuf, kind: ProjectSaveRequestKind) {
        self.pending_project_save = Some(PendingProjectSave { path, kind });
    }

    pub(crate) fn take_pending_project_save(&mut self) -> Option<PendingProjectSave> {
        self.pending_project_save.take()
    }

    pub(crate) fn finish_project_save_seq(&mut self, saved_seq: u64) -> bool {
        self.project_active_save_seq = None;
        self.project_saved_seq = saved_seq;
        let is_clean = self.project_dirty_seq <= saved_seq;
        self.project_dirty = !is_clean;
        self.project_save_state = ProjectSaveState::Idle;
        self.persist_project_dirty_flag(self.project_dirty);
        is_clean
    }

    pub(crate) fn persist_last_open_project_path(&self, path: Option<&Path>) {
        let Ok(conn) = db::open_connection(&self.db_path) else {
            return;
        };
        let value = path
            .and_then(|path| path.to_str())
            .map(str::trim)
            .unwrap_or("");
        if let Err(e) = familybook::db::metadata::set(&conn, "last_open_project_path", value) {
            log::warn!("failed to persist last open project path: {e:#}");
        }
    }

    pub(crate) fn activate_workspace(&mut self, active_view: View) {
        self.workspace_active = true;
        self.active_view = active_view;
    }

    pub(crate) fn debug_tree_action(&self, action: impl Into<String>) {
        #[cfg(debug_assertions)]
        {
            let seq = TREE_DEBUG_ACTION_SEQ.fetch_add(1, Ordering::Relaxed);
            let action = action.into();
            let root = if self.explorer.root_person_id.trim().is_empty() {
                "-".to_string()
            } else {
                self.explorer.root_person_id.clone()
            };
            let selected = self
                .explorer
                .selected_person_id
                .as_deref()
                .unwrap_or("-")
                .to_string();
            let active_root_spouse = self.tree.active_spouse_id.as_deref().unwrap_or("-");
            let node_menu = self.tree.node_spouse_menu_open.as_deref().unwrap_or("-");
            let expanded_spouses = Self::debug_tree_id_set(&self.tree.expanded_spouses);
            let expanded_ancestors = Self::debug_tree_id_set(&self.tree.expanded_ancestors);
            let expanded_children = Self::debug_tree_id_set(&self.tree.expanded_children_nodes);
            let expanded_siblings = Self::debug_tree_id_set(&self.tree.expanded_siblings);
            let spouses_cache = Self::debug_tree_spouse_cache(&self.tree.spouses_cache);
            let couple_children =
                Self::debug_tree_couple_children(&self.tree.couple_children_cache);

            eprintln!(
                "[tree-debug #{seq:04}] {action} | root={root} selected={selected} active_root_spouse={active_root_spouse} node_menu={node_menu} expanded_spouses={expanded_spouses} spouses_cache={spouses_cache} couple_children={couple_children} expanded_ancestors={expanded_ancestors} expanded_children={expanded_children} expanded_siblings={expanded_siblings}"
            );
        }
    }

    fn debug_tree_id_set(ids: &std::collections::HashSet<String>) -> String {
        let mut entries: Vec<String> = ids.iter().cloned().collect();
        entries.sort();
        format!("[{}]", entries.join(","))
    }

    fn debug_tree_spouse_cache(
        cache: &std::collections::HashMap<String, Vec<familybook::db::tree::PersonSummary>>,
    ) -> String {
        let mut entries: Vec<String> = cache
            .iter()
            .map(|(anchor_id, spouses)| {
                let mut spouse_ids: Vec<String> = spouses
                    .iter()
                    .map(|spouse| spouse.person_id.clone())
                    .collect();
                spouse_ids.sort();
                format!("{anchor_id}->{}", spouse_ids.join("+"))
            })
            .collect();
        entries.sort();
        format!("[{}]", entries.join(","))
    }

    fn debug_tree_couple_children(
        cache: &std::collections::HashMap<
            String,
            std::collections::HashMap<String, Vec<familybook::db::tree::PersonSummary>>,
        >,
    ) -> String {
        let mut entries: Vec<String> = cache
            .iter()
            .map(|(anchor_id, spouses)| {
                let mut spouse_entries: Vec<String> = spouses
                    .iter()
                    .map(|(spouse_id, children)| format!("{spouse_id}:{}", children.len()))
                    .collect();
                spouse_entries.sort();
                format!("{anchor_id}->{}", spouse_entries.join("+"))
            })
            .collect();
        entries.sort();
        format!("[{}]", entries.join(","))
    }
}
