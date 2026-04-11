use std::sync::Arc;

use familybook::db::people::PersonLookupRow;
use familybook::db::person_detail::PersonDetail;
use gpui::{AppContext, Context, Entity};

use crate::gui::views::person_form::PersonFormState;
use crate::gui::{GpuiRoot, GpuiTextInput, PersonEditState, PersonEditValidation};

/// State for the marriage date/place inline editor (F32).
#[derive(Debug)]
pub(crate) struct MarriageEditorState {
    pub(crate) open: bool,
    /// The spouse's person_id this edit is for.
    pub(crate) spouse_id: Option<String>,
    pub(crate) date_input: Entity<GpuiTextInput>,
    pub(crate) place_input: Entity<GpuiTextInput>,
    pub(crate) error: Option<String>,
}

/// State for the inline fact (event) editor modal (Fase 30).
#[derive(Debug)]
pub(crate) struct FactEditorState {
    pub(crate) open: bool,
    /// None = new fact; Some(id) = editing existing row
    pub(crate) editing_id: Option<i64>,
    pub(crate) fact_type: String,
    pub(crate) date_input: Entity<GpuiTextInput>,
    pub(crate) place_input: Entity<GpuiTextInput>,
    pub(crate) value_input: Entity<GpuiTextInput>,
    pub(crate) error: Option<String>,
}

/// State for the blob metadata editor (title, description, capture date).
#[derive(Debug)]
pub(crate) struct BlobMetaEditor {
    pub(crate) person_id: String,
    pub(crate) blob_id: i64,
    pub(crate) title_input: Entity<GpuiTextInput>,
    pub(crate) description_input: Entity<GpuiTextInput>,
    pub(crate) date_input: Entity<GpuiTextInput>,
}

/// State for the source editor modal (Fase 17).
#[derive(Debug)]
pub(crate) struct SourceEditorState {
    pub(crate) open: bool,
    pub(crate) editing_key: Option<String>,
    // Form fields
    pub(crate) title_input: Entity<GpuiTextInput>,
    pub(crate) author_input: Entity<GpuiTextInput>,
    pub(crate) publisher_input: Entity<GpuiTextInput>,
    pub(crate) year_input: Entity<GpuiTextInput>,
    pub(crate) url_input: Entity<GpuiTextInput>,
    pub(crate) page_input: Entity<GpuiTextInput>,
    pub(crate) repository_input: Entity<GpuiTextInput>,
    pub(crate) date_accessed_input: Entity<GpuiTextInput>,
    pub(crate) notes_input: Entity<GpuiTextInput>,
    pub(crate) source_type: String,
    pub(crate) confidence: String,
    // Fact links for this source (loaded when editor opens on existing source)
    pub(crate) fact_links: Vec<familybook::db::sources::SourceFactLink>,
    // Library search
    pub(crate) library_query_input: Entity<GpuiTextInput>,
    pub(crate) library_results: Vec<familybook::db::sources::SourceLibraryRow>,
    pub(crate) error: Option<String>,
    pub(crate) save_to_library_pending: bool,
}

#[derive(Debug)]
pub(crate) struct NoteEditorState {
    pub(crate) open: bool,
    /// None = new note; Some(key) = editing existing
    pub(crate) editing_key: Option<String>,
    pub(crate) subject_input: Entity<GpuiTextInput>,
    pub(crate) body_input: Entity<GpuiTextInput>,
    pub(crate) note_type: String,
    pub(crate) error: Option<String>,
}

/// Lightweight descriptor for a single open person tab (Zed-style closeable tabs).
#[derive(Debug, Clone)]
pub(crate) struct PersonTabMeta {
    pub(crate) person_id: String,
    pub(crate) display_name: String,
    pub(crate) pinned: bool,
}

#[derive(Debug)]
pub(crate) struct ExplorerState {
    // People list
    pub(crate) person_lookup: Vec<PersonLookupRow>,
    pub(crate) root_person_id: String,
    pub(crate) selected_person_id: Option<String>,
    pub(crate) people_lookup_loading: bool,

