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
    Window, actions, div, prelude::*, px, rgb,
};

use tokio_util::sync::CancellationToken;

pub(crate) mod actions;
pub mod app_wiring;
pub(crate) mod keyboard;
pub(crate) use app_wiring::shared_worker_runtime;
pub use app_wiring::{run, run_with_error};
pub(crate) mod backup_import_ops;
pub(crate) mod backup_ops;
pub(crate) mod book_dna_ops;
pub(crate) mod dedupe_ops;
pub(crate) mod dna_ops;
pub(crate) mod fs_auth;
pub(crate) mod fs_auth_events;
pub(crate) mod fs_config;
pub(crate) mod fs_settings;
pub(crate) mod historical_edit_ops;
pub(crate) mod historical_ops;
pub(crate) mod link_ops;
pub(crate) mod i18n;
pub(crate) mod input;
pub(crate) mod input_element;
pub(crate) mod messages;
pub(crate) mod people_lookup_ops;
pub(crate) mod person_edit_ops;
pub(crate) mod person_link_ops;
pub(crate) mod person_ops;
pub(crate) mod recent_files;
pub(crate) mod render;
pub(crate) mod state;
pub(crate) mod status_connection_ops;
pub(crate) mod sync_snapshot_ops;
pub(crate) mod sync_worker;
pub(crate) mod theme_settings_ops;
pub(crate) mod tree_expansion;
pub(crate) mod tree_interaction;
pub(crate) mod tree_loading_ops;
pub(crate) mod tree_viewport;
pub(crate) mod ui;
pub(crate) mod update;
pub(crate) mod views;

pub(crate) use input::GpuiTextInput;

use fs_config::{
    FsConfigForm, FsRuntimeConfig, infer_fs_api_base_url_from_identity_urls,
    read_fs_runtime_config_blocking, write_fs_config_file,
};
use views::data::{
    backup_full_7z_archive, backup_full_zip_archive, ensure_assets_path, import_sqlite_from_7z,
    import_sqlite_from_zip, restore_full_zip_archive,
};
use views::sync::parse_generation_input;
use views::tree::{NodePoint, family_level_nodes, layout_from_sources, pick_save_path};

pub(crate) const SPINNER_FRAMES: [&str; 4] = ["⟳", "↻", "⟲", "↺"];

pub(crate) fn is_local_person(pid: &str) -> bool {
    pid.starts_with("GED-")
}

