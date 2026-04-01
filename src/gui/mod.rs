pub mod theme;
use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::OnceLock;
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
    App, Application, AssetSource, Bounds, Context, Entity, FontWeight,
    Menu, MenuItem, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Render,
    ScrollDelta, ScrollHandle, ScrollWheelEvent, SharedString, SystemMenuType,
    UniformListScrollHandle, Window, WindowBounds, WindowOptions, actions, div,
    prelude::*, px, rgb, size,
};

/// Asset source that maps `/assets/<rel>` virtual paths to real files under `assets_path`.
/// Used by GPUI's `img()` to load local portrait and media images.
struct FamilybookAssets {
    base: PathBuf,
}

impl AssetSource for FamilybookAssets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        const APP_ICON_32: &[u8] = include_bytes!("../../assets/icon_32x32.png");
        const APP_ICON_64: &[u8] = include_bytes!("../../assets/icon_32x32@2x.png");

        // Strip leading slash and optional "assets/" prefix so that
        // "/assets/portraits/foo.jpg" resolves to `base/portraits/foo.jpg`.
        let relative = path
            .trim_start_matches('/')
            .strip_prefix("assets/")
            .unwrap_or_else(|| path.trim_start_matches('/'));

        // Built-in app brand icons, always available regardless of assets_path.
        match relative {
            "app/icon_32x32.png" => return Ok(Some(Cow::Borrowed(APP_ICON_32))),
            "app/icon_32x32@2x.png" => return Ok(Some(Cow::Borrowed(APP_ICON_64))),
            _ => {}
        }

        let full = self.base.join(relative);
        match std::fs::read(&full) {
            Ok(data) => Ok(Some(Cow::Owned(data))),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    fn list(&self, _path: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}
use tokio_util::sync::CancellationToken;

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

pub(crate) use input::GpuiTextInput;

use views::data::{
    backup_full_7z_archive, backup_full_zip_archive, ensure_assets_path, import_sqlite_from_7z,
    import_sqlite_from_zip, restore_full_zip_archive,
};
use views::person_form::PersonFormState;
use views::settings::{
    FsConfigForm, FsRuntimeConfig, infer_fs_api_base_url_from_identity_urls,
    read_fs_runtime_config_blocking, write_fs_config_file,
};
use views::sync::parse_generation_input;
use views::tree::{
    GraphLayout, NodePoint, family_level_nodes, layout_from_sources, pick_save_path,
};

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

fn navigate_active_window_to(view: View, cx: &mut App) {
    let target = cx
        .active_window()
        .or_else(|| cx.window_stack().and_then(|stack| stack.into_iter().next()))
        .or_else(|| cx.windows().into_iter().next());

    let Some(window_handle) = target else {
        return;
    };

    cx.defer(move |cx| {
        let _ = cx.update_window(window_handle, |root_view, window, cx| {
            if let Ok(root) = root_view.downcast::<GpuiRoot>() {
                root.update(cx, |root, cx| {
                    root.on_navigate_to(view, window, cx);
                });
            }
        });
    });
}

fn setup_native_app_menu(cx: &mut App) {
    cx.on_action(|_: &MenuQuit, cx| cx.quit());
    cx.on_action(|_: &MenuGoExplorer, cx| navigate_active_window_to(View::Explorer, cx));
    cx.on_action(|_: &MenuGoTree, cx| navigate_active_window_to(View::Tree, cx));
    cx.on_action(|_: &MenuGoConnections, cx| navigate_active_window_to(View::Connections, cx));
    cx.on_action(|_: &MenuGoHistorical, cx| navigate_active_window_to(View::Historical, cx));
    cx.on_action(|_: &MenuGoDna, cx| navigate_active_window_to(View::Dna, cx));
    cx.on_action(|_: &MenuGoBook, cx| navigate_active_window_to(View::Book, cx));
    cx.on_action(|_: &MenuGoSync, cx| navigate_active_window_to(View::Sync, cx));
    cx.on_action(|_: &MenuGoData, cx| navigate_active_window_to(View::Data, cx));
    cx.on_action(|_: &MenuGoDedupe, cx| navigate_active_window_to(View::Dedupe, cx));
    cx.on_action(|_: &MenuGoInfo, cx| navigate_active_window_to(View::Info, cx));
    cx.on_action(|_: &MenuGoSettings, cx| navigate_active_window_to(View::Settings, cx));
    cx.on_action(|_: &MenuReportBug, cx| {
        cx.open_url("https://github.com/wilfredor/familybook/issues/new/choose");
    });
    cx.on_action(|_: &MenuRequestFeature, cx| {
        cx.open_url("https://github.com/wilfredor/familybook/issues/new?labels=enhancement&title=Feature%3A+");
    });

    cx.set_menus(vec![
        Menu {
            name: "FamilyBook".into(),
            items: vec![
                MenuItem::action("Settings", MenuGoSettings),
                MenuItem::separator(),
                MenuItem::os_submenu("Services", SystemMenuType::Services),
                MenuItem::separator(),
                MenuItem::action("Quit FamilyBook", MenuQuit),
            ],
        },
        Menu {
            name: "File".into(),
            items: vec![
                MenuItem::action("Book", MenuGoBook),
                MenuItem::action("Data", MenuGoData),
            ],
        },
        Menu {
            name: "Go".into(),
            items: vec![
                MenuItem::action("People", MenuGoExplorer),
                MenuItem::action("Tree", MenuGoTree),
                MenuItem::action("Relationship", MenuGoConnections),
                MenuItem::action("Events", MenuGoHistorical),
                MenuItem::action("DNA", MenuGoDna),
            ],
        },
        Menu {
            name: "Tools".into(),
            items: vec![
                MenuItem::action("Sync", MenuGoSync),
                MenuItem::action("Duplicates", MenuGoDedupe),
            ],
        },
        Menu {
            name: "Help".into(),
            items: vec![
                MenuItem::action("Report a bug", MenuReportBug),
                MenuItem::action("Request a feature", MenuRequestFeature),
                MenuItem::separator(),
                MenuItem::action("Information", MenuGoInfo),
            ],
        },
    ]);
}

fn shared_worker_runtime() -> Result<&'static tokio::runtime::Runtime> {
    static WORKER_RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();

    if let Some(runtime) = WORKER_RUNTIME.get() {
        return Ok(runtime);
    }

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .thread_name("familybook-worker-runtime")
        .enable_all()
        .build()
        .context("create shared async runtime")?;

    let _ = WORKER_RUNTIME.set(runtime);
    WORKER_RUNTIME
        .get()
        .ok_or_else(|| anyhow!("runtime async compartido no disponible"))
}

