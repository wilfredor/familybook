/// All user-initiated events in the FamilyBook GUI.
///
/// This enum serves as a central dispatch hub for app-level actions.
/// UI components emit an `AppMessage` and `GpuiRoot::handle_message` routes
/// it to the appropriate method.
use std::path::PathBuf;

use crate::gui::View;

pub(crate) mod book;
pub(crate) mod dna;
pub(crate) mod explorer;
pub(crate) mod facts;
pub(crate) mod historical;
pub(crate) mod media;
pub(crate) mod notes;
pub(crate) mod project;
pub(crate) mod sources;
pub(crate) mod sync;
pub(crate) mod tree;
pub(crate) mod ui;

pub(crate) use book::BookMsg;
pub(crate) use dna::DnaMsg;
pub(crate) use explorer::ExplorerMsg;
pub(crate) use facts::FactsMsg;
pub(crate) use historical::HistoricalMsg;
pub(crate) use media::MediaMsg;
pub(crate) use notes::NotesMsg;
pub(crate) use project::ProjectMsg;
pub(crate) use sources::SourcesMsg;
pub(crate) use sync::SyncMsg;
pub(crate) use tree::TreeMsg;
pub(crate) use ui::UiMsg;

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub(crate) enum AppMessage {
    // ─── Wrapped domains already migrated ──────────────────────────────────────
    Ui(UiMsg),
    Explorer(ExplorerMsg),
    Project(ProjectMsg),
    Sync(SyncMsg),
    Historical(HistoricalMsg),
    Book(BookMsg),
    Tree(TreeMsg),
    Notes(NotesMsg),
    Sources(SourcesMsg),
    Media(MediaMsg),
    Facts(FactsMsg),

    // ─── Navigation ────────────────────────────────────────────────────────────
    /// Switch to a different top-level view.
    NavigateTo(View),

    // ─── Person / Explorer ─────────────────────────────────────────────────────
    /// User clicked a person in the people list (resets back-navigation).
    SelectPerson(String),
    /// User clicked a person link *within* the detail panel (pushes back-nav).
    NavigateToPerson(String),
    /// Navigate back to the previous person in history.
    NavigateBack,
    /// Reload the current person's detail panel.
    RefreshPersonDetail,
    /// Begin editing the currently viewed person.
    BeginPersonEdit,
    /// Cancel the edit form without saving.
    CancelPersonEdit,
    /// Save the current person-edit form.
    SavePersonEdit,
    /// Delete a person after confirmation.
    DeletePerson(String),
    /// Open the delete-person confirmation dialog.
    ConfirmDeletePerson(String),
    /// Dismiss the delete-person confirmation dialog.
    DismissDeletePersonConfirm,

    // ─── Relationship management ────────────────────────────────────────────────
    // NOTE: OpenRelLinkMode was removed from this enum because `open_rel_link_mode`
    // requires a `&mut Window` argument that is not available inside
    // `handle_message`. Call `this.open_rel_link_mode(...)` directly from
    // view listeners (see explorer_rels.rs for examples).
    /// Close the rel-link panel without saving.
    CloseRelLinkMode,
    /// Confirm linking an existing person (after searching).
    DoLinkExistingPerson(String),
    /// Toggle expand/collapse of a historical event in the timeline.
    /// Key is "{year}_{title}" — stable for the lifetime of the person view.
    ToggleHistoricalEvent(String),
    /// Set the hovered relative row (None = no row hovered).
    HoverRelative(Option<String>),
    /// Open the relationship-delete confirmation dialog.
    ConfirmDeleteRel {
        person_id: String,
        relation_type: String,
        related_person_id: String,
    },
    /// Dismiss the relationship-delete confirmation dialog.
    DismissDeleteRelConfirm,
    /// Execute the relationship deletion.
    DeleteRel {
        person_id: String,
        relation_type: String,
        related_person_id: String,
    },

    // ─── Person form (modal, new person) ───────────────────────────────────────
    /// Open the new-person modal with a given context (e.g. AsFatherOf).
    OpenPersonForm(crate::gui::views::person_form::FormContext),
    /// Close / cancel the new-person modal.
    ClosePersonForm,
    /// Submit the new-person modal form.
    SubmitPersonForm,

    // ─── People list / search ───────────────────────────────────────────────────
    /// Change the people list filter string.
    SetPeopleFilter(String),
    /// Go to a specific page of the people list.
    SetPeoplePage(usize),
    // Batch edit
    ToggleBatchMode,
    BatchTogglePerson(String),
    BatchSelectAll,
    BatchClearSelection,
    BatchApplyDeathPlace(String),
    BatchMarkDeceased,
    /// Quick inline set of birth/death place from the facts panel (no full edit mode needed).
    QuickSetBirthPlace(String, String), // (person_id, place)
    QuickSetDeathPlace(String, String), // (person_id, place)

    // ─── Places autocomplete (Fase 24) ─────────────────────────────────────────
    /// Trigger a places DB search for the birth place field.
    PlacesSearchBirth(String),
    /// Trigger a places DB search for the death place field.
    PlacesSearchDeath(String),
    /// User selected a suggestion for birth place — fill the input and clear list.
    PlacesSelectBirth(String),
    /// User selected a suggestion for death place — fill the input and clear list.
    PlacesSelectDeath(String),
    /// Dismiss all places suggestions without selecting.
    PlacesDismiss,

    // ─── Matches view (tab 2) ───────────────────────────────────────────────────
    /// Apply a name filter to the matches table (resets page + selection).
    SetMatchesFilter(String),
    /// Toggle sort column; same column flips direction, new column → descending.
    SetMatchesSort(u8),
    /// Go to a page in the matches table.
    SetMatchesPage(usize),
    /// Select a match by name for the detail panel (None = deselect).
    SelectMatch(Option<String>),
    /// Switch the matches view between table (0) and painter (1).
    SetMatchesViewMode(u8),
    /// Switch the Cromosomas tab between ideogram (0) and SNP table (1).
    SetChromosomesViewMode(u8),
    /// Switch the Análisis tab sub-nav: 0=Parentesco, 1=Clusters, 2=ROH.
    SetAnalysisSubTab(u8),

    // ─── Tree ───────────────────────────────────────────────────────────────────
    /// Load tree for a new root person ID.
    LoadTreeForRoot(String),
    /// Reload the current tree.
    ReloadTree,
    /// Expand siblings of a tree node.
    ExpandSiblings(String),
    /// Collapse siblings of a tree node.
    CollapseSiblings(String),
    /// Toggle ancestor expansion for a node.
    ToggleAncestors(String),
    /// Toggle children expansion for a node.
    ToggleChildren(String),
    /// Set the active spouse shown in the family tree.
    SetActiveSpouse(Option<String>),
    /// Toggle the spouse picker context menu.
    ToggleSpouseMenu,
    /// Open the inline node-add menu for a tree node.
    OpenNodeAddMenu(String),
    /// Close the inline node-add menu.
    CloseNodeAddMenu,
    /// Change the pedigree depth (number of ancestor generations).
    SetPedigreeDepth(usize),
    /// Switch the tree layout presentation.
    SetTreeLayoutMode(crate::gui::views::tree::TreeLayoutMode),
    /// Switch the fan-chart presentation variant.
    SetTreeFanChartStyle(crate::gui::views::tree::FanChartStyle),
    /// Export the tree as SVG.
    ExportTreeSvg,
    /// Export the tree as PDF.
    ExportTreePdf,
    /// Print the tree.
    PrintTree,

    // ─── Media ─────────────────────────────────────────────────────────────────
    /// Set media filter (0=all, 1=image, 2=document, 3=audio, 4=video).
    SetMediaFilter(u8),
    /// Go to a media page.
    SetMediaPage(usize),
    /// Select a media item by key.
    SelectMedia(Option<String>),
    /// Import a local file and attach it to a person's media gallery (stored as BLOB).
    ImportLocalMediaFile(String), // person_id
    /// Remove a locally attached media item (only items with status='local').
    DeleteLocalMediaItem(String, String), // (person_id, media_key)
    /// Hover state for media blob tiles.
    HoverMediaBlob(Option<i64>),
    /// Open delete confirmation for a media blob.
    ConfirmDeleteMediaBlob {
        person_id: String,
        blob_id: i64,
    },
    /// Dismiss media blob delete confirmation.
    DismissDeleteMediaBlobConfirm,
    /// Execute media blob deletion.
    ExecuteDeleteMediaBlob {
        person_id: String,
        blob_id: i64,
    },
    /// Set a media blob as the person's profile portrait.
    SetProfileMedia {
        person_id: String,
        blob_id: i64,
    },
    /// Clear the person's profile portrait blob.
    ClearProfileMedia {
        person_id: String,
    },
    /// Promote a media blob to a source library entry.
    PromoteMediaToSource {
        person_id: String,
        blob_id: i64,
    },
    /// Open a media blob (extract to temp and open with system app).
    OpenMediaBlob {
        person_id: String,
        blob_id: i64,
    },

    // ─── Project management ─────────────────────────────────────────────────
    /// Quick save to current_fbook_path, or picker if none
    SaveProject,
    /// Create a new empty project backed by a `.fbook`
    NewProject,
    /// Open a .fbook file (shows file picker, then imports)
    OpenFbook,
    /// Start the "new project from FamilySearch" flow
    StartFamilySearchProject,
    /// Show the "recent projects" modal overlay
    ShowRecentFbooks,
    /// Open a specific .fbook file from the recent list
    OpenRecentFbook(PathBuf),
    /// Request app quit, respecting pending save/close semantics.
    QuitApp,
    /// Show confirmation dialog before closing without saving
    CloseProject,
    /// User confirmed: proceed with close/new project
    ConfirmCloseProject,
    /// User cancelled the close confirmation
    DismissCloseProjectConfirm,
    /// Resume the local recovered workspace from the previous session.
    ResumeStartupRecovery,
    /// Discard the recovered local workspace and open the saved .fbook version.
    OpenSavedProjectFromRecovery,
    /// Discard the recovered local workspace without opening anything else.
    DiscardStartupRecovery,

    // ─── Backup / Data ─────────────────────────────────────────────────────────
    /// Back up DB as a SQLite file.
    BackupSqlite,
    /// Back up as full ZIP archive.
    BackupZip,
    /// Back up as full 7z archive.
    BackupFull7z,
    /// Export GEDCOM.
    ExportGedcom,
    /// Export project as .fbook.
    ExportFbook,
    /// Create a new project from a backup archive or database file.
    ImportBackup,
    /// Import a .fbook project file.
    ImportFbook,
    /// Create a new project from a GEDCOM file.
    ImportGedcom,
    /// Restore an automatic backup.
    RestoreAutoBackup(PathBuf),
    /// Confirm the auto-backup restore dialog.
    ConfirmAutoBackupRestore,
    /// Dismiss the auto-backup restore dialog.
    DismissAutoBackupRestore,

    // ─── DNA ───────────────────────────────────────────────────────────────────
    /// Load DNA data for a person.
    LoadDnaForPerson(String),
    /// Switch the DNA tab.
    SetDnaTab(u8),
    /// Import DNA segments CSV.
    ImportDnaSegments,
    /// Import raw SNPs.
    ImportDnaRawSnps,
    /// Toggle the DNA person picker.
    ToggleDnaPersonPicker,
    /// Toggle the DNA import dropdown menu.
    ToggleDnaImportMenu,
    /// Toggle the secondary-tabs overflow dropdown.
    ToggleDnaTabOverflow,
    /// Open the inline person picker for DNA import (0 = raw SNPs, 1 = segments).
    OpenDnaImportPicker(u8),
    /// A person was selected from the DNA import picker — run the pending import.
    DnaImportPickerSelectPerson(String),
    /// Load the SNP markers list for the Markers tab (filter + page).
    LoadSnpMarkers {
        filter: String,
        page: usize,
    },
    /// Navigate to a specific SNP page (keeps current filter).
    SetSnpPage(usize),
    /// Select a chromosome for the detail panel (None = back to overview).
    SelectChromosome(Option<String>),
    /// Select a SNP row index for the inline detail card.
    SelectSnpRow(Option<usize>),
    /// Run ROH detection for the currently loaded DNA person.
    LoadRoh,
    /// Load / refresh the trait database table.
    LoadTraitDb {
        filter: String,
        page: usize,
    },
    /// Navigate to a trait-db page.
    SetTraitDbPage(usize),
    /// Select a trait row by index (None = deselect).
    SelectTraitRow(Option<usize>),
    /// Open the add/edit form (None = blank new form, Some(idx) = prefill from row).
    OpenTraitForm(Option<usize>),
    /// Close the trait form without saving.
    CloseTraitForm,
    /// Validate and save the current trait form (insert or update).
    SaveTraitForm,
    /// Delete a trait entry by its composite primary key.
    DeleteTrait {
        rsid: String,
        category: String,
        trait_name: String,
        allele: String,
    },
    /// Set the category dropdown in the trait form.
    SetTraitFormCategory(String),
    /// Select a match in the kinship tab (None = deselect).
    SelectKinshipMatch(Option<usize>),
    /// Compute triangulation groups from the loaded match segments.
    ComputeTriangulation,
    /// Toggle the kinship right panel between match detail and triangulation.
    ToggleKinshipPanel,
    /// Open file-picker and bulk-import traits from a CSV/TSV.
    ImportTraitsCsv,
    /// Dismiss the trait import result notification.
    DismissTraitImportResult,
    /// Load genome-wide SNP QC statistics for the current person.
    LoadSnpGenomeStats,
    /// Run IBD segment clustering for the current matches.
    ComputeClusters,
    /// Select a cluster by index (None = deselect).
    SelectCluster(Option<usize>),
    /// Toggle display of singleton clusters (size = 1).
    ToggleClusterSingletons,
    /// Open the inline rename editor for a cluster.
    BeginRenameCluster(usize),
    /// Confirm rename: apply the text from cluster_rename_input to the cluster.
    ConfirmRenameCluster(usize),
    /// Cancel cluster rename without saving.
    CancelRenameCluster,
    /// Set the user-assigned branch label for a cluster.
    SetClusterBranch {
        cluster_id: usize,
        branch: String,
    },
    /// Toggle excluded status of a match (outlier hidden from its cluster).
    ToggleMatchExcluded(String),
    /// Select a chromosome in the chromosome browser (None = back to overview).
    SelectBrowserChromosome(Option<String>),
    /// Start downloading SNP annotations from Ensembl for the current person.
    DownloadSnpAnnotations,
    /// Received a progress update during SNP annotation download.
    SnpAnnotationProgress(usize, usize),
    /// Dismiss the SNP annotation download result banner.
    DismissSnpAnnotResult,
    /// Load / refresh the SNP library (global trait reference, tab 12).
    LoadSnpLibrary {
        filter: String,
        category: String,
        page: usize,
    },
    /// Navigate to a SNP library page (keeps current filter + category).
    SetSnpLibPage(usize),
    /// Set the category filter for the SNP library.
    SetSnpLibCategory(String),
    /// Select a SNP library row by index (None = deselect).
    SelectSnpLibEntry(Option<usize>),
    /// Fetch the SNPedia summary for a single RSID (on-demand, from the detail panel).
    FetchSnpediaPage(String),
    /// Received result from a SNPedia fetch: (rsid, summary or None if not found).
    SnpediaPageResult {
        rsid: String,
        summary: Option<String>,
    },
    /// Export DNA data (matches + segments + clusters) to CSV files in `dir`.
    ExportDnaCsv,
    /// Export only DNA matches to a CSV file.
    ExportDnaMatchesCsv,
    /// Export only shared segments to a CSV file.
    ExportDnaSegmentsCsv,
    /// Export traits to a CSV file.
    ExportDnaTraitsCsv,
    /// Export ethnicity data to a CSV file.
    ExportDnaEthnicityCsv,
    /// Toggle the DNA export dropdown menu.
    ToggleDnaExportMenu,
    /// Export completed: show result message.
    DnaExportDone(String),

    // ─── Tree-link (match → tree person) ─────────────────────────────────────
    /// Load (or compute + save) tree-link candidates for the selected match.
    SuggestMatchLinks {
        match_name: String,
    },
    /// Accept a tree-link candidate (persists as `accepted`).
    AcceptMatchLink {
        match_name: String,
        candidate_person_id: String,
    },
    /// Reject a tree-link candidate (persists as `rejected`).
    RejectMatchLink {
        match_name: String,
        candidate_person_id: String,
    },
    /// Defer all pending candidates for the selected match.
    DeferMatchLink {
        match_name: String,
    },
    /// Async result: loaded candidates + refreshed status map.
    MatchLinksLoaded {
        match_name: String,
        candidates: Vec<(familybook::dna::TreeLinkCandidate, String)>,
        status_map: std::collections::HashMap<String, String>,
    },

    // ─── X-DNA filter (Fase 8) ───────────────────────────────────────────────
    /// Toggle the "Solo X-DNA" filter in the Matches tab.
    ToggleXDnaFilter,

    // ─── Kit Comparator (Fase 13) ────────────────────────────────────────────
    /// Add a person's kit to the comparator (up to 6).
    AddCompareKit {
        person_id: String,
        name: String,
    },
    /// Remove a kit at `index` from the comparator.
    RemoveCompareKit(usize),
    /// Filter the comparator table to a specific chromosome (None = all).
    SetCompareChrFilter(Option<String>),
    /// Segments loaded async for the current kit selection.
    CompareKitsLoaded(Vec<crate::gui::state::dna_state::CompareSegmentRow>),

    // ─── Match prioritizer (Fase 3) ──────────────────────────────────────────
    /// Toggle between "Lista" (false) and "Cola de trabajo" (true) in Tab 2.
    ToggleMatchWorkQueue,
    /// (Re)compute priority scores for all matches of `person_id`.
    RecalculateMatchPriorities {
        person_id: String,
    },
    /// Async result: scores keyed by match_name.
    MatchPrioritiesLoaded {
        person_id: String,
        scores: std::collections::HashMap<String, f32>,
        reasons: std::collections::HashMap<String, Vec<String>>,
        analyzed: std::collections::HashSet<String>,
    },
    /// Mark a single match as analyzed (or un-mark it).
    ToggleMatchAnalyzed {
        person_id: String,
        match_name: String,
    },

    // ─── Research cases (Fase 4) ────────────────────────────────────────────
    /// Load all cases for `person_id` from DB.
    LoadCases {
        person_id: String,
    },
    /// Async result: list of cases loaded from DB.
    CasesLoaded {
        person_id: String,
        cases: Vec<familybook::db::cases::ResearchCase>,
    },
    /// Create a new research case.
    NewCase {
        person_id: String,
        title: String,
        objective: String,
    },
    /// Async: a case was just created; update state with new case.
    CaseCreated {
        case: familybook::db::cases::ResearchCase,
    },
    /// Change the status of a case ("active" / "paused" / "closed").
    SetCaseStatus {
        case_id: i64,
        status: String,
    },
    /// Select a case by index in the cases list (or deselect with None).
    SelectCase {
        index: Option<usize>,
    },
    /// Add the currently selected DNA match to the given case.
    AddMatchToCase {
        case_id: i64,
        match_name: String,
    },
    /// Remove a match from a case.
    RemoveMatchFromCase {
        case_id: i64,
        match_name: String,
    },
    /// Async result: matches linked to a case.
    CaseMatchesLoaded {
        case_id: i64,
        matches: Vec<(String, String)>,
    },
    /// Toggle visibility of the "new case" form.
    ToggleCaseForm,

    // ─── Case History (Fase 14) ──────────────────────────────────────────────
    /// Load the event history for a case.
    LoadCaseHistory {
        case_id: i64,
    },
    /// Async result: events loaded for `case_id`.
    CaseHistoryLoaded {
        case_id: i64,
        events: Vec<familybook::db::case_events::CaseEvent>,
    },
    /// Append a free-text note to the case timeline.
    AddCaseNote {
        case_id: i64,
        text: String,
    },

    // ─── Conflict detector (Fase 5) ─────────────────────────────────────────
    /// Detect + persist DNA-tree conflicts for `person_id`.
    RunConflictDetection {
        person_id: String,
    },
    /// Async result: conflicts loaded / detected for `person_id`.
    ConflictsLoaded {
        person_id: String,
        conflicts: Vec<familybook::dna::conflict_detector::DnaConflict>,
    },
    /// Set the status of a conflict (acknowledged / deferred / active).
    SetConflictStatus {
        conflict_id: i64,
        status: String,
    },

    // ─── MRCA Hypotheses (Fase 6) ────────────────────────────────────────────
    /// Generate + persist MRCA hypotheses for the active case of `person_id`.
    GenerateMrcaHypotheses {
        case_id: i64,
        person_id: String,
    },
    /// Async result: hypotheses loaded / generated for `case_id`.
    MrcaHypothesesLoaded {
        case_id: i64,
        hypotheses: Vec<familybook::dna::mrca::MrcaHypothesis>,
    },
    /// Update status of a hypothesis ("active" | "validated" | "discarded").
    SetHypothesisStatus {
        hypothesis_id: i64,
        status: String,
    },
    /// Select hypothesis at `index` as primary; None deselects.
    SelectHypothesis {
        index: Option<usize>,
    },
    /// Set the secondary hypothesis for side-by-side compare.
    SetCompareHypothesis {
        index: Option<usize>,
    },
    /// Change filter shown in hypotheses tab.
    SetHypothesesFilter {
        filter: String,
    },

    // ─── Haplogroup determination (snipsa engine) ────────────────────────────
    /// Import a Y-DNA or mtDNA mutation database JSON file (snipsa format).
    /// The string is `"Y"` or `"MT"`.
    ImportHaplogroupDb(String),
    /// DB import finished; carries a result/error description.
    HaplogroupDbImported(String),
    /// Run haplogroup scoring for the current person.
    ComputeHaplogroups,
    /// Computation finished; carries (y_scores_json, mt_scores_json) or an error.
    HaplogroupsComputed(Result<String, String>),
    /// Dismiss the haplogroup result banner.
    DismissHaplogroupResult,

    // ─── Dedupe ─────────────────────────────────────────────────────────────────
    /// Merge two duplicate person records.
    MergeDuplicates {
        keep_id: String,
        drop_id: String,
    },
    /// Dismiss a duplicate candidate without merging.
    SkipDuplicate {
        keep_id: String,
        drop_id: String,
    },
    /// Go to a dedupe page.
    SetDedupePage(usize),
    /// Reload the dedupe candidates list.
    ReloadDedupe,

    // ─── Historical events ──────────────────────────────────────────────────────
    /// Show the historical event add form.
    ShowHistoricalForm,
    /// Hide the historical event form.
    HideHistoricalForm,
    /// Save the historical event form.
    SaveHistoricalForm,
    /// Delete a historical event.
    DeleteHistoricalEvent(i64),
    /// Sync historical events from online sources.
    SyncHistoricalEvents,
    /// Go to a historical events page.
    SetHistoricalPage(usize),
    /// Year range slider events.
    YearSliderMouseDown {
        thumb: u8,
        screen_x: f32,
    },
    YearSliderMouseMove {
        screen_x: f32,
    },
    YearSliderMouseUp,

    // ─── Book ───────────────────────────────────────────────────────────────────
    /// Reload the book markdown.
    ReloadBook,
    /// Export book as PDF.
    ExportBookPdf,
    /// F8: export book in the format selected in BookConfig.
    ExportBookFormatted,
    /// Export a family group sheet for the given person as an HTML file.
    ExportFamilyGroupSheet(String),

    // ─── Sync / FamilySearch ────────────────────────────────────────────────────
    /// Start a FamilySearch sync operation.
    StartSync,
    /// Cancel the running sync.
    CancelSync,
    /// Start a FamilySearch tree import.
    StartTreeImport,
    /// Start a stub sync pass.
    StartStubSync,
    /// Sync a single person (by ID) from FamilySearch.
    SyncSinglePerson(String),
    /// Reload the sync view.
    ReloadSyncView,

    // ─── FamilySearch auth / settings ──────────────────────────────────────────
    /// Begin FamilySearch OAuth login.
    FsStartAuth,
    /// Cancel an in-progress OAuth login.
    FsCancelAuth,
    /// Submit the OAuth callback URL.
    FsSubmitCallback,
    /// Log out from FamilySearch.
    FsLogout,
    /// Save FamilySearch configuration.
    FsSaveConfig,
    /// Save the root person ID from the settings panel.
    SaveSettingsRootPerson,

    // ─── Connections view ───────────────────────────────────────────────────────
    /// Find the relationship path between two people.
    FindConnection,
    /// Switch connections view to hub mode.
    SetConnectionHubMode(bool),
    /// Find multi-connections in hub mode.
    FindHubConnections,
    /// Add a person to the hub list.
    AddHubPerson(String),
    /// Remove a person from the hub list.
    RemoveHubPerson(String),

    // ─── Sources CRUD (Fase 17) ─────────────────────────────────────────────────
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
    PersonSourceSaved(String),
    // Library
    SearchSourceLibrary(String),
    SourceLibraryResults(Vec<familybook::db::sources::SourceLibraryRow>),
    ImportFromLibrary(String), // library_key → prefill editor
    SaveSourceToLibrary,
    // Fact links
    ToggleFactLink {
        fact_type: String,
    },

    // ─── Notes CRUD (Fase 16) ───────────────────────────────────────────────────
    /// Open the note editor for a new note on a person.
    AddPersonNote(String),
    /// Open the note editor to edit an existing note.
    EditPersonNote {
        person_id: String,
        note_key: String,
    },
    /// Save (upsert) a note — called by the editor's Save button.
    SavePersonNote {
        person_id: String,
        note_key: String,
        subject: String,
        body: String,
        note_type: String,
    },
    /// Delete a note (after confirmation).
    DeletePersonNote {
        person_id: String,
        note_key: String,
    },
    /// Confirm dialog before deletion.
    ConfirmDeletePersonNote {
        person_id: String,
        note_key: String,
    },
    /// Cancel the note editor without saving.
    CancelPersonNote,
    /// Set the note_type selector in the editor.
    SetNoteType(String),
    /// Reload notes list for the current person after a mutation.
    PersonNoteSaved(String),

    // ─── Status / Info ──────────────────────────────────────────────────────────
    /// Reload the DB status for the Info view.
    ReloadDbStatus,
    /// Load extended stats (geography, longevity, surnames) for the Info panel.
    LoadExtendedStats,
    /// Received extended stats from background thread.
    ExtendedStatsLoaded(familybook::db::status::ExtendedDbStats),
    /// Toggle one of the three collapsible extended-stats sections (0=geo, 1=longevity, 2=surnames).
    ToggleStatsSection(u8),

    // ─── UI / Theme / Language ──────────────────────────────────────────────────
    /// Toggle between light and dark theme.
    ToggleTheme,
    /// Set a specific theme mode.
    SetTheme(crate::gui::theme::ThemeMode),
    /// Toggle the theme combo-box.
    ToggleThemeCombo,
    /// Set the app language.
    SetLanguage(crate::gui::i18n::Lang),
    /// Toggle the language combo-box.
    ToggleLangCombo,
    /// Dismiss the current notice banner.
    DismissNotice,
    /// Set the reopen-last-project preference (persisted to DB).
    SetReopenLastProject(bool),
    /// Undo last person field edit.
    UndoPersonEdit,
    /// Redo last undone person field edit.
    RedoPersonEdit,
    /// Open/close the global search palette (Cmd+K).
    ToggleGlobalSearch,
    /// Open/close the keyboard shortcuts overlay (? key).
    ToggleShortcutsOverlay,
    /// Navigate to a person from the global search palette.
    GlobalSearchNavigate(String),
    /// Fetch DNA matches from FamilySearch for the currently loaded DNA person.
    ImportDnaMatchesFromFs,
    /// Highlight a set of person IDs in the tree and navigate to Tree view.
    HighlightPathInTree(Vec<String>),
    /// Clear the current path highlight in the tree.
    ClearTreePathHighlight,

    // ─── GEDCOM Import Preview (F26) ───────────────────────────────────────────
    /// Set the resolution for a single conflict (xref → resolution).
    GedcomSetResolution {
        xref: String,
        resolution: familybook::gedcom::importer::ConflictResolution,
    },
    /// User confirmed the import — run the actual DB write with current resolutions.
    GedcomConfirmImport,
    /// User cancelled the preview modal — discard the pending import.
    GedcomCancelPreview,

    // ─── Explorer Advanced Filters (F29) ─────────────────────────────────────
    /// Toggle the filter panel in the Explorer.
    ToggleExplorerFilterPanel,
    /// Set deceased filter: 0 = all, 1 = living, 2 = deceased.
    SetFilterDeceased(u8),
    /// Set gender filter: None = all, Some("M") / Some("F").
    SetFilterGender(Option<String>),
    /// Clear all advanced filters and reset to showing all.
    ClearExplorerFilters,

    // ─── Fact Editor (F30) ───────────────────────────────────────────────────
    /// Open the fact editor. None = new fact; Some(id) = edit existing.
    OpenFactEditor(Option<i64>),
    /// Close the fact editor without saving.
    CloseFactEditor,
    /// Change the fact_type field in the editor.
    SetFactEditorType(String),
    /// Save the current fact (insert or update).
    SaveFact,
    /// DB write completed — reload person detail.
    FactSaved,
    /// Request delete confirmation for a fact.
    ConfirmDeleteFact(String, i64), // (person_id, fact_id)
    /// Confirmed — execute the delete.
    DeleteFact(String, i64),
    /// Dismiss delete confirmation without deleting.
    CancelDeleteFact,
    /// DB delete completed — reload person detail.
    FactDeleted,
    /// Attach a media blob to the fact currently being edited (or saved blob_id + fact_id).
    AttachBlobToFact(i64, i64), // (blob_id, fact_id)
    /// Detach a media blob from its fact.
    DetachBlobFromFact(i64), // blob_id

    // ─── Marriage editor (F32) ────────────────────────────────────────────
    /// Load marriage facts for the current person (called after detail load).
    LoadMarriageFacts,
    /// Marriage facts loaded from DB.
    MarriageFactsLoaded(Vec<familybook::db::relationship_facts::RelationshipFactRow>),
    /// Open the inline editor for a spouse's marriage date/place.
    OpenMarriageEditor(String), // spouse_id
    /// Close without saving.
    CloseMarriageEditor,
    /// Save the marriage fact to DB.
    SaveMarriageFact,
    /// DB write completed.
    MarriageFactSaved,

    // ─── Descendants tree on-demand (F33) ────────────────────────────────────
    /// Toggle the descendants section — loads on first expand.
    ToggleDescendantsSection,
    /// Descendants tree loaded.
    DescendantsLoaded(std::sync::Arc<familybook::db::tree::DescendantsTree>),

    // ─── Historical events on-demand ─────────────────────────────────────────
    /// Toggle the historical events group — loads on first expand.
    ToggleHistoricalGroup,
    /// Historical events loaded from DB.
    HistoricalEventsLoaded(Vec<familybook::db::timeline::TimelineEntry>),

    // ─── Anniversaries (F28) ──────────────────────────────────────────────────
    /// Trigger async load of upcoming anniversaries.
    LoadAnniversaries,
    /// Anniversaries query completed.
    AnniversariesLoaded(Vec<familybook::db::anniversaries::AnniversaryEntry>),
    /// Change the look-ahead window (days).
    AnniversariesSetWindow(u32),
}