pub(crate) const NODE_RADIUS: f32 = 38.0;
pub(crate) const H_SPACING: f32 = 230.0;
pub(crate) const V_SPACING: f32 = 215.0;
/// Base card dimensions (at zoom=1.0). Rendered size scales with zoom.
pub(crate) const CARD_W: f32 = 140.0;
pub(crate) const CARD_H: f32 = 190.0;
/// Distance from the node's world-center (circle center) to the top of the card.
/// = accent_bar(4) + spacer(6) + NODE_RADIUS(38) = 48
pub(crate) const CARD_TOP_OFFSET: f32 = 48.0;
/// Distance from the world-center to the bottom of the card = CARD_H - CARD_TOP_OFFSET.
pub(crate) const CARD_BOT_OFFSET: f32 = CARD_H - CARD_TOP_OFFSET; // 142
pub(crate) const MIN_ZOOM: f32 = 0.35;
pub(crate) const MAX_ZOOM: f32 = 2.8;
pub(crate) const NAME_MAX_CHARS: usize = 36;
pub(crate) const NAME_LINE_CHARS: usize = 18;
pub(crate) const SIDEBAR_WIDTH: f32 = 0.0;
pub(crate) const ZED_UI_FONT: &str = "SF Pro Text";
pub(crate) const ZED_MONO_FONT: &str = "SF Mono";
pub(crate) const FS_CONFIG_FILENAME: &str = "env.familysearch.beta";
#[allow(dead_code)] // used only in fs_config tests
pub(crate) const FS_CONFIG_LEGACY_FILENAME: &str = ".env.familysearch.beta";
pub(crate) const FS_DEFAULT_REDIRECT_URI: &str = "http://127.0.0.1:53682/callback";
actions!(
    familybook_app_menu,
    [
        MenuQuit,
        MenuGoExplorer,
        MenuGoTree,
        MenuGoConnections,
        MenuGoHistorical,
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
        MenuCloseProject,
        MenuRecentFbooks
    ]
);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NoticeLevel {
    Info,
    Error,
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

#[derive(Debug)]
pub(crate) struct GpuiRoot {
    // ─── Core / infrastructure ──────────────────────────────────────────────
    pub(crate) db_path: PathBuf,
    pub(crate) assets_path: PathBuf,
    pub(crate) scroll_handle: ScrollHandle,
    pub(crate) sync_log_scroll_handle: UniformListScrollHandle,
    pub(crate) notice: Option<Notice>,
    pub(crate) active_view: View,
    pub(crate) search_input: Entity<GpuiTextInput>,
    pub(crate) tree_search_input: Entity<GpuiTextInput>,
    pub(crate) global_search_open: bool,
    pub(crate) global_search_input: Entity<GpuiTextInput>,
    pub(crate) auto_backup_restore_confirm: Option<PathBuf>,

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

    // ─── Book ────────────────────────────────────────────────────────────────
    pub(crate) book_markdown: Option<String>,
    pub(crate) book_loaded: bool,
    pub(crate) book_loading: bool,

    // ─── FBook I/O ───────────────────────────────────────────────────────────
    pub(crate) fbook_busy: bool,
    pub(crate) current_fbook_path: Option<std::path::PathBuf>,

    // ─── Theme ───────────────────────────────────────────────────────────────
    pub(crate) theme: crate::gui::theme::AppTheme,
    pub(crate) theme_combo_open: bool,

    // ─── Language ────────────────────────────────────────────────────────────
    pub(crate) lang: i18n::Lang,
    pub(crate) lang_combo_open: bool,

    // ─── Person ID tooltip ───────────────────────────────────────────────────
    pub(crate) person_id_tooltip: Option<String>,
    pub(crate) person_id_tooltip_copied: Option<String>,

    // ─── Recent projects modal ───────────────────────────────────────────────
    pub(crate) showing_recent_fbooks: bool,
    pub(crate) confirm_close_project: bool,
}

impl GpuiRoot {
    fn new(
        db_path: PathBuf,
        assets_path: PathBuf,
        startup_error: Option<String>,
        cx: &mut Context<Self>,
    ) -> Self {
        // Load persisted language preference from DB metadata.
        let initial_lang = db::open_connection(&db_path)
            .ok()
            .and_then(|conn| db::metadata::get(&conn, "ui_lang").ok().flatten())
            .map(|code| i18n::Lang::from_code(&code))
            .unwrap_or_default();

        let search_input = cx.new(|cx| GpuiTextInput::new(cx, "Search person..."));
        let tree_search_input = cx.new(|cx| GpuiTextInput::new(cx, "Search root by name or ID"));
        let global_search_input = cx.new(|cx| GpuiTextInput::new(cx, "Buscar persona…"));

        let explorer = state::explorer_state::ExplorerState::new(cx);
        let fs = state::fs_state::FsState::new(cx);
        let sync = SyncViewState::new(cx);
        let dna = DnaViewState::new(cx);
        let historical = HistoricalViewState::new(cx);
        let conn = ConnectionViewState::new(cx);

        let mut this = Self {
            db_path,
            assets_path,
            scroll_handle: ScrollHandle::new(),
            sync_log_scroll_handle: UniformListScrollHandle::new(),
            notice: startup_error.map(Notice::error),
            active_view: View::Explorer,
            search_input,
            tree_search_input,
            global_search_open: false,
            global_search_input,
            auto_backup_restore_confirm: None,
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
            book_markdown: None,
            book_loaded: false,
            book_loading: false,
            fbook_busy: false,
            current_fbook_path: None,
            theme: crate::gui::theme::AppTheme::new(crate::gui::theme::ThemeMode::Dark),
            theme_combo_open: false,
            lang: initial_lang,
            lang_combo_open: false,
            person_id_tooltip: None,
            person_id_tooltip_copied: None,
            showing_recent_fbooks: false,
            confirm_close_project: false,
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
        this.load_people_lookup_async(true, cx);

        this
    }

    fn set_error(&mut self, message: impl Into<String>) {
        self.notice = Some(Notice::error(message));
    }

    fn set_info(&mut self, message: impl Into<String>) {
        self.notice = Some(Notice::info(message));
    }
}
