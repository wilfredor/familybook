#[derive(Debug, Clone)]
pub(crate) enum NotesMsg {
    AddPersonNote(String),
    EditPersonNote {
        person_id: String,
        note_key: String,
    },
    SavePersonNote {
        person_id: String,
        note_key: String,
        subject: String,
        body: String,
        note_type: String,
    },
    DeletePersonNote {
        person_id: String,
        note_key: String,
    },
    ConfirmDeletePersonNote {
        person_id: String,
        note_key: String,
    },
    CancelPersonNote,
    SetNoteType(String),
}
