CREATE TABLE IF NOT EXISTS metadata (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS sync_runs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    started_at TEXT NOT NULL,
    finished_at TEXT,
    status TEXT NOT NULL DEFAULT 'running',
    root_person_id TEXT NOT NULL,
    generations INTEGER NOT NULL,
    base_url TEXT NOT NULL,
    last_error TEXT,
    persons_count INTEGER NOT NULL DEFAULT 0,
    relationships_count INTEGER NOT NULL DEFAULT 0,
    notes_count INTEGER NOT NULL DEFAULT 0,
    sources_count INTEGER NOT NULL DEFAULT 0,
    memories_count INTEGER NOT NULL DEFAULT 0,
    media_count INTEGER NOT NULL DEFAULT 0,
    jobs_done INTEGER NOT NULL DEFAULT 0,
    jobs_failed INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS sync_queue (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    run_id INTEGER NOT NULL,
    job_type TEXT NOT NULL,
    person_id TEXT,
    remote_url TEXT,
    person_key TEXT NOT NULL DEFAULT '',
    remote_key TEXT NOT NULL DEFAULT '',
    payload_json TEXT,
    status TEXT NOT NULL DEFAULT 'pending',
    priority INTEGER NOT NULL DEFAULT 100,
    attempts INTEGER NOT NULL DEFAULT 0,
    available_at TEXT NOT NULL,
    claimed_at TEXT,
    completed_at TEXT,
    last_error TEXT,
    UNIQUE(run_id, job_type, person_key, remote_key),
    FOREIGN KEY (run_id) REFERENCES sync_runs(id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS person_sync_state (
    person_id TEXT PRIMARY KEY,
    last_fetched_at TEXT,
    last_notes_at TEXT,
    last_sources_at TEXT,
    last_memories_at TEXT,
    last_portrait_at TEXT,
    last_relationships_at TEXT,
    last_run_id INTEGER,
    FOREIGN KEY (last_run_id) REFERENCES sync_runs(id) ON DELETE SET NULL
);

CREATE TABLE IF NOT EXISTS persons (
    person_id TEXT PRIMARY KEY,
    name TEXT,
    gender TEXT,
    lifespan TEXT,
    birth_date TEXT,
    birth_place TEXT,
    death_date TEXT,
    death_place TEXT,
    raw_json TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS person_facts (
    person_id TEXT NOT NULL,
    seq INTEGER NOT NULL,
    fact_type TEXT,
    date_original TEXT,
    place_original TEXT,
    value_json TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (person_id, seq),
    FOREIGN KEY (person_id) REFERENCES persons(person_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS relationships (
    person_id TEXT NOT NULL,
    relation_type TEXT NOT NULL,
    related_person_id TEXT NOT NULL,
    value_json TEXT NOT NULL,
    fs_relationship_id TEXT,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (person_id, relation_type, related_person_id),
    FOREIGN KEY (person_id) REFERENCES persons(person_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS person_notes (
    person_id TEXT NOT NULL,
    note_key TEXT NOT NULL,
    subject TEXT,
    text_value TEXT,
    raw_json TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (person_id, note_key),
    FOREIGN KEY (person_id) REFERENCES persons(person_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS person_sources (
    person_id TEXT NOT NULL,
    source_key TEXT NOT NULL,
    title TEXT,
    citation TEXT,
    raw_json TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (person_id, source_key),
    FOREIGN KEY (person_id) REFERENCES persons(person_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS person_memories (
    person_id TEXT NOT NULL,
    memory_key TEXT NOT NULL,
    memory_type TEXT,
    title TEXT,
    description TEXT,
    text_value TEXT,
    raw_json TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (person_id, memory_key),
    FOREIGN KEY (person_id) REFERENCES persons(person_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS media_items (
    media_key TEXT PRIMARY KEY,
    person_id TEXT NOT NULL,
    media_role TEXT NOT NULL,
    title TEXT,
    remote_url TEXT,
    local_path TEXT,
    mime_type TEXT,
    bytes_size INTEGER,
    sha256 TEXT,
    status TEXT NOT NULL,
    raw_json TEXT,
    memory_key TEXT,
    source_key TEXT,
    updated_at TEXT NOT NULL,
    FOREIGN KEY (person_id) REFERENCES persons(person_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS dna_segments (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    person_id TEXT NOT NULL,
    source TEXT NOT NULL,
    chromosome TEXT NOT NULL,
    start_pos INTEGER NOT NULL,
    end_pos INTEGER NOT NULL,
    centimorgans REAL,
    ancestry TEXT,
    match_name TEXT,
    branch_side TEXT,
    branch_label TEXT,
    ancestor_person_id TEXT,
    segment_kind TEXT NOT NULL DEFAULT 'painter',
    uploaded_at TEXT NOT NULL,
    FOREIGN KEY (person_id) REFERENCES persons(person_id)
);

CREATE TABLE IF NOT EXISTS dna_raw_snps (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    person_id TEXT NOT NULL,
    rsid TEXT NOT NULL,
    chromosome TEXT NOT NULL,
    position INTEGER NOT NULL,
    genotype TEXT NOT NULL,
    uploaded_at TEXT NOT NULL,
    FOREIGN KEY (person_id) REFERENCES persons(person_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS dna_traits (
    rsid TEXT NOT NULL,
    category TEXT NOT NULL,
    trait_name TEXT NOT NULL,
    allele TEXT NOT NULL,
    effect TEXT NOT NULL,
    confidence TEXT,
    source_url TEXT,
    PRIMARY KEY (rsid, category, trait_name, allele)
);

CREATE TABLE IF NOT EXISTS dna_ethnicity (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    person_id TEXT NOT NULL,
    region TEXT NOT NULL,
    percentage REAL NOT NULL,
    reference_panel TEXT,
    generation_estimate TEXT,
    side TEXT,
    color_hint TEXT,
    updated_at TEXT NOT NULL,
    FOREIGN KEY (person_id) REFERENCES persons(person_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS dna_haplogroups (
    person_id TEXT PRIMARY KEY,
    y_haplogroup TEXT,
    mt_haplogroup TEXT,
    y_timeline_json TEXT NOT NULL DEFAULT '[]',
    mt_timeline_json TEXT NOT NULL DEFAULT '[]',
    notes_json TEXT NOT NULL DEFAULT '{}',
    updated_at TEXT NOT NULL,
    FOREIGN KEY (person_id) REFERENCES persons(person_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS dna_matches (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    person_id TEXT NOT NULL,
    match_name TEXT NOT NULL,
    total_cm REAL,
    segments_count INTEGER,
    predicted_relationship TEXT,
    side TEXT,
    notes_json TEXT NOT NULL DEFAULT '{}',
    updated_at TEXT NOT NULL,
    UNIQUE(person_id, match_name),
    FOREIGN KEY (person_id) REFERENCES persons(person_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS duplicate_pair_ignored (
    person_id_a TEXT NOT NULL,
    person_id_b TEXT NOT NULL,
    reason TEXT,
    created_at TEXT NOT NULL,
    PRIMARY KEY (person_id_a, person_id_b),
    FOREIGN KEY (person_id_a) REFERENCES persons(person_id) ON DELETE CASCADE,
    FOREIGN KEY (person_id_b) REFERENCES persons(person_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS person_aliases (
    alias_person_id TEXT PRIMARY KEY,
    canonical_person_id TEXT NOT NULL,
    reason TEXT,
    created_at TEXT NOT NULL,
    FOREIGN KEY (canonical_person_id) REFERENCES persons(person_id) ON DELETE CASCADE
);

CREATE TABLE IF NOT EXISTS historical_events (
    event_key TEXT PRIMARY KEY,
    scope TEXT NOT NULL,
    title TEXT NOT NULL,
    description TEXT,
    start_year INTEGER NOT NULL,
    end_year INTEGER NOT NULL,
    source_url TEXT,
    match_terms_json TEXT NOT NULL DEFAULT '[]',
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_relationships_person_id ON relationships(person_id);
CREATE INDEX IF NOT EXISTS idx_media_items_person_id ON media_items(person_id);
CREATE INDEX IF NOT EXISTS idx_sync_queue_run_status_priority ON sync_queue(run_id, status, priority, id);
CREATE INDEX IF NOT EXISTS idx_sync_queue_available_at ON sync_queue(available_at);
CREATE INDEX IF NOT EXISTS idx_person_facts_person_id ON person_facts(person_id);
CREATE INDEX IF NOT EXISTS idx_dna_segments_person_id ON dna_segments(person_id);
CREATE INDEX IF NOT EXISTS idx_dna_segments_match_name ON dna_segments(person_id, match_name);
CREATE INDEX IF NOT EXISTS idx_dna_raw_snps_person_id ON dna_raw_snps(person_id);
CREATE INDEX IF NOT EXISTS idx_dna_raw_snps_rsid ON dna_raw_snps(rsid);
CREATE INDEX IF NOT EXISTS idx_dna_ethnicity_person_id ON dna_ethnicity(person_id);
CREATE INDEX IF NOT EXISTS idx_dna_matches_person_id ON dna_matches(person_id);
CREATE INDEX IF NOT EXISTS idx_duplicate_pair_ignored_a ON duplicate_pair_ignored(person_id_a);
CREATE INDEX IF NOT EXISTS idx_duplicate_pair_ignored_b ON duplicate_pair_ignored(person_id_b);
CREATE INDEX IF NOT EXISTS idx_person_aliases_canonical ON person_aliases(canonical_person_id);
CREATE INDEX IF NOT EXISTS idx_historical_events_scope ON historical_events(scope);
CREATE INDEX IF NOT EXISTS idx_historical_events_years ON historical_events(start_year, end_year);