    // Open person tabs (Zed-style, closeable, pinnable)
    pub(crate) person_tabs: Vec<PersonTabMeta>,
    pub(crate) active_tab_idx: usize,
    pub(crate) pinned_tab_count: usize,
    pub(crate) tab_context_menu_idx: Option<usize>,
    /// Window-relative anchor position for the context menu.
    pub(crate) tab_context_menu_pos: Option<(f32, f32)>,
    /// Recently closed tabs (max 20) — restored by Cmd+Shift+T.
    pub(crate) closed_tabs: std::collections::VecDeque<PersonTabMeta>,
    /// Index of the tab the mouse is currently hovering (for tooltip).
    pub(crate) tab_hover_idx: Option<usize>,
    /// Back-navigation stack of person_ids (tab switches + within-tab nav).
    pub(crate) tab_nav_back: Vec<String>,
    /// Forward-navigation stack (populated on navigate_back).
    pub(crate) tab_nav_forward: Vec<String>,
    /// Cached pin icon image: (packed_rgb, image). Re-rendered when accent color changes.
    pub(crate) pin_icon_cache: Option<(u32, std::sync::Arc<gpui::RenderImage>)>,

    // Person detail
    pub(crate) person_detail: Option<Arc<PersonDetail>>,
    pub(crate) person_detail_loading: bool,
    pub(crate) person_nav_history: Vec<String>,
    /// Forward navigation stack (populated by navigate_back, cleared on new nav).
    pub(crate) person_nav_forward: Vec<String>,

    // Person edit form
    pub(crate) person_edit: PersonEditState,

    // Person media/notes/etc.
    pub(crate) person_media: Vec<familybook::db::media::MediaItemRow>,
    pub(crate) person_media_blobs: Vec<familybook::db::media_blobs::MediaBlobRow>,
    /// Extracted temp paths for image blobs (blob_id → PathBuf).
    pub(crate) media_blob_cache: std::collections::HashMap<i64, std::path::PathBuf>,
    /// Portrait blob id for the currently displayed person.
    pub(crate) profile_blob_id: Option<i64>,
    /// Cached portrait temp path (extracted from the profile blob).
    pub(crate) portrait_blob_path: Option<std::path::PathBuf>,
    /// Profile photo picker overlay state.
    pub(crate) profile_picker_open: bool,
    /// Hover state for media blob tiles.
    pub(crate) hovered_media_blob: Option<i64>,
    /// Pending delete confirmation for a media blob.
    pub(crate) confirm_delete_media_blob: Option<(String, i64)>,
    /// Blob metadata editor state (Some = editor is open).
    pub(crate) editing_blob_meta: Option<BlobMetaEditor>,
    pub(crate) person_notes: Vec<familybook::db::media::PersonNoteRow>,
    pub(crate) person_sources: Vec<familybook::db::sources::RichPersonSourceRow>,
    pub(crate) person_memories: Vec<familybook::db::media::PersonMemoryRow>,
    pub(crate) person_timeline: Vec<familybook::db::timeline::TimelineEntry>,
    /// Historical events loaded on-demand (separate from personal/family timeline).
    pub(crate) person_hist_events: Vec<familybook::db::timeline::TimelineEntry>,
    pub(crate) hist_events_loaded: bool,
    pub(crate) hist_events_loading: bool,
    pub(crate) hist_events_expanded: bool,
    pub(crate) person_siblings: Vec<familybook::db::tree::PersonSummary>,
    /// Descendants tree for the current person, loaded on-demand.
    pub(crate) person_descendants: Option<std::sync::Arc<familybook::db::tree::DescendantsTree>>,
    pub(crate) descendants_loading: bool,
    pub(crate) descendants_expanded: bool,
    /// Marriage facts for the current person's spouse relationships.
    pub(crate) marriage_facts: Vec<familybook::db::relationship_facts::RelationshipFactRow>,
    /// Marriage date/place inline editor.
    pub(crate) marriage_editor: MarriageEditorState,

    // Quick inline place editing (facts panel)
    pub(crate) quick_birth_place_input: Entity<GpuiTextInput>,
    pub(crate) quick_death_place_input: Entity<GpuiTextInput>,

    // Places autocomplete (edit form)
    pub(crate) places_birth_suggestions: Vec<familybook::db::places::PlaceRow>,
    pub(crate) places_death_suggestions: Vec<familybook::db::places::PlaceRow>,

    // Batch selection
    pub(crate) batch_mode: bool,
    pub(crate) batch_selected: std::collections::HashSet<String>,
    pub(crate) batch_death_place_input: Entity<GpuiTextInput>,
    pub(crate) people_list_width: f32,
    pub(crate) people_list_resizing: bool,
    pub(crate) people_list_resize_start_x: f32,
    pub(crate) people_list_resize_start_width: f32,

    // Pagination
    pub(crate) people_page: usize,
    pub(crate) person_media_page: usize,
    pub(crate) person_media_filter: u8,
    pub(crate) person_media_selected_key: Option<String>,
    pub(crate) people_last_filter: String,