impl From<UiMsg> for AppMessage {
    fn from(value: UiMsg) -> Self {
        Self::Ui(value)
    }
}

impl From<ExplorerMsg> for AppMessage {
    fn from(value: ExplorerMsg) -> Self {
        Self::Explorer(value)
    }
}

impl From<TreeMsg> for AppMessage {
    fn from(value: TreeMsg) -> Self {
        Self::Tree(value)
    }
}

impl From<NotesMsg> for AppMessage {
    fn from(value: NotesMsg) -> Self {
        Self::Notes(value)
    }
}

impl From<SourcesMsg> for AppMessage {
    fn from(value: SourcesMsg) -> Self {
        Self::Sources(value)
    }
}

impl From<ProjectMsg> for AppMessage {
    fn from(value: ProjectMsg) -> Self {
        Self::Project(value)
    }
}

impl From<DnaMsg> for AppMessage {
    fn from(value: DnaMsg) -> Self {
        match value {
            DnaMsg::ToggleDnaPersonPicker => Self::ToggleDnaPersonPicker,
            DnaMsg::ToggleDnaImportMenu => Self::ToggleDnaImportMenu,
            DnaMsg::ToggleDnaExportMenu => Self::ToggleDnaExportMenu,
            DnaMsg::DnaImportPickerSelectPerson(person_id) => {
                Self::DnaImportPickerSelectPerson(person_id)
            }
            DnaMsg::OpenDnaImportPicker(tab) => Self::OpenDnaImportPicker(tab),
            DnaMsg::ImportDnaMatchesFromFs => Self::ImportDnaMatchesFromFs,
            DnaMsg::ImportTraitsCsv => Self::ImportTraitsCsv,
            DnaMsg::SetDnaTab(tab) => Self::SetDnaTab(tab),
            DnaMsg::ToggleDnaTabOverflow => Self::ToggleDnaTabOverflow,
            DnaMsg::LoadTraitDb { filter, page } => Self::LoadTraitDb { filter, page },
            DnaMsg::OpenTraitForm(index) => Self::OpenTraitForm(index),
            DnaMsg::SetTraitDbPage(page) => Self::SetTraitDbPage(page),
            DnaMsg::DismissTraitImportResult => Self::DismissTraitImportResult,
            DnaMsg::SelectTraitRow(row) => Self::SelectTraitRow(row),
            DnaMsg::DeleteTrait {
                rsid,
                category,
                trait_name,
                allele,
            } => Self::DeleteTrait {
                rsid,
                category,
                trait_name,
                allele,
            },
            DnaMsg::CloseTraitForm => Self::CloseTraitForm,
            DnaMsg::SetTraitFormCategory(category) => Self::SetTraitFormCategory(category),
            DnaMsg::SaveTraitForm => Self::SaveTraitForm,
            DnaMsg::SelectKinshipMatch(index) => Self::SelectKinshipMatch(index),
            DnaMsg::ToggleKinshipPanel => Self::ToggleKinshipPanel,
            DnaMsg::LoadSnpMarkers { filter, page } => Self::LoadSnpMarkers { filter, page },
            DnaMsg::LoadRoh => Self::LoadRoh,
            DnaMsg::LoadSnpGenomeStats => Self::LoadSnpGenomeStats,
            DnaMsg::DownloadSnpAnnotations => Self::DownloadSnpAnnotations,
            DnaMsg::SetChromosomesViewMode(mode) => Self::SetChromosomesViewMode(mode),
            DnaMsg::SelectChromosome(chromosome) => Self::SelectChromosome(chromosome),
            DnaMsg::SetSnpPage(page) => Self::SetSnpPage(page),
            DnaMsg::DismissSnpAnnotResult => Self::DismissSnpAnnotResult,
            DnaMsg::SelectSnpRow(index) => Self::SelectSnpRow(index),
            DnaMsg::LoadSnpLibrary {
                filter,
                category,
                page,
            } => Self::LoadSnpLibrary {
                filter,
                category,
                page,
            },
            DnaMsg::SetSnpLibCategory(category) => Self::SetSnpLibCategory(category),
            DnaMsg::SetSnpLibPage(page) => Self::SetSnpLibPage(page),
            DnaMsg::SelectSnpLibEntry(index) => Self::SelectSnpLibEntry(index),
            DnaMsg::FetchSnpediaPage(rsid) => Self::FetchSnpediaPage(rsid),
            DnaMsg::SnpediaPageResult { rsid, summary } => {
                Self::SnpediaPageResult { rsid, summary }
            }
            DnaMsg::SelectBrowserChromosome(chromosome) => {
                Self::SelectBrowserChromosome(chromosome)
            }
            DnaMsg::ComputeClusters => Self::ComputeClusters,
            DnaMsg::ToggleClusterSingletons => Self::ToggleClusterSingletons,
            DnaMsg::ConfirmRenameCluster(cluster_id) => Self::ConfirmRenameCluster(cluster_id),
            DnaMsg::CancelRenameCluster => Self::CancelRenameCluster,
            DnaMsg::SelectCluster(index) => Self::SelectCluster(index),
            DnaMsg::BeginRenameCluster(cluster_id) => Self::BeginRenameCluster(cluster_id),
            DnaMsg::SetClusterBranch { cluster_id, branch } => {
                Self::SetClusterBranch { cluster_id, branch }
            }
            DnaMsg::ToggleMatchExcluded(match_name) => Self::ToggleMatchExcluded(match_name),
            DnaMsg::GenerateMrcaHypotheses { case_id, person_id } => {
                Self::GenerateMrcaHypotheses { case_id, person_id }
            }
            DnaMsg::SetHypothesesFilter { filter } => Self::SetHypothesesFilter { filter },
            DnaMsg::SelectHypothesis { index } => Self::SelectHypothesis { index },
            DnaMsg::SetCompareHypothesis { index } => Self::SetCompareHypothesis { index },
            DnaMsg::SetHypothesisStatus {
                hypothesis_id,
                status,
            } => Self::SetHypothesisStatus {
                hypothesis_id,
                status,
            },
            DnaMsg::ToggleCaseForm => Self::ToggleCaseForm,
            DnaMsg::NewCase {
                person_id,
                title,
                objective,
            } => Self::NewCase {
                person_id,
                title,
                objective,
            },
            DnaMsg::CaseCreated { case } => Self::CaseCreated { case },
            DnaMsg::SelectCase { index } => Self::SelectCase { index },
            DnaMsg::CasesLoaded { person_id, cases } => Self::CasesLoaded { person_id, cases },
            DnaMsg::SetCaseStatus { case_id, status } => Self::SetCaseStatus { case_id, status },
            DnaMsg::AddMatchToCase {
                case_id,
                match_name,
            } => Self::AddMatchToCase {
                case_id,
                match_name,
            },
            DnaMsg::RemoveMatchFromCase {
                case_id,
                match_name,
            } => Self::RemoveMatchFromCase {
                case_id,
                match_name,
            },
            DnaMsg::AddCaseNote { case_id, text } => Self::AddCaseNote { case_id, text },
            DnaMsg::CaseMatchesLoaded { case_id, matches } => {
                Self::CaseMatchesLoaded { case_id, matches }
            }
            DnaMsg::LoadCaseHistory { case_id } => Self::LoadCaseHistory { case_id },
            DnaMsg::CaseHistoryLoaded { case_id, events } => {
                Self::CaseHistoryLoaded { case_id, events }
            }
            DnaMsg::RunConflictDetection { person_id } => Self::RunConflictDetection { person_id },
            DnaMsg::ConflictsLoaded {
                person_id,
                conflicts,
            } => Self::ConflictsLoaded {
                person_id,
                conflicts,
            },
            DnaMsg::SetConflictStatus {
                conflict_id,
                status,
            } => Self::SetConflictStatus {
                conflict_id,
                status,
            },
            DnaMsg::ImportHaplogroupDb(kind) => Self::ImportHaplogroupDb(kind),
            DnaMsg::HaplogroupDbImported(msg) => Self::HaplogroupDbImported(msg),
            DnaMsg::ComputeHaplogroups => Self::ComputeHaplogroups,
            DnaMsg::HaplogroupsComputed(result) => Self::HaplogroupsComputed(result),
            DnaMsg::DismissHaplogroupResult => Self::DismissHaplogroupResult,
            DnaMsg::ExportDnaCsv => Self::ExportDnaCsv,
            DnaMsg::ExportDnaMatchesCsv => Self::ExportDnaMatchesCsv,
            DnaMsg::ExportDnaSegmentsCsv => Self::ExportDnaSegmentsCsv,
            DnaMsg::ExportDnaTraitsCsv => Self::ExportDnaTraitsCsv,
            DnaMsg::ExportDnaEthnicityCsv => Self::ExportDnaEthnicityCsv,
            DnaMsg::DnaExportDone(msg) => Self::DnaExportDone(msg),
            DnaMsg::SetMatchesSort(column) => Self::SetMatchesSort(column),
            DnaMsg::SetMatchesViewMode(mode) => Self::SetMatchesViewMode(mode),
            DnaMsg::ToggleMatchWorkQueue => Self::ToggleMatchWorkQueue,
            DnaMsg::ToggleXDnaFilter => Self::ToggleXDnaFilter,
            DnaMsg::SetMatchesFilter(query) => Self::SetMatchesFilter(query),
            DnaMsg::SelectMatch(match_name) => Self::SelectMatch(match_name),
            DnaMsg::SetMatchesPage(page) => Self::SetMatchesPage(page),
            DnaMsg::SetAnalysisSubTab(tab) => Self::SetAnalysisSubTab(tab),
            DnaMsg::SuggestMatchLinks { match_name } => Self::SuggestMatchLinks { match_name },
            DnaMsg::AcceptMatchLink {
                match_name,
                candidate_person_id,
            } => Self::AcceptMatchLink {
                match_name,
                candidate_person_id,
            },
            DnaMsg::RejectMatchLink {
                match_name,
                candidate_person_id,
            } => Self::RejectMatchLink {
                match_name,
                candidate_person_id,
            },
            DnaMsg::DeferMatchLink { match_name } => Self::DeferMatchLink { match_name },
            DnaMsg::MatchLinksLoaded {
                match_name,
                candidates,
                status_map,
            } => Self::MatchLinksLoaded {
                match_name,
                candidates,
                status_map,
            },
            DnaMsg::RecalculateMatchPriorities { person_id } => {
                Self::RecalculateMatchPriorities { person_id }
            }
            DnaMsg::MatchPrioritiesLoaded {
                person_id,
                scores,
                reasons,
                analyzed,
            } => Self::MatchPrioritiesLoaded {
                person_id,
                scores,
                reasons,
                analyzed,
            },
            DnaMsg::ToggleMatchAnalyzed {
                person_id,
                match_name,
            } => Self::ToggleMatchAnalyzed {
                person_id,
                match_name,
            },
            DnaMsg::AddCompareKit { person_id, name } => Self::AddCompareKit { person_id, name },
            DnaMsg::RemoveCompareKit(index) => Self::RemoveCompareKit(index),
            DnaMsg::SetCompareChrFilter(chromosome) => Self::SetCompareChrFilter(chromosome),
            DnaMsg::CompareKitsLoaded(segs) => Self::CompareKitsLoaded(segs),
            DnaMsg::MrcaHypothesesLoaded {
                case_id,
                hypotheses,
            } => Self::MrcaHypothesesLoaded {
                case_id,
                hypotheses,
            },
        }
    }
}

impl From<MediaMsg> for AppMessage {
    fn from(value: MediaMsg) -> Self {
        Self::Media(value)
    }
}

impl From<SyncMsg> for AppMessage {
    fn from(value: SyncMsg) -> Self {
        Self::Sync(value)
    }
}

impl From<FactsMsg> for AppMessage {
    fn from(value: FactsMsg) -> Self {
        Self::Facts(value)
    }
}

impl From<HistoricalMsg> for AppMessage {
    fn from(value: HistoricalMsg) -> Self {
        Self::Historical(value)
    }
}

impl From<BookMsg> for AppMessage {
    fn from(value: BookMsg) -> Self {
        Self::Book(value)
    }
}
