//! Database schema initialisation.
//!
//! No migration history. On first open (or after a reset) the full schema is
//! created from scratch. Existing data is not preserved across schema changes.

use anyhow::{Context, Result};
use rusqlite::Connection;

/// Bump this whenever SCHEMA_SQL changes so existing databases skip the
/// expensive `execute_batch` on normal (already-migrated) startups.
///
/// NOTE: This is a linear version counter.  All migration steps in
/// `run_migrations` are idempotent, so re-running them on an older database
/// is always safe — only the fast-path skip depends on this value.
const SCHEMA_VERSION: i64 = 25;

const DEFAULT_SYNC_CONFIG: [(&str, &str); 7] = [
    ("sync_stale_person_hours", "24"),
    ("sync_stale_notes_hours", "72"),
    ("sync_stale_sources_hours", "72"),
    ("sync_stale_memories_hours", "168"),
    ("sync_stale_portraits_hours", "720"),
    ("sync_max_retries", "3"),
    ("sync_retry_delay_minutes", "10"),
];

/// Attempt an `ALTER TABLE … ADD COLUMN …` statement.
/// Silently ignores "duplicate column name" errors (expected for idempotent
/// migrations); propagates all other errors.
fn add_column_if_missing(conn: &Connection, sql: &str) -> Result<()> {
    match conn.execute(sql, []) {
        Ok(_) => Ok(()),
        Err(e) if e.to_string().contains("duplicate column name") => Ok(()),
        Err(e) => Err(e).with_context(|| format!("migration: {sql}")),
    }
}

pub(super) fn configure_connection(conn: &Connection) -> Result<()> {
    conn.pragma_update(None, "foreign_keys", "ON")
        .context("PRAGMA foreign_keys=ON")?;
    conn.pragma_update(None, "journal_mode", "WAL")
        .context("PRAGMA journal_mode=WAL")?;
    conn.pragma_update(None, "synchronous", "NORMAL")
        .context("PRAGMA synchronous=NORMAL")?;
    Ok(())
}