pub fn run(db_path: PathBuf, assets_path: PathBuf) -> Result<()> {
    run_inner(db_path, assets_path, None)
}

pub fn run_with_error(db_path: PathBuf, assets_path: PathBuf, startup_error: String) -> Result<()> {
    run_inner(db_path, assets_path, Some(startup_error))
}

fn run_inner(db_path: PathBuf, assets_path: PathBuf, startup_error: Option<String>) -> Result<()> {
    Application::new()
        .with_assets(FamilybookAssets {
            base: assets_path.clone(),
        })
        .run(move |cx: &mut App| {
            setup_native_app_menu(cx);
            let bounds = Bounds::centered(None, size(px(1360.0), px(860.0)), cx);
            let db_for_window = db_path.clone();
            let assets_for_window = assets_path.clone();
            let startup_error = startup_error.clone();
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                move |_, cx| {
                    let db_path = db_for_window.clone();
                    let assets_path = assets_for_window.clone();
                    let startup_error = startup_error.clone();
                    cx.new(move |cx| GpuiRoot::new(db_path, assets_path, startup_error.clone(), cx))
                },
            )
            .map(|_| ())
            .unwrap_or_else(|err| {
                eprintln!("open gpui window failed: {err}");
            });
            // Quit the process when the last window is closed
            cx.on_window_closed(|cx| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            cx.activate(true);
        });
    Ok(())
}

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
struct PeopleLookupSnapshot {
    people: Vec<PersonLookupRow>,
    root_person_id: Option<String>,
}

