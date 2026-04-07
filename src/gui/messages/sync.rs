#[derive(Debug, Clone)]
pub(crate) enum SyncMsg {
    FsLogout,
    FsStartAuth,
    ReloadSyncView,
    StartSync,
    StartStubSync,
    CancelSync,
    StartTreeImport,
    SyncSinglePerson(String),
}