    // Advanced filters (F29)
    /// 0 = all, 1 = living (no death_date), 2 = deceased (has death_date)
    pub(crate) filter_deceased: u8,
    /// None = all genders; Some("M") / Some("F") for specific
    pub(crate) filter_gender: Option<String>,
    /// Whether the filter panel is expanded
    pub(crate) filter_panel_open: bool,

    // Hover state for relative rows (hover-reveal delete button)
    pub(crate) hovered_relative: Option<String>,
    // Historical events expanded in the timeline (key = "year_title", cleared on person change)
    pub(crate) expanded_historical_events: std::collections::HashSet<String>,

    // Delete confirmation dialogs
    pub(crate) person_delete_confirm: Option<String>,
    pub(crate) rel_delete_confirm: Option<(String, String, String)>,
    pub(crate) note_delete_confirm: Option<(String, String)>, // (person_id, note_key)

    // Fact editor (Fase 30)
    pub(crate) fact_editor: FactEditorState,
    pub(crate) fact_delete_confirm: Option<(String, i64)>, // (person_id, fact_id)

    // Note editor
    pub(crate) note_editor: NoteEditorState,

    // Source editor (Fase 17)
    pub(crate) source_editor: SourceEditorState,
    pub(crate) source_delete_confirm: Option<(String, String)>, // (person_id, source_key)

    // Person form modal (new person)
    pub(crate) person_form: Option<PersonFormState>,
    pub(crate) pf_given_name: Entity<GpuiTextInput>,
    pub(crate) pf_surname: Entity<GpuiTextInput>,
    pub(crate) pf_birth_date: Entity<GpuiTextInput>,
    pub(crate) pf_birth_place: Entity<GpuiTextInput>,
    pub(crate) pf_death_date: Entity<GpuiTextInput>,
    pub(crate) pf_death_place: Entity<GpuiTextInput>,
}