#[derive(Debug)]
struct TreeLoadSnapshot {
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

#[derive(Debug)]
pub(crate) struct GpuiRoot {
    pub(crate) db_path: PathBuf,
    pub(crate) assets_path: PathBuf,
    pub(crate) person_lookup: Vec<PersonLookupRow>,
    pub(crate) root_person_id: String,
    pub(crate) selected_person_id: Option<String>,
    pub(crate) family_tree: Option<Arc<FamilyTree>>,
    pub(crate) pedigree: Option<Arc<PedigreeTree>>,
    pub(crate) layout: Option<GraphLayout>,

    pub(crate) zoom: f32,
    pub(crate) pan_x: f32,
    pub(crate) pan_y: f32,
    pub(crate) tree_w: f32,
    pub(crate) tree_h: f32,
    pub(crate) hand_tool_enabled: bool,
    pub(crate) dragging: bool,
    pub(crate) drag_moved: bool,
    pub(crate) drag_button: Option<MouseButton>,
    pub(crate) drag_start_cursor: Option<gpui::Point<Pixels>>,
    pub(crate) drag_start_pan_x: f32,
    pub(crate) drag_start_pan_y: f32,

    // Pan animation (smooth easing when tree reloads or siblings expand)
    pub(crate) pan_target_x: f32,
    pub(crate) pan_target_y: f32,
    pub(crate) pan_animating: bool,

    pub(crate) scroll_handle: ScrollHandle,
    pub(crate) sync_log_scroll_handle: UniformListScrollHandle,
    pub(crate) notice: Option<Notice>,

    pub(crate) active_view: View,
    pub(crate) people_lookup_loading: bool,
    pub(crate) tree_loading: bool,
    // Explorer
    pub(crate) person_detail: Option<Arc<PersonDetail>>,
    pub(crate) person_detail_loading: bool,
    pub(crate) person_nav_history: Vec<String>, // stack of previous person IDs for back navigation
    pub(crate) person_edit_mode: bool,
    pub(crate) person_edit_input_name: Entity<GpuiTextInput>,
    pub(crate) person_edit_gender: String,
    pub(crate) person_edit_input_birth_date: Entity<GpuiTextInput>,
    pub(crate) person_edit_input_birth_place: Entity<GpuiTextInput>,
    pub(crate) person_edit_input_death_date: Entity<GpuiTextInput>,
    pub(crate) person_edit_input_death_place: Entity<GpuiTextInput>,
    pub(crate) person_media: Vec<familybook::db::media::MediaItemRow>,
    pub(crate) person_notes: Vec<familybook::db::media::PersonNoteRow>,
    pub(crate) person_sources: Vec<familybook::db::media::PersonSourceRow>,
    pub(crate) person_memories: Vec<familybook::db::media::PersonMemoryRow>,
    pub(crate) person_timeline: Vec<familybook::db::timeline::TimelineEntry>,
    pub(crate) people_page: usize,
    pub(crate) person_media_page: usize,
    pub(crate) person_media_filter: u8, // 0=all, 1=image, 2=document, 3=audio, 4=video
    pub(crate) person_media_selected_key: Option<String>,
    pub(crate) people_last_filter: String,
    pub(crate) auto_edit_after_load: bool,
    // Historical
    pub(crate) historical_events: Vec<HistoricalEvent>,
    pub(crate) historical_page: usize,
    pub(crate) historical_loaded: bool,
    pub(crate) historical_loading: bool,
    pub(crate) historical_form_show: bool,
    pub(crate) historical_form_scope: String,
    pub(crate) historical_input_title: Entity<GpuiTextInput>,
    pub(crate) historical_input_start_year: Entity<GpuiTextInput>,
    pub(crate) historical_input_end_year: Entity<GpuiTextInput>,
    pub(crate) historical_input_desc: Entity<GpuiTextInput>,
    pub(crate) historical_input_source_url: Entity<GpuiTextInput>,
    pub(crate) historical_input_match_terms: Entity<GpuiTextInput>,
    pub(crate) historical_sync_loading: bool,
    pub(crate) historical_sync_progress: Option<(usize, usize)>, // (processed, total)
    pub(crate) historical_sync_input_year_from: Entity<GpuiTextInput>,
    pub(crate) historical_sync_input_year_to: Entity<GpuiTextInput>,
    pub(crate) historical_sync_input_country: Entity<GpuiTextInput>,
    // Dedupe
    pub(crate) dedupe_candidates: Vec<DupeCandidate>,
    pub(crate) dedupe_page: usize,
    pub(crate) dedupe_loaded: bool,
    pub(crate) dedupe_loading: bool,
    // Status (for Info view)
    pub(crate) db_status: Option<StatusPayload>,
    pub(crate) db_status_loading: bool,

