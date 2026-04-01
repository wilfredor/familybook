pub mod theme;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver as StdReceiver, TryRecvError};
use std::time::Duration;

use anyhow::{Context as AnyhowContext, Result, anyhow};
use familybook::db;
use familybook::db::dedupe::DupeCandidate;
use familybook::db::events::HistoricalEvent;
use familybook::db::people::PersonLookupRow;
use familybook::db::person_detail::PersonDetail;
use familybook::db::status::StatusPayload;
use familybook::db::tree::{FamilyTree, PedigreeTree};
use familybook::domain::relationship::{RelationshipDraft, RelationshipType};
use familybook::sync::familysearch::FamilySearchClient;
use familybook::sync::oauth::{OAuthCallback, PkceChallenge, parse_oauth_callback_input};
use familybook::sync::queue::SyncProgressEvent;
use familybook::sync::tree_import::TreeImportRequest;
use gpui::{
    Context, Entity, FontWeight,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Render,
    ScrollDelta, ScrollHandle, ScrollWheelEvent, SharedString,
    UniformListScrollHandle, Window, actions, div,
    prelude::*, px, rgb,
};

use tokio_util::sync::CancellationToken;

pub mod app_wiring;
pub(crate) mod keyboard;
pub use app_wiring::{run, run_with_error};
pub(crate) use app_wiring::shared_worker_runtime;
pub(crate) mod i18n;
pub(crate) mod input;
pub(crate) mod sync_worker;
pub(crate) mod person_ops;
pub(crate) mod historical_ops;
pub(crate) mod fs_auth;
pub(crate) mod tree_interaction;
pub(crate) mod ui;
pub(crate) mod views;
pub(crate) mod render;
pub(crate) mod backup_ops;
pub(crate) mod dna_ops;
pub(crate) mod people_lookup_ops;
pub(crate) mod tree_loading_ops;
pub(crate) mod dedupe_ops;
pub(crate) mod status_connection_ops;
pub(crate) mod book_dna_ops;
pub(crate) mod theme_settings_ops;
pub(crate) mod messages;
pub(crate) mod update;
pub(crate) mod state;

pub(crate) use input::GpuiTextInput;