impl ExplorerState {
    pub(crate) fn new(cx: &mut Context<GpuiRoot>) -> Self {
        let pf_given_name = cx.new(|cx| GpuiTextInput::new(cx, "Given name(s)..."));
        let pf_surname = cx.new(|cx| GpuiTextInput::new(cx, "Surname(s)..."));
        let pf_birth_date =
            cx.new(|cx| GpuiTextInput::new(cx, "Ej: 15 MAR 1935 · MAR 1935 · 1935 · ABT 1920"));
        let pf_birth_place = cx.new(|cx| GpuiTextInput::new(cx, "City, Country..."));
        let pf_death_date =
            cx.new(|cx| GpuiTextInput::new(cx, "Ej: 15 MAR 1935 · ABT 1960 · BEF 1980"));
        let pf_death_place = cx.new(|cx| GpuiTextInput::new(cx, "City, Country..."));

        let person_edit_input_name = cx.new(|cx| GpuiTextInput::new(cx, "Nombre completo"));
        let person_edit_input_given_name = cx.new(|cx| GpuiTextInput::new(cx, "Nombre(s)…"));
        let person_edit_input_surname = cx.new(|cx| GpuiTextInput::new(cx, "Apellido(s)…"));
        let person_edit_input_birth_date =
            cx.new(|cx| GpuiTextInput::new(cx, "Ej: 15 MAR 1935 · ABT 1920"));
        let person_edit_input_birth_place = cx.new(|cx| GpuiTextInput::new(cx, "City, Country..."));
        let person_edit_input_death_date =
            cx.new(|cx| GpuiTextInput::new(cx, "Ej: 15 MAR 1935 · ABT 1960"));
        let person_edit_input_death_place = cx.new(|cx| GpuiTextInput::new(cx, "City, Country..."));

        Self {
            person_lookup: Vec::new(),
            root_person_id: String::new(),
            selected_person_id: None,
            people_lookup_loading: false,
            person_tabs: Vec::new(),
            active_tab_idx: 0,
            pinned_tab_count: 0,
            tab_context_menu_idx: None,
            tab_context_menu_pos: None,
            closed_tabs: std::collections::VecDeque::new(),
            tab_hover_idx: None,
            tab_nav_back: Vec::new(),
            tab_nav_forward: Vec::new(),
            pin_icon_cache: None,
            person_detail: None,
            person_detail_loading: false,
            person_nav_history: Vec::new(),
            person_nav_forward: Vec::new(),
            person_edit: PersonEditState {
                mode: false,
                input_name: person_edit_input_name,
                input_given_name: person_edit_input_given_name,
                input_surname: person_edit_input_surname,
                gender: "U".to_string(),
                input_birth_date: person_edit_input_birth_date,
                input_birth_place: person_edit_input_birth_place,
                input_death_date: person_edit_input_death_date,
                input_death_place: person_edit_input_death_place,
                validation: PersonEditValidation::default(),
                auto_edit_after_load: false,
            },
            person_media: Vec::new(),
            person_media_blobs: Vec::new(),
            media_blob_cache: std::collections::HashMap::new(),
            profile_blob_id: None,
            portrait_blob_path: None,
            profile_picker_open: false,
            hovered_media_blob: None,
            confirm_delete_media_blob: None,
            editing_blob_meta: None,
            person_notes: Vec::new(),
            person_sources: Vec::new(),
            person_memories: Vec::new(),
            person_timeline: Vec::new(),
            person_hist_events: Vec::new(),
            hist_events_loaded: false,
            hist_events_loading: false,
            hist_events_expanded: false,
            person_siblings: Vec::new(),
            person_descendants: None,
            descendants_loading: false,
            descendants_expanded: false,
            marriage_facts: Vec::new(),
            marriage_editor: MarriageEditorState {
                open: false,
                spouse_id: None,
                date_input: cx.new(|cx| GpuiTextInput::new(cx, "Fecha de matrimonio…")),
                place_input: cx.new(|cx| GpuiTextInput::new(cx, "Lugar de matrimonio…")),
                error: None,
            },
            quick_birth_place_input: cx.new(|cx| GpuiTextInput::new(cx, "Birth place…")),
            quick_death_place_input: cx.new(|cx| GpuiTextInput::new(cx, "Death place…")),
            places_birth_suggestions: Vec::new(),
            places_death_suggestions: Vec::new(),
            batch_mode: false,
            batch_selected: std::collections::HashSet::new(),
            batch_death_place_input: cx.new(|cx| GpuiTextInput::new(cx, "Death place…")),
            people_list_width: 260.0,
            people_list_resizing: false,
            people_list_resize_start_x: 0.0,
            people_list_resize_start_width: 260.0,
            people_page: 0,
            person_media_page: 0,
            person_media_filter: 0,
            person_media_selected_key: None,
            people_last_filter: String::new(),
            filter_deceased: 0,
            filter_gender: None,
            filter_panel_open: false,
            hovered_relative: None,
            expanded_historical_events: std::collections::HashSet::new(),
            person_delete_confirm: None,
            rel_delete_confirm: None,
            note_delete_confirm: None,
            fact_editor: FactEditorState {
                open: false,
                editing_id: None,
                fact_type: "occupation".to_string(),
                date_input: cx.new(|cx| GpuiTextInput::new(cx, "Ej: 1920 · ABT 1935…")),
                place_input: cx.new(|cx| GpuiTextInput::new(cx, "Lugar del evento…")),
                value_input: cx.new(|cx| GpuiTextInput::new(cx, "Descripción / valor…")),
                error: None,
            },
            fact_delete_confirm: None,
            note_editor: NoteEditorState {
                open: false,
                editing_key: None,
                subject_input: cx.new(|cx| GpuiTextInput::new(cx, "Título de la nota…")),
                body_input: cx.new(|cx| GpuiTextInput::new(cx, "Escribe la nota aquí…")),
                note_type: "general".to_string(),
                error: None,
            },
            source_editor: SourceEditorState {
                open: false,
                editing_key: None,
                title_input: cx.new(|cx| GpuiTextInput::new(cx, "Título de la fuente…")),
                author_input: cx.new(|cx| GpuiTextInput::new(cx, "Autor…")),
                publisher_input: cx.new(|cx| GpuiTextInput::new(cx, "Editorial / Organismo…")),
                year_input: cx.new(|cx| GpuiTextInput::new(cx, "Año…")),
                url_input: cx.new(|cx| GpuiTextInput::new(cx, "https://…")),
                page_input: cx.new(|cx| GpuiTextInput::new(cx, "Página o folio…")),
                repository_input: cx.new(|cx| GpuiTextInput::new(cx, "Archivo / repositorio…")),
                date_accessed_input: cx.new(|cx| GpuiTextInput::new(cx, "Fecha de acceso…")),
                notes_input: cx.new(|cx| GpuiTextInput::new(cx, "Notas sobre la fuente…")),
                source_type: "unknown".to_string(),
                confidence: "medium".to_string(),
                fact_links: Vec::new(),
                library_query_input: cx.new(|cx| GpuiTextInput::new(cx, "Buscar en biblioteca…")),
                library_results: Vec::new(),
                error: None,
                save_to_library_pending: false,
            },
            source_delete_confirm: None,
            person_form: None,
            pf_given_name,
            pf_surname,
            pf_birth_date,
            pf_birth_place,
            pf_death_date,
            pf_death_place,
        }
    }
}