    // Connections view
    pub(crate) conn_source_id: Option<String>,
    pub(crate) conn_target_id: Option<String>,
    pub(crate) conn_source_page: usize,
    pub(crate) conn_target_page: usize,
    pub(crate) conn_result: Option<Arc<familybook::db::connection::ConnectionView>>,
    pub(crate) conn_loading: bool,
    pub(crate) conn_source_input: Entity<GpuiTextInput>,
    pub(crate) conn_target_input: Entity<GpuiTextInput>,
    // Hub (multi-person) connections sub-mode
    pub(crate) conn_hub_mode: bool,
    pub(crate) conn_hub_id: Option<String>,
    pub(crate) conn_hub_people: Vec<String>,
    pub(crate) conn_hub_result: Option<Arc<Vec<familybook::db::connection::MultiConnectionEntry>>>,
    pub(crate) conn_hub_loading: bool,
    pub(crate) conn_hub_person_page: usize,
    pub(crate) conn_hub_add_page: usize,
    pub(crate) conn_hub_person_input: Entity<GpuiTextInput>,
    pub(crate) conn_hub_add_input: Entity<GpuiTextInput>,

    // Book view
    pub(crate) book_markdown: Option<String>,
    pub(crate) book_loaded: bool,
    pub(crate) book_loading: bool,

    // Sync view
    pub(crate) sync_runs: Vec<familybook::db::sync::SyncRun>,
    pub(crate) sync_queue_count: usize,
    pub(crate) sync_stub_count: i64,
    pub(crate) sync_loaded: bool,
    pub(crate) sync_loading: bool,
    pub(crate) sync_running: bool,
    pub(crate) syncing_person_ids: std::collections::HashSet<String>,
    pub(crate) sync_worker_mode: Option<FsWorkerMode>,
    pub(crate) sync_progress_completed: u32,
    pub(crate) sync_progress_total: u32,
    pub(crate) sync_progress_detail: String,
    pub(crate) sync_log: Vec<SyncLogEntry>,
    pub(crate) sync_log_next_id: u64,
    pub(crate) sync_log_autoscroll: bool,
    pub(crate) sync_progress_rx: Option<StdReceiver<SyncProgressEvent>>,
    pub(crate) sync_cancel_token: Option<CancellationToken>,
    pub(crate) sync_poller_running: bool,
    pub(crate) sync_input_root: Entity<GpuiTextInput>,
    pub(crate) sync_input_ancestors: Entity<GpuiTextInput>,
    pub(crate) sync_input_collateral: Entity<GpuiTextInput>,
    pub(crate) sync_input_descendants: Entity<GpuiTextInput>,

    // FamilySearch settings
    pub(crate) fs_config_loaded: bool,
    pub(crate) fs_connected: bool,
    pub(crate) fs_username: Option<String>,
    pub(crate) fs_config_path: PathBuf,
    pub(crate) fs_input_client_id: Entity<GpuiTextInput>,
    pub(crate) fs_input_authorization_url: Entity<GpuiTextInput>,
    pub(crate) fs_input_token_url: Entity<GpuiTextInput>,
    pub(crate) fs_input_redirect_uri: Entity<GpuiTextInput>,
    pub(crate) fs_input_callback_url: Entity<GpuiTextInput>,
    pub(crate) settings_root_input: Entity<GpuiTextInput>,
    pub(crate) fs_pending_auth: Option<PendingFsAuth>,
    pub(crate) fs_auth_in_progress: bool,
    pub(crate) fs_auth_rx: Option<StdReceiver<FsAuthEvent>>,
    pub(crate) fs_auth_poller_running: bool,
    pub(crate) fs_callback_rx:
        Option<StdReceiver<familybook::sync::oauth_server::OAuthCallbackResult>>,
    pub(crate) fs_auto_callback_received: bool,
    pub(crate) fs_pending_auth_started: Option<std::time::Instant>,

