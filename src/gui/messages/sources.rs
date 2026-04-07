#[derive(Debug, Clone)]
pub(crate) enum SourcesMsg {
    AddPersonSource(String),
    EditPersonSource {
        person_id: String,
        source_key: String,
    },
    SavePersonSource {
        person_id: String,
        source_key: String,
        form: familybook::db::sources::SourceFormData,
    },
    ConfirmDeletePersonSource {
        person_id: String,
        source_key: String,
    },
    DeletePersonSource {
        person_id: String,
        source_key: String,
    },
    CancelPersonSource,
    SetSourceType(String),
    SetSourceConfidence(String),
    SearchSourceLibrary(String),
    SourceLibraryResults(Vec<familybook::db::sources::SourceLibraryRow>),
    ImportFromLibrary(String),
    SaveSourceToLibrary,
    ToggleFactLink {
        fact_type: String,
    },
}