pub(super) fn run_migrations(conn: &mut Connection) -> Result<()> {
    // Fast path: if the schema is already at the current version, skip the
    // expensive execute_batch (parsing ~100 SQL statements on every startup).
    let stored_version: Option<i64> = conn
        .query_row(
            "SELECT CAST(value AS INTEGER) FROM metadata WHERE key = 'schema_version' LIMIT 1",
            [],
            |row| row.get(0),
        )
        .ok();
    if stored_version == Some(SCHEMA_VERSION) {
        return Ok(());
    }

    let tx = conn.transaction().context("open schema transaction")?;

    tx.execute_batch(SCHEMA_SQL).context("create schema")?;

    // Idempotent column additions for databases that already have dna_matches
    // but were created before schema v15.  SQLite has no ADD COLUMN IF NOT EXISTS,
    // so we attempt the ALTER and silently ignore only "duplicate column" errors.
    // Schema v23: add lang column to historical_events for multi-language coexistence.
    add_column_if_missing(
        &tx,
        "ALTER TABLE historical_events ADD COLUMN lang TEXT NOT NULL DEFAULT 'en'",
    )?;
    tx.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_historical_events_lang \
         ON historical_events(lang, start_year, end_year)",
    )
    .context("create idx_historical_events_lang")?;

    add_column_if_missing(&tx, "ALTER TABLE dna_matches ADD COLUMN priority_score REAL")?;
    add_column_if_missing(
        &tx,
        "ALTER TABLE dna_matches ADD COLUMN analyzed INTEGER NOT NULL DEFAULT 0",
    )?;

    // Idempotent table creation for mrca_hypotheses (schema v18).
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS mrca_hypotheses (
            id                   INTEGER PRIMARY KEY AUTOINCREMENT,
            case_id              INTEGER NOT NULL,
            candidate_person_id  TEXT NOT NULL,
            rank_score           REAL NOT NULL DEFAULT 0.0,
            converging_matches   INTEGER NOT NULL DEFAULT 0,
            evidence_for         TEXT NOT NULL DEFAULT '[]',
            evidence_against     TEXT NOT NULL DEFAULT '[]',
            evidence_missing     TEXT NOT NULL DEFAULT '[]',
            status               TEXT NOT NULL DEFAULT 'active',
            created_at           TEXT NOT NULL,
            UNIQUE (case_id, candidate_person_id),
            FOREIGN KEY (case_id) REFERENCES research_cases(id) ON DELETE CASCADE
        );
        CREATE INDEX IF NOT EXISTS idx_mrca_hypotheses_case ON mrca_hypotheses(case_id, status);",
    )
    .context("create mrca_hypotheses table")?;

    // Idempotent table creation for dna_conflicts (schema v17).
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS dna_conflicts (
            id            INTEGER PRIMARY KEY AUTOINCREMENT,
            person_id     TEXT NOT NULL,
            match_name    TEXT NOT NULL,
            conflict_type TEXT NOT NULL,
            severity      TEXT NOT NULL DEFAULT 'Medium',
            description   TEXT NOT NULL DEFAULT '',
            status        TEXT NOT NULL DEFAULT 'active',
            created_at    TEXT NOT NULL,
            FOREIGN KEY (person_id) REFERENCES persons(person_id) ON DELETE CASCADE
        );
        CREATE INDEX IF NOT EXISTS idx_dna_conflicts_person ON dna_conflicts(person_id, status);",
    )
    .context("create dna_conflicts table")?;

    // Idempotent table creation for research_cases / case_matches (schema v16).
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS research_cases (
            id         INTEGER PRIMARY KEY AUTOINCREMENT,
            person_id  TEXT NOT NULL,
            title      TEXT NOT NULL,
            objective  TEXT NOT NULL DEFAULT '',
            status     TEXT NOT NULL DEFAULT 'active',
            notes      TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL,
            updated_at TEXT NOT NULL,
            FOREIGN KEY (person_id) REFERENCES persons(person_id) ON DELETE CASCADE
        );
        CREATE INDEX IF NOT EXISTS idx_research_cases_person ON research_cases(person_id, status);
        CREATE TABLE IF NOT EXISTS case_matches (
            case_id        INTEGER NOT NULL,
            match_name     TEXT NOT NULL,
            relevance_note TEXT NOT NULL DEFAULT '',
            added_at       TEXT NOT NULL,
            PRIMARY KEY (case_id, match_name),
            FOREIGN KEY (case_id) REFERENCES research_cases(id) ON DELETE CASCADE
        );",
    )
    .context("create research_cases / case_matches tables")?;

    // Idempotent column additions for person_sources + new tables (schema v20).
    add_column_if_missing(&tx, "ALTER TABLE person_sources ADD COLUMN url TEXT")?;
    add_column_if_missing(
        &tx,
        "ALTER TABLE person_sources ADD COLUMN source_type TEXT DEFAULT 'unknown'",
    )?;
    add_column_if_missing(&tx, "ALTER TABLE person_sources ADD COLUMN author TEXT")?;
    add_column_if_missing(&tx, "ALTER TABLE person_sources ADD COLUMN publisher TEXT")?;
    add_column_if_missing(
        &tx,
        "ALTER TABLE person_sources ADD COLUMN year_published INTEGER",
    )?;
    add_column_if_missing(
        &tx,
        "ALTER TABLE person_sources ADD COLUMN page_reference TEXT",
    )?;
    add_column_if_missing(&tx, "ALTER TABLE person_sources ADD COLUMN repository TEXT")?;
    add_column_if_missing(
        &tx,
        "ALTER TABLE person_sources ADD COLUMN date_accessed TEXT",
    )?;
    add_column_if_missing(
        &tx,
        "ALTER TABLE person_sources ADD COLUMN confidence TEXT DEFAULT 'medium'",
    )?;
    add_column_if_missing(&tx, "ALTER TABLE person_sources ADD COLUMN notes TEXT")?;
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS source_fact_links (
            id          INTEGER PRIMARY KEY AUTOINCREMENT,
            person_id   TEXT NOT NULL,
            source_key  TEXT NOT NULL,
            fact_type   TEXT,
            fact_id     TEXT,
            created_at  TEXT NOT NULL,
            FOREIGN KEY (person_id) REFERENCES persons(person_id) ON DELETE CASCADE
        );
        CREATE INDEX IF NOT EXISTS idx_source_fact_links_person ON source_fact_links(person_id);
        CREATE TABLE IF NOT EXISTS source_library (
            id              INTEGER PRIMARY KEY AUTOINCREMENT,
            library_key     TEXT UNIQUE NOT NULL,
            title           TEXT NOT NULL,
            source_type     TEXT,
            author          TEXT,
            publisher       TEXT,
            year_published  INTEGER,
            url             TEXT,
            repository      TEXT,
            created_at      TEXT NOT NULL,
            updated_at      TEXT NOT NULL
        );",
    )
    .context("create source_fact_links / source_library tables")?;

    // Idempotent additions for media blobs + portrait (schema v21).
    add_column_if_missing(
        &tx,
        "ALTER TABLE persons ADD COLUMN portrait_blob_id INTEGER",
    )?;
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS media_blobs (
            id          INTEGER PRIMARY KEY AUTOINCREMENT,
            person_id   TEXT NOT NULL,
            filename    TEXT NOT NULL,
            mime_type   TEXT NOT NULL,
            size_bytes  INTEGER NOT NULL DEFAULT 0,
            data        BLOB NOT NULL,
            created_at  TEXT NOT NULL DEFAULT (datetime('now'))
        );
        CREATE INDEX IF NOT EXISTS idx_media_blobs_person ON media_blobs(person_id);",
    )
    .context("create media_blobs table")?;

    // Idempotent places table + persons place-id columns (schema v22).
    add_column_if_missing(&tx, "ALTER TABLE persons ADD COLUMN birth_place_id INTEGER")?;
    add_column_if_missing(&tx, "ALTER TABLE persons ADD COLUMN death_place_id INTEGER")?;
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS places (
            id           INTEGER PRIMARY KEY AUTOINCREMENT,
            slug         TEXT UNIQUE NOT NULL,
            name         TEXT NOT NULL,
            alt_names    TEXT NOT NULL DEFAULT '',
            place_type   TEXT NOT NULL DEFAULT 'city',
            parent_id    INTEGER REFERENCES places(id) ON DELETE SET NULL,
            country_code TEXT,
            valid_from   INTEGER,
            valid_to     INTEGER
        );
        CREATE INDEX IF NOT EXISTS idx_places_name ON places(name);",
    )
    .context("create places table")?;

    // Idempotent column additions for person_notes (schema v19).
    add_column_if_missing(
        &tx,
        "ALTER TABLE person_notes ADD COLUMN note_type TEXT DEFAULT 'general'",
    )?;
    add_column_if_missing(
        &tx,
        "ALTER TABLE person_notes ADD COLUMN is_private INTEGER DEFAULT 0",
    )?;
    add_column_if_missing(
        &tx,
        "ALTER TABLE person_notes ADD COLUMN sort_order INTEGER DEFAULT 0",
    )?;

    // Idempotent: fact_id column on media_blobs (schema v21).
    add_column_if_missing(
        &tx,
        "ALTER TABLE media_blobs ADD COLUMN fact_id INTEGER REFERENCES person_facts_v2(id) ON DELETE SET NULL",
    )?;

    // Schema v24: geocoding cache table.
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS place_geocache (
            place_text  TEXT PRIMARY KEY,
            lat         REAL,
            lon         REAL,
            not_found   INTEGER NOT NULL DEFAULT 0,
            fetched_at  INTEGER NOT NULL DEFAULT 0
        );",
    )
    .context("create place_geocache table")?;

    // Schema v25: media blob metadata (title, description, capture date).
    add_column_if_missing(&tx, "ALTER TABLE media_blobs ADD COLUMN title TEXT")?;
    add_column_if_missing(&tx, "ALTER TABLE media_blobs ADD COLUMN description TEXT")?;
    add_column_if_missing(&tx, "ALTER TABLE media_blobs ADD COLUMN capture_date TEXT")?;

    // Seed default sync config keys (idempotent).
    for (key, value) in DEFAULT_SYNC_CONFIG {
        tx.execute(
            "INSERT INTO metadata(key, value) VALUES(?1, ?2)
             ON CONFLICT(key) DO NOTHING",
            rusqlite::params![key, value],
        )
        .with_context(|| format!("seed metadata key {key}"))?;
    }

    // Record current schema version so the next startup takes the fast path.
    tx.execute(
        "INSERT INTO metadata(key, value) VALUES('schema_version', ?1)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        rusqlite::params![SCHEMA_VERSION.to_string()],
    )
    .context("write schema_version")?;

    tx.commit().context("commit schema")?;
    Ok(())
}