    // Tree view
    pub(crate) pedigree_depth: usize,

    // DNA view
    pub(crate) dna_person_id: Option<String>,
    pub(crate) dna_person_picker_open: bool,
    pub(crate) dna_person_search: Entity<GpuiTextInput>,
    pub(crate) dna_summary: Option<familybook::db::dna::DnaSummary>,
    pub(crate) dna_ethnicity: Option<familybook::db::dna::DnaEthnicityResponse>,
    pub(crate) dna_matches: Option<familybook::db::dna::DnaMatchesResponse>,
    pub(crate) dna_painter: Option<familybook::db::dna::DnaPainterResponse>,
    pub(crate) dna_haplogroups: Option<familybook::db::dna::DnaHaplogroupsResponse>,
    pub(crate) dna_traits: Option<familybook::db::dna::DnaTraitsResponse>,
    pub(crate) dna_tab: u8,
    pub(crate) dna_loaded: bool,
    pub(crate) dna_loading: bool,

    pub(crate) search_input: Entity<GpuiTextInput>,
    pub(crate) tree_search_input: Entity<GpuiTextInput>,

    // Person form modal (Etapa 5)
    pub(crate) person_form: Option<PersonFormState>,
    pub(crate) pf_given_name: Entity<GpuiTextInput>,
    pub(crate) pf_surname: Entity<GpuiTextInput>,
    pub(crate) pf_birth_date: Entity<GpuiTextInput>,
    pub(crate) pf_birth_place: Entity<GpuiTextInput>,
    pub(crate) pf_death_date: Entity<GpuiTextInput>,
    pub(crate) pf_death_place: Entity<GpuiTextInput>,

    // Confirmaciones de borrado
    /// person_id pending confirmation to delete the person
    pub(crate) person_delete_confirm: Option<String>,
    /// (person_id, relation_type, related_person_id) pending confirmation to delete a link
    pub(crate) rel_delete_confirm: Option<(String, String, String)>,
    /// automatic backup pending confirmation to restore
    pub(crate) auto_backup_restore_confirm: Option<PathBuf>,

    // Link existing person (autocomplete in Relationship)
    pub(crate) rel_link_mode: Option<RelLinkMode>,
    pub(crate) rel_link_input: Entity<GpuiTextInput>,

    // Inline validation for person edit form
    pub(crate) person_edit_validation: PersonEditValidation,

    // Tree node inline add menu
    pub(crate) node_add_menu_open: Option<String>,

    // Sibling expansion in tree
    pub(crate) expanded_siblings: std::collections::HashSet<String>,
    pub(crate) siblings_cache:
        std::collections::HashMap<String, Vec<familybook::db::tree::PersonSummary>>,

    // Ancestor expansion (↑) — loads parents of any node without changing root
    pub(crate) expanded_ancestors: std::collections::HashSet<String>,
    pub(crate) ancestors_cache:
        std::collections::HashMap<String, Vec<familybook::db::tree::PersonSummary>>,
    // Collapse toggle for currently visible parents branch (independent of DB expansion cache).
    pub(crate) collapsed_ancestors_nodes: std::collections::HashSet<String>,

    // Children expansion (↓) — loads children of any node without changing root
    pub(crate) expanded_children_nodes: std::collections::HashSet<String>,
    pub(crate) children_cache:
        std::collections::HashMap<String, Vec<familybook::db::tree::PersonSummary>>,
    // Collapse toggle for currently visible children branch (independent of DB expansion cache).
    pub(crate) collapsed_children_nodes: std::collections::HashSet<String>,
    /// The spouse branch to show: None = all spouses, Some(id) = only that spouse.
    pub(crate) active_spouse_id: Option<String>,
    /// Whether the spouse-picker context menu is open.
    pub(crate) spouse_menu_open: bool,

    // Auto-enrich: tracks the root person for which we already triggered a background
    // stub-sync, so we don't re-trigger it on every subsequent tree reload.
    pub(crate) last_auto_enriched_root: Option<String>,

    // Theme (wired to Cmd+Shift+L / Ctrl+Shift+L toggle)
    pub(crate) theme: crate::gui::theme::AppTheme,
    pub(crate) theme_combo_open: bool,

