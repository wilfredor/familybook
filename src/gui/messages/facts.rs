#[allow(dead_code)]
#[derive(Debug, Clone)]
pub(crate) enum FactsMsg {
    OpenFactEditor(Option<i64>),
    CloseFactEditor,
    SetFactEditorType(String),
    SaveFact,
    ConfirmDeleteFact(String, i64),
    DeleteFact(String, i64),
    CancelDeleteFact,
    AttachBlobToFact(i64, i64),
    DetachBlobFromFact(i64),
    LoadMarriageFacts,
    MarriageFactsLoaded(Vec<familybook::db::relationship_facts::RelationshipFactRow>),
    OpenMarriageEditor(String),
    CloseMarriageEditor,
    SaveMarriageFact,
    MarriageFactSaved,
}
