use std::sync::Arc;

use familybook::db::people::PersonLookupRow;
use familybook::db::person_detail::PersonDetail;
use gpui::{AppContext, Context, Entity};

use crate::gui::views::person_form::PersonFormState;
use crate::gui::{GpuiRoot, GpuiTextInput, PersonEditState, PersonEditValidation};

/// State for the inline note editor modal.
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

#[derive(Debug)]
pub(crate) struct ExplorerState {
    // People list
    pub(crate) person_lookup: Vec<PersonLookupRow>,
    pub(crate) root_person_id: String,
    pub(crate) selected_person_id: Option<String>,
    pub(crate) people_lookup_loading: bool,

    // Person detail
    pub(crate) person_detail: Option<Arc<PersonDetail>>,
    pub(crate) person_detail_loading: bool,
    pub(crate) person_nav_history: Vec<String>,

    // Person edit form
    pub(crate) person_edit: PersonEditState,

    // Person media/notes/etc.
    pub(crate) person_media: Vec<familybook::db::media::MediaItemRow>,
    pub(crate) person_notes: Vec<familybook::db::media::PersonNoteRow>,
    pub(crate) person_sources: Vec<familybook::db::sources::RichPersonSourceRow>,
    pub(crate) person_memories: Vec<familybook::db::media::PersonMemoryRow>,
    pub(crate) person_timeline: Vec<familybook::db::timeline::TimelineEntry>,
    pub(crate) person_siblings: Vec<familybook::db::tree::PersonSummary>,

    // Quick inline place editing (facts panel)
    pub(crate) quick_birth_place_input: Entity<GpuiTextInput>,
    pub(crate) quick_death_place_input: Entity<GpuiTextInput>,

    // Batch selection
    pub(crate) batch_mode: bool,
    pub(crate) batch_selected: std::collections::HashSet<String>,
    pub(crate) batch_birth_place_input: Entity<GpuiTextInput>,
    pub(crate) batch_death_place_input: Entity<GpuiTextInput>,

    // Pagination
    pub(crate) people_page: usize,
    pub(crate) person_media_page: usize,
    pub(crate) person_media_filter: u8,
    pub(crate) person_media_selected_key: Option<String>,
    pub(crate) people_last_filter: String,

    // Delete confirmation dialogs
    pub(crate) person_delete_confirm: Option<String>,
    pub(crate) rel_delete_confirm: Option<(String, String, String)>,
    pub(crate) note_delete_confirm: Option<(String, String)>, // (person_id, note_key)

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

        let person_edit_input_name = cx.new(|cx| GpuiTextInput::new(cx, "Name"));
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
            person_detail: None,
            person_detail_loading: false,
            person_nav_history: Vec::new(),
            person_edit: PersonEditState {
                mode: false,
                input_name: person_edit_input_name,
                gender: "U".to_string(),
                input_birth_date: person_edit_input_birth_date,
                input_birth_place: person_edit_input_birth_place,
                input_death_date: person_edit_input_death_date,
                input_death_place: person_edit_input_death_place,
                validation: PersonEditValidation::default(),
                auto_edit_after_load: false,
            },
            person_media: Vec::new(),
            person_notes: Vec::new(),
            person_sources: Vec::new(),
            person_memories: Vec::new(),
            person_timeline: Vec::new(),
            person_siblings: Vec::new(),
            quick_birth_place_input: cx.new(|cx| GpuiTextInput::new(cx, "Birth place…")),
            quick_death_place_input: cx.new(|cx| GpuiTextInput::new(cx, "Death place…")),
            batch_mode: false,
            batch_selected: std::collections::HashSet::new(),
            batch_birth_place_input: cx.new(|cx| GpuiTextInput::new(cx, "Birth place…")),
            batch_death_place_input: cx.new(|cx| GpuiTextInput::new(cx, "Death place…")),
            people_page: 0,
            person_media_page: 0,
            person_media_filter: 0,
            person_media_selected_key: None,
            people_last_filter: String::new(),
            person_delete_confirm: None,
            rel_delete_confirm: None,
            note_delete_confirm: None,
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