use views::data::{
    backup_full_7z_archive, backup_full_zip_archive, ensure_assets_path, import_sqlite_from_7z,
    import_sqlite_from_zip, restore_full_zip_archive,
};
use views::settings::{
    FsConfigForm, FsRuntimeConfig, infer_fs_api_base_url_from_identity_urls,
    read_fs_runtime_config_blocking, write_fs_config_file,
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
/// Fixed card dimensions (screen pixels, independent of zoom).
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
        MenuRequestFeature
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FsWorkerMode {
    Sync,
    ImportTree,
    StubSync,
}

#[derive(Debug, Clone)]
pub(crate) struct SyncLogEntry {
    pub(crate) id: u64,
    pub(crate) summary: String,
}

#[derive(Debug, Clone)]
pub(crate) enum FsAuthEvent {
    Success { username: Option<String> },
    Failed(String),
}

#[derive(Debug, Clone)]
pub(crate) struct PeopleLookupSnapshot {
    people: Vec<PersonLookupRow>,
    root_person_id: Option<String>,
}

#[derive(Debug)]
pub(crate) struct TreeLoadSnapshot {
    root_person_id: String,
    family_tree: Option<Arc<FamilyTree>>,
    pedigree: Option<Arc<PedigreeTree>>,
}

#[derive(Debug)]
pub(crate) struct SyncSnapshot {
    runs: Vec<familybook::db::sync::SyncRun>,
    queue_count: usize,
    stub_count: i64,
    fs_connected: bool,
    fs_username: Option<String>,
}

#[derive(Debug)]
pub(crate) struct PersonDetailSnapshot {
    detail: Option<Arc<PersonDetail>>,
    media: Vec<familybook::db::media::MediaItemRow>,
    notes: Vec<familybook::db::media::PersonNoteRow>,
    sources: Vec<familybook::db::media::PersonSourceRow>,
    memories: Vec<familybook::db::media::PersonMemoryRow>,
    timeline: Vec<familybook::db::timeline::TimelineEntry>,
}

#[derive(Debug)]
pub(crate) struct FsSessionSnapshot {
    token: Option<String>,
    username: Option<String>,
}

impl FsSessionSnapshot {
    pub(crate) fn is_connected(&self) -> bool {
        self.token
            .as_deref()
            .map(str::trim)
            .is_some_and(|value| !value.is_empty())
    }
}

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

/// Sub-struct holding sync-view state.
#[derive(Debug)]
pub(crate) struct SyncViewState {
    pub(crate) runs: Vec<familybook::db::sync::SyncRun>,
    pub(crate) queue_count: usize,
    pub(crate) stub_count: i64,
    pub(crate) loaded: bool,
    pub(crate) loading: bool,
    pub(crate) running: bool,
    pub(crate) syncing_person_ids: std::collections::HashSet<String>,
    pub(crate) worker_mode: Option<FsWorkerMode>,
    pub(crate) progress_completed: u32,
    pub(crate) progress_total: u32,
    pub(crate) progress_detail: String,
    pub(crate) log: Vec<SyncLogEntry>,
    pub(crate) log_next_id: u64,
    pub(crate) log_autoscroll: bool,
    pub(crate) progress_rx: Option<StdReceiver<SyncProgressEvent>>,
    pub(crate) cancel_token: Option<CancellationToken>,
    pub(crate) poller_running: bool,
    pub(crate) input_root: Entity<GpuiTextInput>,
    pub(crate) input_ancestors: Entity<GpuiTextInput>,
    pub(crate) input_collateral: Entity<GpuiTextInput>,
    pub(crate) input_descendants: Entity<GpuiTextInput>,
}

/// Sub-struct holding DNA-view state.
#[derive(Debug)]
pub(crate) struct DnaViewState {
    pub(crate) person_id: Option<String>,
    pub(crate) person_picker_open: bool,
    pub(crate) person_search: Entity<GpuiTextInput>,
    pub(crate) summary: Option<familybook::db::dna::DnaSummary>,
    pub(crate) ethnicity: Option<familybook::db::dna::DnaEthnicityResponse>,
    pub(crate) matches: Option<familybook::db::dna::DnaMatchesResponse>,
    pub(crate) painter: Option<familybook::db::dna::DnaPainterResponse>,
    pub(crate) haplogroups: Option<familybook::db::dna::DnaHaplogroupsResponse>,
    pub(crate) traits: Option<familybook::db::dna::DnaTraitsResponse>,
    pub(crate) tab: u8,
    pub(crate) loaded: bool,
    pub(crate) loading: bool,
}

/// Sub-struct holding historical-view state.
#[derive(Debug)]
pub(crate) struct HistoricalViewState {
    pub(crate) events: Vec<HistoricalEvent>,
    pub(crate) page: usize,
    pub(crate) loaded: bool,
    pub(crate) loading: bool,
    pub(crate) form_show: bool,
    pub(crate) form_scope: String,
    pub(crate) input_title: Entity<GpuiTextInput>,
    pub(crate) input_start_year: Entity<GpuiTextInput>,
    pub(crate) input_end_year: Entity<GpuiTextInput>,
    pub(crate) input_desc: Entity<GpuiTextInput>,
    pub(crate) input_source_url: Entity<GpuiTextInput>,
    pub(crate) input_match_terms: Entity<GpuiTextInput>,
    pub(crate) sync_loading: bool,
    pub(crate) sync_progress: Option<(usize, usize)>,
    pub(crate) sync_input_year_from: Entity<GpuiTextInput>,
    pub(crate) sync_input_year_to: Entity<GpuiTextInput>,
    pub(crate) sync_input_country: Entity<GpuiTextInput>,
}

/// Sub-struct holding connections-view state.
#[derive(Debug)]
pub(crate) struct ConnectionViewState {
    pub(crate) source_id: Option<String>,
    pub(crate) target_id: Option<String>,
    pub(crate) source_page: usize,
    pub(crate) target_page: usize,
    pub(crate) result: Option<Arc<familybook::db::connection::ConnectionView>>,
    pub(crate) loading: bool,
    pub(crate) source_input: Entity<GpuiTextInput>,
    pub(crate) target_input: Entity<GpuiTextInput>,
    pub(crate) hub_mode: bool,
    pub(crate) hub_id: Option<String>,
    pub(crate) hub_people: Vec<String>,
    pub(crate) hub_result: Option<Arc<Vec<familybook::db::connection::MultiConnectionEntry>>>,
    pub(crate) hub_loading: bool,
    pub(crate) hub_person_page: usize,
    pub(crate) hub_add_page: usize,
    pub(crate) hub_person_input: Entity<GpuiTextInput>,
    pub(crate) hub_add_input: Entity<GpuiTextInput>,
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

    // ─── Theme ───────────────────────────────────────────────────────────────
    pub(crate) theme: crate::gui::theme::AppTheme,
    pub(crate) theme_combo_open: bool,

    // ─── Language ────────────────────────────────────────────────────────────
    pub(crate) lang: i18n::Lang,
    pub(crate) lang_combo_open: bool,

    // ─── Person ID tooltip ───────────────────────────────────────────────────
    pub(crate) person_id_tooltip: Option<String>,
    pub(crate) person_id_tooltip_copied: Option<String>,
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
            .and_then(|conn| {
                conn.query_row(
                    "SELECT value FROM metadata WHERE key = 'ui_lang' LIMIT 1",
                    [],
                    |row| row.get::<_, String>(0),
                )
                .ok()
            })
            .map(|code| i18n::Lang::from_code(&code))
            .unwrap_or_default();

        let search_input = cx.new(|cx| GpuiTextInput::new(cx, "Search person..."));
        let dna_person_search = cx.new(|cx| GpuiTextInput::new(cx, "Search living person..."));
        let tree_search_input = cx.new(|cx| GpuiTextInput::new(cx, "Search root by name or ID"));
        let conn_source_input = cx.new(|cx| GpuiTextInput::new(cx, "Filtrar..."));
        let conn_target_input = cx.new(|cx| GpuiTextInput::new(cx, "Filtrar..."));
        let conn_hub_person_input = cx.new(|cx| GpuiTextInput::new(cx, "Search hub person..."));
        let conn_hub_add_input = cx.new(|cx| GpuiTextInput::new(cx, "Search person to add..."));
        let historical_input_title = cx.new(|cx| GpuiTextInput::new(cx, "Event title..."));
        let historical_input_start_year = cx.new(|cx| GpuiTextInput::new(cx, "Start year..."));
        let historical_input_end_year = cx.new(|cx| GpuiTextInput::new(cx, "End year..."));
        let historical_input_desc = cx.new(|cx| GpuiTextInput::new(cx, "Description..."));
        let historical_input_source_url = cx.new(|cx| GpuiTextInput::new(cx, "Source URL..."));
        let historical_input_match_terms =
            cx.new(|cx| GpuiTextInput::new(cx, "Terms (comma-separated)..."));
        let historical_sync_input_year_from = cx.new(|cx| GpuiTextInput::new(cx, "1900"));
        let historical_sync_input_year_to =
            cx.new(|cx| GpuiTextInput::new(cx, &db::events::utc_now()[0..4]));
        let historical_sync_input_country = cx.new(|cx| GpuiTextInput::new(cx, "Venezuela"));
        let sync_input_root = cx.new(|cx| GpuiTextInput::new(cx, "Root Person ID (FamilySearch)"));
        let sync_input_ancestors = cx.new(|cx| GpuiTextInput::new(cx, "4"));
        let sync_input_collateral = cx.new(|cx| GpuiTextInput::new(cx, "2"));
        let sync_input_descendants = cx.new(|cx| GpuiTextInput::new(cx, "3"));

        let explorer = state::explorer_state::ExplorerState::new(cx);
        let fs = state::fs_state::FsState::new(cx);

        let mut this = Self {
            db_path,
            assets_path,
            scroll_handle: ScrollHandle::new(),
            sync_log_scroll_handle: UniformListScrollHandle::new(),
            notice: startup_error.map(Notice::error),
            active_view: View::Explorer,
            search_input,
            tree_search_input,
            auto_backup_restore_confirm: None,
            tree: state::tree_state::TreeState::new(),
            explorer,
            fs,
            historical: HistoricalViewState {
                events: Vec::new(),
                page: 0,
                loaded: false,
                loading: false,
                form_show: false,
                form_scope: "global".to_string(),
                input_title: historical_input_title,
                input_start_year: historical_input_start_year,
                input_end_year: historical_input_end_year,
                input_desc: historical_input_desc,
                input_source_url: historical_input_source_url,
                input_match_terms: historical_input_match_terms,
                sync_loading: false,
                sync_progress: None,
                sync_input_year_from: historical_sync_input_year_from,
                sync_input_year_to: historical_sync_input_year_to,
                sync_input_country: historical_sync_input_country,
            },
            sync: SyncViewState {
                runs: Vec::new(),
                queue_count: 0,
                stub_count: 0,
                loaded: false,
                loading: false,
                running: false,
                syncing_person_ids: std::collections::HashSet::new(),
                worker_mode: None,
                progress_completed: 0,
                progress_total: 0,
                progress_detail: String::new(),
                log: Vec::new(),
                log_next_id: 1,
                log_autoscroll: true,
                progress_rx: None,
                cancel_token: None,
                poller_running: false,
                input_root: sync_input_root,
                input_ancestors: sync_input_ancestors,
                input_collateral: sync_input_collateral,
                input_descendants: sync_input_descendants,
            },
            dna: DnaViewState {
                person_id: None,
                person_picker_open: false,
                person_search: dna_person_search,
                summary: None,
                ethnicity: None,
                matches: None,
                painter: None,
                haplogroups: None,
                traits: None,
                tab: 0,
                loaded: false,
                loading: false,
            },
            conn: ConnectionViewState {
                source_id: None,
                target_id: None,
                source_page: 0,
                target_page: 0,
                result: None,
                loading: false,
                source_input: conn_source_input,
                target_input: conn_target_input,
                hub_mode: false,
                hub_id: None,
                hub_people: Vec::new(),
                hub_result: None,
                hub_loading: false,
                hub_person_page: 0,
                hub_add_page: 0,
                hub_person_input: conn_hub_person_input,
                hub_add_input: conn_hub_add_input,
            },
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
            theme: crate::gui::theme::AppTheme::new(crate::gui::theme::ThemeMode::Dark),
            theme_combo_open: false,
            lang: initial_lang,
            lang_combo_open: false,
            person_id_tooltip: None,
            person_id_tooltip_copied: None,
        };

        cx.set_global(crate::gui::theme::ThemeMode::Dark);
        cx.set_global(this.theme.clone());

        if let Err(err) = ensure_assets_path(&this.assets_path) {
            this.notice = Some(Notice::error(format!("prepare assets: {err:#}")));
        }

        this.sync.input_ancestors.update(cx, |input, _| {
            input.set_content("4");
        });
        this.sync.input_collateral.update(cx, |input, _| {
            input.set_content("2");
        });
        this.sync.input_descendants.update(cx, |input, _| {
            input.set_content("3");
        });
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