// ─── Full current schema ──────────────────────────────────────────────────────

const SCHEMA_SQL: &str = "
-- ── Core ─────────────────────────────────────────────────────────────────────

CREATE TABLE IF NOT EXISTS metadata (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS persons (
    person_id      TEXT PRIMARY KEY,
    name           TEXT,
    gender         TEXT,
    lifespan       TEXT,
    birth_date     TEXT,
    birth_place    TEXT,
    birth_place_id INTEGER,
    death_date     TEXT,
    death_place    TEXT,
    death_place_id INTEGER,
    raw_json       TEXT NOT NULL DEFAULT '{}',
    updated_at     TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS person_facts (
    person_id    TEXT NOT NULL,
    seq          INTEGER NOT NULL,
    fact_type    TEXT,
    date_original TEXT,
    place_original TEXT,
    value_json   TEXT NOT NULL,
    updated_at   TEXT NOT NULL,
    PRIMARY KEY (person_id, seq),
    FOREIGN KEY (person_id) REFERENCES persons(person_id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_person_facts_person_id ON person_facts(person_id);

CREATE TABLE IF NOT EXISTS relationships (
    person_id         TEXT NOT NULL,
    relation_type     TEXT NOT NULL,
    related_person_id TEXT NOT NULL,
    value_json        TEXT NOT NULL,
    updated_at        TEXT NOT NULL,
    fs_relationship_id TEXT,
    PRIMARY KEY (person_id, relation_type, related_person_id),
    FOREIGN KEY (person_id) REFERENCES persons(person_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS media_items (
    media_key   TEXT PRIMARY KEY,
    person_id   TEXT NOT NULL,
    media_role  TEXT NOT NULL,
    title       TEXT,
    remote_url  TEXT,
    local_path  TEXT,
    mime_type   TEXT,
    bytes_size  INTEGER,
    sha256      TEXT,
    status      TEXT NOT NULL,
    raw_json    TEXT,
    updated_at  TEXT NOT NULL,
    memory_key  TEXT,
    source_key  TEXT,
    FOREIGN KEY (person_id) REFERENCES persons(person_id) ON DELETE CASCADE
);

-- ── Person content ────────────────────────────────────────────────────────────

CREATE TABLE IF NOT EXISTS person_notes (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    person_id   TEXT NOT NULL,
    note_key    TEXT NOT NULL,
    subject     TEXT,
    text_value  TEXT,
    raw_json    TEXT NOT NULL DEFAULT '{}',
    updated_at  TEXT NOT NULL,
    note_type   TEXT NOT NULL DEFAULT 'general',
    is_private  INTEGER NOT NULL DEFAULT 0,
    sort_order  INTEGER NOT NULL DEFAULT 0,
    UNIQUE(person_id, note_key),
    FOREIGN KEY (person_id) REFERENCES persons(person_id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_person_notes_person_id ON person_notes(person_id);

CREATE TABLE IF NOT EXISTS person_sources (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    person_id       TEXT NOT NULL,
    source_key      TEXT NOT NULL,
    title           TEXT,
    citation        TEXT,
    raw_json        TEXT NOT NULL DEFAULT '{}',
    updated_at      TEXT NOT NULL,
    url             TEXT,
    source_type     TEXT NOT NULL DEFAULT 'unknown',
    author          TEXT,
    publisher       TEXT,
    year_published  INTEGER,
    page_reference  TEXT,
    repository      TEXT,
    date_accessed   TEXT,
    confidence      TEXT NOT NULL DEFAULT 'medium',
    notes           TEXT,
    UNIQUE(person_id, source_key),
    FOREIGN KEY (person_id) REFERENCES persons(person_id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_person_sources_person_id ON person_sources(person_id);

CREATE TABLE IF NOT EXISTS source_fact_links (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    person_id   TEXT NOT NULL,
    source_key  TEXT NOT NULL,
    fact_type   TEXT,
    fact_id     TEXT,
    created_at  TEXT NOT NULL,
    FOREIGN KEY (person_id) REFERENCES persons(person_id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_source_fact_links_person ON source_fact_links(person_id);

CREATE TABLE IF NOT EXISTS source_library (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    library_key     TEXT UNIQUE NOT NULL,
    title           TEXT NOT NULL,
    source_type     TEXT,
    author          TEXT,
    publisher       TEXT,
    year_published  INTEGER,
    url             TEXT,
    repository      TEXT,
    created_at      TEXT NOT NULL,
    updated_at      TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS person_memories (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    person_id   TEXT NOT NULL,
    memory_key  TEXT NOT NULL,
    memory_type TEXT,
    title       TEXT,
    description TEXT,
    text_value  TEXT,
    raw_json    TEXT NOT NULL DEFAULT '{}',
    updated_at  TEXT NOT NULL,
    UNIQUE(person_id, memory_key),
    FOREIGN KEY (person_id) REFERENCES persons(person_id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_person_memories_person_id ON person_memories(person_id);

-- ── Sync ─────────────────────────────────────────────────────────────────────

CREATE TABLE IF NOT EXISTS sync_runs (
    id                    INTEGER PRIMARY KEY AUTOINCREMENT,
    started_at            TEXT NOT NULL,
    finished_at           TEXT,
    status                TEXT NOT NULL DEFAULT 'running',
    root_person_id        TEXT NOT NULL,
    generations           INTEGER NOT NULL,
    base_url              TEXT NOT NULL,
    last_error            TEXT,
    persons_count         INTEGER NOT NULL DEFAULT 0,
    relationships_count   INTEGER NOT NULL DEFAULT 0,
    notes_count           INTEGER NOT NULL DEFAULT 0,
    sources_count         INTEGER NOT NULL DEFAULT 0,
    memories_count        INTEGER NOT NULL DEFAULT 0,
    media_count           INTEGER NOT NULL DEFAULT 0,
    jobs_done             INTEGER NOT NULL DEFAULT 0,
    jobs_failed           INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS person_sync_state (
    person_id                TEXT PRIMARY KEY,
    last_fetched_at          TEXT,
    last_notes_at            TEXT,
    last_sources_at          TEXT,
    last_memories_at         TEXT,
    last_portrait_at         TEXT,
    last_run_id              INTEGER,
    last_relationships_at    TEXT,
    FOREIGN KEY (last_run_id) REFERENCES sync_runs(id) ON DELETE SET NULL
);

CREATE TABLE IF NOT EXISTS sync_queue (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    run_id        INTEGER,
    job_type      TEXT NOT NULL DEFAULT 'fetch_person',
    person_id     TEXT,
    remote_url    TEXT,
    person_key    TEXT,
    remote_key    TEXT NOT NULL DEFAULT '',
    payload_json  TEXT,
    status        TEXT NOT NULL DEFAULT 'pending',
    priority      INTEGER NOT NULL DEFAULT 100,
    attempts      INTEGER NOT NULL DEFAULT 0,
    available_at  TEXT NOT NULL,
    claimed_at    TEXT,
    completed_at  TEXT,
    last_error    TEXT,
    FOREIGN KEY (run_id) REFERENCES sync_runs(id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_sync_queue_status    ON sync_queue(status, priority, id);
CREATE INDEX IF NOT EXISTS idx_sync_queue_person_id ON sync_queue(person_id);

-- ── DNA ───────────────────────────────────────────────────────────────────────

CREATE TABLE IF NOT EXISTS dna_segments (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    person_id       TEXT NOT NULL,
    source          TEXT NOT NULL,
    chromosome      TEXT NOT NULL,
    start_pos       INTEGER NOT NULL,
    end_pos         INTEGER NOT NULL,
    centimorgans    REAL,
    ancestry        TEXT,
    uploaded_at     TEXT NOT NULL,
    match_name      TEXT,
    branch_side     TEXT,
    branch_label    TEXT,
    ancestor_person_id TEXT,
    segment_kind    TEXT NOT NULL DEFAULT 'painter',
    FOREIGN KEY (person_id) REFERENCES persons(person_id)
);
CREATE INDEX IF NOT EXISTS idx_dna_segments_person_id   ON dna_segments(person_id);
CREATE INDEX IF NOT EXISTS idx_dna_segments_match_name  ON dna_segments(person_id, match_name);

CREATE TABLE IF NOT EXISTS dna_raw_snps (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    person_id   TEXT NOT NULL,
    rsid        TEXT NOT NULL,
    chromosome  TEXT NOT NULL,
    position    INTEGER NOT NULL,
    genotype    TEXT NOT NULL,
    uploaded_at TEXT NOT NULL,
    FOREIGN KEY (person_id) REFERENCES persons(person_id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_dna_raw_snps_person_id ON dna_raw_snps(person_id);
CREATE INDEX IF NOT EXISTS idx_dna_raw_snps_rsid      ON dna_raw_snps(rsid);

CREATE TABLE IF NOT EXISTS dna_traits (
    rsid        TEXT NOT NULL,
    category    TEXT NOT NULL,
    trait_name  TEXT NOT NULL,
    allele      TEXT NOT NULL,
    effect      TEXT NOT NULL,
    confidence  TEXT,
    source_url  TEXT,
    PRIMARY KEY (rsid, category, trait_name, allele)
);

CREATE TABLE IF NOT EXISTS dna_ethnicity (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    person_id       TEXT NOT NULL,
    region          TEXT NOT NULL,
    percentage      REAL NOT NULL,
    reference_panel TEXT,
    generation_estimate TEXT,
    side            TEXT,
    color_hint      TEXT,
    updated_at      TEXT NOT NULL,
    FOREIGN KEY (person_id) REFERENCES persons(person_id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_dna_ethnicity_person_id ON dna_ethnicity(person_id);

CREATE TABLE IF NOT EXISTS dna_haplogroups (
    person_id         TEXT PRIMARY KEY,
    y_haplogroup      TEXT,
    mt_haplogroup     TEXT,
    y_timeline_json   TEXT NOT NULL DEFAULT '[]',
    mt_timeline_json  TEXT NOT NULL DEFAULT '[]',
    notes_json        TEXT NOT NULL DEFAULT '{}',
    updated_at        TEXT NOT NULL,
    FOREIGN KEY (person_id) REFERENCES persons(person_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS dna_matches (
    id                   INTEGER PRIMARY KEY AUTOINCREMENT,
    person_id            TEXT NOT NULL,
    match_name           TEXT NOT NULL,
    total_cm             REAL,
    segments_count       INTEGER,
    predicted_relationship TEXT,
    side                 TEXT,
    notes_json           TEXT NOT NULL DEFAULT '{}',
    updated_at           TEXT NOT NULL,
    priority_score       REAL,
    analyzed             INTEGER NOT NULL DEFAULT 0,
    UNIQUE(person_id, match_name),
    FOREIGN KEY (person_id) REFERENCES persons(person_id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_dna_matches_person_id ON dna_matches(person_id);

CREATE TABLE IF NOT EXISTS dna_match_links (
    person_id            TEXT NOT NULL,
    match_name           TEXT NOT NULL,
    candidate_person_id  TEXT NOT NULL,
    status               TEXT NOT NULL DEFAULT 'pending',
    score                REAL NOT NULL DEFAULT 0.0,
    reason               TEXT NOT NULL DEFAULT '',
    created_at           TEXT NOT NULL,
    PRIMARY KEY (person_id, match_name, candidate_person_id),
    FOREIGN KEY (person_id) REFERENCES persons(person_id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_dna_match_links_person ON dna_match_links(person_id, match_name);

CREATE TABLE IF NOT EXISTS dna_snp_annotations (
    rsid                  TEXT PRIMARY KEY,
    gene                  TEXT,
    consequence           TEXT,
    maf                   REAL,
    minor_allele          TEXT,
    clinical_significance TEXT,
    source                TEXT,
    fetched_at            TEXT,
    snpedia_summary       TEXT
);
CREATE INDEX IF NOT EXISTS idx_dna_snp_annotations_gene ON dna_snp_annotations(gene);

-- ── Haplogroup engine (snipsa) ────────────────────────────────────────────────

CREATE TABLE IF NOT EXISTS haplogroup_db (
    id        INTEGER PRIMARY KEY AUTOINCREMENT,
    type      TEXT NOT NULL,
    name      TEXT NOT NULL,
    depth     INTEGER NOT NULL,
    raw_muts  TEXT NOT NULL,
    derived   TEXT NOT NULL,
    pos_b36   INTEGER,
    pos_b37   INTEGER,
    pos_b38   INTEGER,
    mt_pos    INTEGER,
    ancestral TEXT,
    back_mut  INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS idx_haplogroup_db_type   ON haplogroup_db(type);
CREATE INDEX IF NOT EXISTS idx_haplogroup_db_y_pos  ON haplogroup_db(type, pos_b37) WHERE type='Y';
CREATE INDEX IF NOT EXISTS idx_haplogroup_db_mt_pos ON haplogroup_db(type, mt_pos)  WHERE type='MT';

CREATE TABLE IF NOT EXISTS haplogroup_scores (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    person_id    TEXT NOT NULL,
    type         TEXT NOT NULL,
    rank         INTEGER NOT NULL,
    name         TEXT NOT NULL,
    score        REAL NOT NULL,
    pos_count    INTEGER NOT NULL,
    neg_count    INTEGER NOT NULL,
    tot_count    INTEGER NOT NULL,
    extras_count INTEGER NOT NULL,
    path_json    TEXT NOT NULL DEFAULT '[]',
    computed_at  TEXT NOT NULL,
    FOREIGN KEY (person_id) REFERENCES persons(person_id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_haplogroup_scores_person ON haplogroup_scores(person_id, type);

-- ── Other ─────────────────────────────────────────────────────────────────────

CREATE TABLE IF NOT EXISTS duplicate_pair_ignored (
    person_id_a TEXT NOT NULL,
    person_id_b TEXT NOT NULL,
    reason      TEXT,
    created_at  TEXT NOT NULL,
    PRIMARY KEY (person_id_a, person_id_b),
    FOREIGN KEY (person_id_a) REFERENCES persons(person_id) ON DELETE CASCADE,
    FOREIGN KEY (person_id_b) REFERENCES persons(person_id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_duplicate_pair_ignored_a ON duplicate_pair_ignored(person_id_a);
CREATE INDEX IF NOT EXISTS idx_duplicate_pair_ignored_b ON duplicate_pair_ignored(person_id_b);

CREATE TABLE IF NOT EXISTS person_aliases (
    alias_person_id     TEXT PRIMARY KEY,
    canonical_person_id TEXT NOT NULL,
    reason              TEXT,
    created_at          TEXT NOT NULL,
    FOREIGN KEY (canonical_person_id) REFERENCES persons(person_id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_person_aliases_canonical ON person_aliases(canonical_person_id);

CREATE TABLE IF NOT EXISTS historical_events (
    event_key          TEXT PRIMARY KEY,
    scope              TEXT NOT NULL,
    title              TEXT NOT NULL,
    description        TEXT,
    start_year         INTEGER NOT NULL,
    end_year           INTEGER NOT NULL,
    source_url         TEXT,
    match_terms_json   TEXT NOT NULL DEFAULT '[]',
    lang               TEXT NOT NULL DEFAULT 'en',
    updated_at         TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_historical_events_scope ON historical_events(scope);
CREATE INDEX IF NOT EXISTS idx_historical_events_years ON historical_events(start_year, end_year);

CREATE TABLE IF NOT EXISTS person_names (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    person_id  TEXT NOT NULL REFERENCES persons(person_id) ON DELETE CASCADE,
    name_type  TEXT NOT NULL DEFAULT 'birth',
    preferred  INTEGER NOT NULL DEFAULT 0,
    full_text  TEXT NOT NULL DEFAULT '',
    given_name TEXT,
    surname    TEXT,
    prefix     TEXT,
    suffix     TEXT,
    language   TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX IF NOT EXISTS idx_person_names_person_id ON person_names(person_id);
CREATE INDEX IF NOT EXISTS idx_person_names_preferred ON person_names(person_id, preferred);

CREATE TABLE IF NOT EXISTS person_facts_v2 (
    id               INTEGER PRIMARY KEY AUTOINCREMENT,
    person_id        TEXT NOT NULL REFERENCES persons(person_id) ON DELETE CASCADE,
    fact_type        TEXT NOT NULL,
    date_original    TEXT,
    date_normalized  TEXT,
    date_qualifier   TEXT,
    place_original   TEXT,
    place_normalized TEXT,
    value            TEXT,
    is_primary       INTEGER NOT NULL DEFAULT 0,
    sort_order       INTEGER NOT NULL DEFAULT 0,
    created_at       TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at       TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX IF NOT EXISTS idx_person_facts_v2_person ON person_facts_v2(person_id);
CREATE INDEX IF NOT EXISTS idx_person_facts_v2_type   ON person_facts_v2(person_id, fact_type);

CREATE TABLE IF NOT EXISTS relationship_facts (
    id                INTEGER PRIMARY KEY AUTOINCREMENT,
    person_id         TEXT NOT NULL,
    relation_type     TEXT NOT NULL,
    related_person_id TEXT NOT NULL,
    fact_type         TEXT NOT NULL,
    date_original     TEXT,
    date_normalized   TEXT,
    date_qualifier    TEXT,
    place_original    TEXT,
    place_normalized  TEXT,
    FOREIGN KEY (person_id, relation_type, related_person_id)
        REFERENCES relationships(person_id, relation_type, related_person_id)
        ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_relationship_facts_rel
    ON relationship_facts(person_id, relation_type, related_person_id);

CREATE TABLE IF NOT EXISTS person_external_ids (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    person_id     TEXT NOT NULL REFERENCES persons(person_id) ON DELETE CASCADE,
    source_system TEXT NOT NULL,
    external_id   TEXT NOT NULL,
    synced_at     TEXT,
    UNIQUE(person_id, source_system)
);
CREATE INDEX IF NOT EXISTS idx_person_external_ids_person ON person_external_ids(person_id);

-- ── Research cases ────────────────────────────────────────────────────────────

CREATE TABLE IF NOT EXISTS research_cases (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    person_id  TEXT NOT NULL,
    title      TEXT NOT NULL,
    objective  TEXT NOT NULL DEFAULT '',
    status     TEXT NOT NULL DEFAULT 'active',
    notes      TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    FOREIGN KEY (person_id) REFERENCES persons(person_id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_research_cases_person ON research_cases(person_id, status);

CREATE TABLE IF NOT EXISTS case_matches (
    case_id        INTEGER NOT NULL,
    match_name     TEXT NOT NULL,
    relevance_note TEXT NOT NULL DEFAULT '',
    added_at       TEXT NOT NULL,
    PRIMARY KEY (case_id, match_name),
    FOREIGN KEY (case_id) REFERENCES research_cases(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS dna_conflicts (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    person_id     TEXT NOT NULL,
    match_name    TEXT NOT NULL,
    conflict_type TEXT NOT NULL,
    severity      TEXT NOT NULL DEFAULT 'Medium',
    description   TEXT NOT NULL DEFAULT '',
    status        TEXT NOT NULL DEFAULT 'active',
    created_at    TEXT NOT NULL,
    FOREIGN KEY (person_id) REFERENCES persons(person_id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_dna_conflicts_person ON dna_conflicts(person_id, status);

CREATE TABLE IF NOT EXISTS mrca_hypotheses (
    id                   INTEGER PRIMARY KEY AUTOINCREMENT,
    case_id              INTEGER NOT NULL,
    candidate_person_id  TEXT NOT NULL,
    rank_score           REAL NOT NULL DEFAULT 0.0,
    converging_matches   INTEGER NOT NULL DEFAULT 0,
    evidence_for         TEXT NOT NULL DEFAULT '[]',
    evidence_against     TEXT NOT NULL DEFAULT '[]',
    evidence_missing     TEXT NOT NULL DEFAULT '[]',
    status               TEXT NOT NULL DEFAULT 'active',
    created_at           TEXT NOT NULL,
    UNIQUE (case_id, candidate_person_id),
    FOREIGN KEY (case_id) REFERENCES research_cases(id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_mrca_hypotheses_case ON mrca_hypotheses(case_id, status);

CREATE TABLE IF NOT EXISTS case_events (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    case_id     INTEGER NOT NULL,
    event_type  TEXT NOT NULL,
    payload     TEXT NOT NULL DEFAULT '{}',
    created_at  TEXT NOT NULL,
    FOREIGN KEY (case_id) REFERENCES research_cases(id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS idx_case_events_case ON case_events(case_id, created_at);

-- ── Places (Fase 24) ─────────────────────────────────────────────────────────

CREATE TABLE IF NOT EXISTS places (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    slug         TEXT UNIQUE NOT NULL,
    name         TEXT NOT NULL,
    alt_names    TEXT NOT NULL DEFAULT '',
    place_type   TEXT NOT NULL DEFAULT 'city',
    parent_id    INTEGER REFERENCES places(id) ON DELETE SET NULL,
    country_code TEXT,
    valid_from   INTEGER,
    valid_to     INTEGER
);
CREATE INDEX IF NOT EXISTS idx_places_name ON places(name);

-- ── Performance indexes ────────────────────────────────────────────────────────

-- Geocoding result cache: maps raw place text → lat/lon from Nominatim.
-- not_found = 1 means Nominatim returned nothing so we don't retry.
CREATE TABLE IF NOT EXISTS place_geocache (
    place_text  TEXT PRIMARY KEY,
    lat         REAL,
    lon         REAL,
    not_found   INTEGER NOT NULL DEFAULT 0,
    fetched_at  INTEGER NOT NULL DEFAULT 0
);

-- Speeds up the portrait subquery in PERSON_SUMMARY_SELECT (one correlated
-- subquery per row in every tree/explorer load).
CREATE INDEX IF NOT EXISTS idx_media_items_portrait
    ON media_items(person_id, media_role);

-- Speeds up ORDER BY p.name COLLATE NOCASE in list_people_lookup.
CREATE INDEX IF NOT EXISTS idx_persons_name_nocase
    ON persons(name COLLATE NOCASE);

-- Speeds up all inverse relationship lookups (related_person_id = ?):
-- PERSON_SUMMARY_SELECT EXISTS subqueries, get_tree_family inverse pass,
-- list_person_detail_relationships UNIONs, get_person_direct_children/parents.
CREATE INDEX IF NOT EXISTS idx_relationships_related
    ON relationships(related_person_id, relation_type);
";
