use std::path::PathBuf;

#[derive(Debug, Clone)]
pub(crate) enum ProjectMsg {
    QuitApp,
    OpenFbook,
    OpenRecentFbook(PathBuf),
    ExportFbook,
    SaveProject,
    NewProject,
    ImportGedcom,
    ImportBackup,
    StartFamilySearchProject,
    CloseProject,
    ConfirmCloseProject,
    DismissCloseProjectConfirm,
    ShowRecentFbooks,
    ResumeStartupRecovery,
    OpenSavedProjectFromRecovery,
    DiscardStartupRecovery,
    ExportGedcom,
    BackupSqlite,
    BackupZip,
    BackupFull7z,
    ConfirmAutoBackupRestore,
    DismissAutoBackupRestore,
    RestoreAutoBackup(PathBuf),
    GedcomSetResolution {
        xref: String,
        resolution: familybook::gedcom::importer::ConflictResolution,
    },
    GedcomConfirmImport,
    GedcomCancelPreview,
}