    // Language
    pub(crate) lang: i18n::Lang,
    pub(crate) lang_combo_open: bool,
    // Person ID tooltip (hover + dismiss on outside click)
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
        let pf_given_name = cx.new(|cx| GpuiTextInput::new(cx, "Given name(s)..."));
        let pf_surname = cx.new(|cx| GpuiTextInput::new(cx, "Surname(s)..."));
        let pf_birth_date =
            cx.new(|cx| GpuiTextInput::new(cx, "Ej: 15 MAR 1935 · MAR 1935 · 1935 · ABT 1920"));
        let pf_birth_place = cx.new(|cx| GpuiTextInput::new(cx, "City, Country..."));
        let pf_death_date =
            cx.new(|cx| GpuiTextInput::new(cx, "Ej: 15 MAR 1935 · ABT 1960 · BEF 1980"));
        let pf_death_place = cx.new(|cx| GpuiTextInput::new(cx, "City, Country..."));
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
        let person_edit_input_name = cx.new(|cx| GpuiTextInput::new(cx, "Name"));
        let person_edit_input_birth_date =
            cx.new(|cx| GpuiTextInput::new(cx, "Ej: 15 MAR 1935 · ABT 1920"));
        let person_edit_input_birth_place = cx.new(|cx| GpuiTextInput::new(cx, "City, Country..."));
        let person_edit_input_death_date =
            cx.new(|cx| GpuiTextInput::new(cx, "Ej: 15 MAR 1935 · ABT 1960"));
        let person_edit_input_death_place = cx.new(|cx| GpuiTextInput::new(cx, "City, Country..."));
        let fs_input_client_id = cx.new(|cx| GpuiTextInput::new(cx, "Client ID"));
        let fs_input_authorization_url = cx.new(|cx| GpuiTextInput::new(cx, "Authorization URL"));
        let fs_input_token_url = cx.new(|cx| GpuiTextInput::new(cx, "Token URL"));
        let fs_input_redirect_uri = cx.new(|cx| GpuiTextInput::new(cx, "Redirect URI"));
        let fs_input_callback_url =
            cx.new(|cx| GpuiTextInput::new(cx, "Paste the final URL or code=...&state=..."));
        let settings_root_input =
            cx.new(|cx| GpuiTextInput::new(cx, "Root Person ID (local, e.g. KW7S-BBQ)"));
        let sync_input_root = cx.new(|cx| GpuiTextInput::new(cx, "Root Person ID (FamilySearch)"));
        let sync_input_ancestors = cx.new(|cx| GpuiTextInput::new(cx, "4"));
        let sync_input_collateral = cx.new(|cx| GpuiTextInput::new(cx, "2"));
        let sync_input_descendants = cx.new(|cx| GpuiTextInput::new(cx, "3"));
        let mut this = Self {
            db_path,
            assets_path,
            person_lookup: Vec::new(),
            root_person_id: String::new(),
            selected_person_id: None,
            family_tree: None,
            pedigree: None,
            layout: None,
            zoom: 1.0,
            pan_x: 0.0,
            pan_y: 0.0,
            tree_w: 0.0,
            tree_h: 0.0,
            hand_tool_enabled: false,
            dragging: false,
            drag_moved: false,
            drag_button: None,
            drag_start_cursor: None,
            drag_start_pan_x: 0.0,
            drag_start_pan_y: 0.0,
            pan_target_x: 0.0,
            pan_target_y: 0.0,
            pan_animating: false,
            scroll_handle: ScrollHandle::new(),
            sync_log_scroll_handle: UniformListScrollHandle::new(),
            notice: startup_error.map(Notice::error),
            active_view: View::Explorer,
            people_lookup_loading: false,
            tree_loading: false,
            person_detail: None,
            person_detail_loading: false,
            person_nav_history: Vec::new(),
            person_edit_mode: false,
            person_edit_input_name,
            person_edit_gender: "U".to_string(),
            person_edit_input_birth_date,
            person_edit_input_birth_place,
            person_edit_input_death_date,
            person_edit_input_death_place,
            person_media: Vec::new(),
            person_notes: Vec::new(),
            person_sources: Vec::new(),
            person_memories: Vec::new(),
            person_timeline: Vec::new(),
            people_page: 0,
            person_media_page: 0,
            person_media_filter: 0,
            person_media_selected_key: None,
            people_last_filter: String::new(),
            auto_edit_after_load: false,
            historical_events: Vec::new(),
            historical_page: 0,
            historical_loaded: false,
            historical_loading: false,
            historical_form_show: false,
            historical_form_scope: "global".to_string(),
            historical_input_title,
            historical_input_start_year,
            historical_input_end_year,
            historical_input_desc,
            historical_input_source_url,
            historical_input_match_terms,
            historical_sync_loading: false,
            historical_sync_progress: None,
            historical_sync_input_year_from,
            historical_sync_input_year_to,
            historical_sync_input_country,
            dedupe_candidates: Vec::new(),
            dedupe_page: 0,
            dedupe_loaded: false,
            dedupe_loading: false,
            db_status: None,
            db_status_loading: false,
            conn_source_id: None,
            conn_target_id: None,
            conn_source_page: 0,
            conn_target_page: 0,
            conn_result: None,
            conn_loading: false,
            conn_source_input,
            conn_target_input,
            conn_hub_mode: false,
            conn_hub_id: None,
            conn_hub_people: Vec::new(),
            conn_hub_result: None,
            conn_hub_loading: false,
            conn_hub_person_page: 0,
            conn_hub_add_page: 0,
            conn_hub_person_input,
            conn_hub_add_input,
            book_markdown: None,
            book_loaded: false,
            book_loading: false,
            sync_runs: Vec::new(),
            sync_queue_count: 0,
            sync_stub_count: 0,
            sync_loaded: false,
            sync_loading: false,
            sync_running: false,
            syncing_person_ids: std::collections::HashSet::new(),
            sync_worker_mode: None,
            sync_progress_completed: 0,
            sync_progress_total: 0,
            sync_progress_detail: String::new(),
            sync_log: Vec::new(),
            sync_log_next_id: 1,
            sync_log_autoscroll: true,
            sync_progress_rx: None,
            sync_cancel_token: None,
            sync_poller_running: false,
            sync_input_root,
            sync_input_ancestors,
            sync_input_collateral,
            sync_input_descendants,
            fs_config_loaded: false,
            fs_connected: false,
            fs_username: None,
            fs_config_path: PathBuf::from(FS_CONFIG_FILENAME),
            fs_input_client_id,
            fs_input_authorization_url,
            fs_input_token_url,
            fs_input_redirect_uri,
            fs_input_callback_url,
            settings_root_input,
            fs_pending_auth: None,
            fs_auth_in_progress: false,
            fs_auth_rx: None,
            fs_auth_poller_running: false,
            fs_callback_rx: None,
            fs_auto_callback_received: false,
            fs_pending_auth_started: None,
            pedigree_depth: 8,
            dna_person_id: None,
            dna_person_picker_open: false,
            dna_person_search,
            dna_summary: None,
            dna_ethnicity: None,
            dna_matches: None,
            dna_painter: None,
            dna_haplogroups: None,
            dna_traits: None,
            dna_tab: 0,
            dna_loaded: false,
            dna_loading: false,
            search_input,
            tree_search_input,
            person_form: None,
            pf_given_name,
            pf_surname,
            pf_birth_date,
            pf_birth_place,
            pf_death_date,
            pf_death_place,
            person_delete_confirm: None,
            rel_delete_confirm: None,
            auto_backup_restore_confirm: None,
            rel_link_mode: None,
            rel_link_input: cx.new(|cx| GpuiTextInput::new(cx, "Search by name...")),
            person_edit_validation: PersonEditValidation::default(),
            node_add_menu_open: None,
            expanded_siblings: std::collections::HashSet::new(),
            siblings_cache: std::collections::HashMap::new(),
            expanded_ancestors: std::collections::HashSet::new(),
            ancestors_cache: std::collections::HashMap::new(),
            collapsed_ancestors_nodes: std::collections::HashSet::new(),
            expanded_children_nodes: std::collections::HashSet::new(),
            children_cache: std::collections::HashMap::new(),
            collapsed_children_nodes: std::collections::HashSet::new(),
            active_spouse_id: None,
            spouse_menu_open: false,
            last_auto_enriched_root: None,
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

        this.sync_input_ancestors.update(cx, |input, _| {
            input.set_content("4");
        });
        this.sync_input_collateral.update(cx, |input, _| {
            input.set_content("2");
        });
        this.sync_input_descendants.update(cx, |input, _| {
            input.set_content("3");
        });
        if !this.root_person_id.trim().is_empty() {
            let root = this.root_person_id.clone();
            this.sync_input_root.update(cx, |input, _| {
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




    fn on_navigate_to(&mut self, view: View, window: &mut Window, cx: &mut Context<Self>) {
        self.active_view = view;
        match view {
            View::Historical => self.load_historical_if_needed(cx),
            View::Dedupe => self.load_dedupe_if_needed(cx),
            View::Info => self.load_db_status_if_needed(cx),
            View::Sync => self.load_sync_if_needed(cx),
            View::Book => self.load_book_if_needed(cx),
            View::Settings => self.load_fs_settings_if_needed(cx),
            View::Dna => {
                if let Some(pid) = self
                    .person_detail
                    .as_ref()
                    .map(|d| d.person.person_id.clone())
                {
                    self.load_dna_for_person(pid, cx);
                }
            }
            _ => {}
        }
        let _ = window;
        cx.notify();
    }

    fn on_global_key_down(
        &mut self,
        event: &gpui::KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.is_held {
            return;
        }

        let key = event.keystroke.key.to_ascii_lowercase();
        let mods = event.keystroke.modifiers;

        if key == "escape" || key == "esc" {
            let mut handled = false;
            if self.notice.is_some() {
                self.notice = None;
                handled = true;
            }
            if self.rel_link_mode.is_some() {
                self.rel_link_mode = None;
                self.rel_link_input.update(cx, |i, _| i.clear());
                handled = true;
            }
            if self.rel_delete_confirm.is_some() {
                self.rel_delete_confirm = None;
                handled = true;
            }
            if self.person_delete_confirm.is_some() {
                self.person_delete_confirm = None;
                handled = true;
            }
            if self.person_id_tooltip.take().is_some() {
                self.person_id_tooltip_copied = None;
                handled = true;
            }
            if self.theme_combo_open {
                self.theme_combo_open = false;
                handled = true;
            }
            if self.auto_backup_restore_confirm.is_some() {
                self.auto_backup_restore_confirm = None;
                handled = true;
            }
            if self.person_edit_mode {
                self.cancel_person_edit(cx);
                handled = true;
            }
            if self.historical_form_show {
                self.historical_form_show = false;
                handled = true;
            }
            if handled {
                cx.notify();
                cx.stop_propagation();
            }
            return;
        }

        if !mods.secondary() || mods.alt || mods.function {
            return;
        }

        if let Ok(idx_1_based) = key.parse::<usize>()
            && (1..=9).contains(&idx_1_based)
        {
            let idx = idx_1_based - 1;
            if let Some(view) = NAV_VIEWS.get(idx).copied() {
                self.on_navigate_to(view, window, cx);
                cx.stop_propagation();
            }
            return;
        }

        match key.as_str() {
            "l" if mods.shift => {
                self.cycle_theme_mode(cx);
                cx.notify();
                cx.stop_propagation();
                return;
            }
            "f" => {
                self.on_navigate_to(View::Explorer, window, cx);
                let handle = self.search_input.read(cx).focus_handle.clone();
                window.focus(&handle);
                cx.stop_propagation();
            }
            "=" | "+" => {
                if self.active_view == View::Tree {
                    self.apply_zoom(1.12, None);
                    cx.notify();
                    cx.stop_propagation();
                }
            }
            "-" => {
                if self.active_view == View::Tree {
                    self.apply_zoom(0.89, None);
                    cx.notify();
                    cx.stop_propagation();
                } else {
                    self.on_navigate_to(View::Settings, window, cx);
                    cx.stop_propagation();
                }
            }
            "0" => {
                if self.active_view == View::Tree {
                    self.zoom = 1.0;
                    self.pan_x = 0.0;
                    self.pan_y = 0.0;
                    cx.notify();
                    cx.stop_propagation();
                } else {
                    self.on_navigate_to(View::Info, window, cx);
                    cx.stop_propagation();
                }
            }
            _ => {}
        }
    }
}

