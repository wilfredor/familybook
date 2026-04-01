use std::sync::Arc;

use familybook::db::people::PersonLookupRow;
use familybook::db::person_detail::PersonDetail;
use gpui::{AppContext, Context, Entity};

use crate::gui::{GpuiRoot, GpuiTextInput, PersonEditState, PersonEditValidation};
use crate::gui::views::person_form::PersonFormState;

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
    pub(crate) person_sources: Vec<familybook::db::media::PersonSourceRow>,
    pub(crate) person_memories: Vec<familybook::db::media::PersonMemoryRow>,
    pub(crate) person_timeline: Vec<familybook::db::timeline::TimelineEntry>,

    // Pagination
    pub(crate) people_page: usize,
    pub(crate) person_media_page: usize,
    pub(crate) person_media_filter: u8,
    pub(crate) person_media_selected_key: Option<String>,
    pub(crate) people_last_filter: String,

    // Delete confirmation dialogs
    pub(crate) person_delete_confirm: Option<String>,
    pub(crate) rel_delete_confirm: Option<(String, String, String)>,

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
        let person_edit_input_birth_place =
            cx.new(|cx| GpuiTextInput::new(cx, "City, Country..."));
        let person_edit_input_death_date =
            cx.new(|cx| GpuiTextInput::new(cx, "Ej: 15 MAR 1935 · ABT 1960"));
        let person_edit_input_death_place =
            cx.new(|cx| GpuiTextInput::new(cx, "City, Country..."));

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
            people_page: 0,
            person_media_page: 0,
            person_media_filter: 0,
            person_media_selected_key: None,
            people_last_filter: String::new(),
            person_delete_confirm: None,
            rel_delete_confirm: None,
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
