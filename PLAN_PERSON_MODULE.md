# Plan: Módulo "Guardar Persona en Árbol"

Inspirado en FamilySearch / GEDCOM X. Implementación por etapas.

---

## Estado general

| Etapa | Descripción | Estado |
|-------|-------------|--------|
| 1 | Dominio: structs, validación, migración V10 | ✅ Completada — 8/8 tests pasan |
| 2 | DB layer: person_names, person_facts_v2, external_ids, relationships | ✅ Completada — 16/16 tests pasan |
| 3 | Casos de uso: create_person, create_relationship, find_duplicates | ✅ Completada — 39/39 tests pasan |
| 4 | Tests unitarios e integración | ✅ Completada — ver etapas 1-3 |
| FS | Integración mapper FamilySearch → dominio | ✅ Completada — 43 tests inline |
| GEDCOM | Integración GEDCOM import/export con tablas de dominio | ✅ Completada |
| 5 | UI: PersonFormState + render_person_form_modal | ✅ Completada |

---

## Etapa 1 — Dominio y migración ✅

**Archivos creados/modificados:**
- `src/domain/mod.rs`
- `src/domain/person.rs` — PersonDraft, PersonName, PersonFact, Gender, FactType, DateQualifier, NormalizedDate
- `src/domain/relationship.rs` — RelationshipDraft, RelationshipType, RelationshipFact
- `src/domain/validation.rs` — PersonValidator, ValidationReport, BlockingError, ValidationWarning, DataQualitySuggestion
- `src/domain/dto.rs` — CreatePersonRequest/Response, FindDuplicatesRequest, DuplicateCandidate, DuplicateConfidence
- `src/lib.rs` — añadir `pub mod domain;`
- `src/db/mod.rs` — apply_migration_v10, SCHEMA_VERSION → 10

**Qué incluye la migración V10:**
- `person_names` — nombres estructurados (given_name, surname, prefix, suffix, preferred)
- `person_facts_v2` — hechos vitales con date_normalized, date_qualifier, place_normalized
- `relationship_facts` — hechos de relación (matrimonio, divorcio)
- `person_external_ids` — mapping interno → FamilySearch/GEDCOM

---

## Etapa 2 — DB layer

**Archivos a crear:**
- `src/db/person_names.rs`
  - `insert_person_name(conn, person_id, name: &PersonName) -> Result<i64>`
  - `list_person_names(conn, person_id) -> Result<Vec<PersonNameRow>>`
  - `get_preferred_name(conn, person_id) -> Result<Option<PersonNameRow>>`

- `src/db/person_facts_v2.rs`
  - `insert_person_fact_v2(conn, person_id, fact: &PersonFact) -> Result<i64>`
  - `list_person_facts_v2(conn, person_id) -> Result<Vec<PersonFactRow>>`
  - `list_facts_by_type(conn, person_id, fact_type: &str) -> Result<Vec<PersonFactRow>>`

- `src/db/external_ids.rs`
  - `upsert_external_id(conn, person_id, ext: &ExternalPersonId) -> Result<()>`
  - `get_external_id(conn, person_id, system: &str) -> Result<Option<String>>`

- `src/db/people.rs` — añadir:
  - `create_person_full(conn, draft: &PersonDraft) -> Result<String>`
  - `find_name_candidates(conn, given_name, surname, limit) -> Result<Vec<CandidateRow>>`

- `src/db/relationships.rs` (nuevo módulo o ampliar existente):
  - `create_relationship_typed(conn, draft: &RelationshipDraft) -> Result<()>`
  - `relationship_exists(conn, person_id, rel_type, related_id) -> Result<bool>`
  - `insert_relationship_fact(conn, person_id, rel_type, related_id, fact) -> Result<i64>`

**Notas de adaptación al esquema real:**
- `persons.person_id` es `TEXT` formato `GED-NNNNNNN`
- `relationships` PK es `(person_id, relation_type, related_person_id)` — no hay `id` separado
- `person_facts` existente usa `(person_id, seq)` + `value_json` — NO tocar, crear `person_facts_v2`
- `persons.raw_json` es `NOT NULL` — insertar `'{}'` en la creación manual

---

## Etapa 3 — Casos de uso

**Archivos a crear:**
- `src/use_cases/mod.rs`
- `src/use_cases/create_person.rs`
  ```
  pub fn create_person_in_tree(conn, request: CreatePersonRequest) -> Result<CreatePersonResponse>
  ```
  Flujo:
  1. Validar con PersonValidator → error si blocking
  2. Verificar duplicados probables sin override → error si hay
  3. create_person_full → person_id
  4. Si hay contexto → create_relationship_typed
  5. Si hay external_id → upsert_external_id
  6. Retornar CreatePersonResponse

- `src/use_cases/find_duplicates.rs`
  ```
  pub fn find_potential_duplicates(conn, req: &FindDuplicatesRequest) -> Result<Vec<DuplicateCandidate>>
  ```
  Flujo:
  1. find_name_candidates (limit 50)
  2. Score cada candidato con DuplicateMatcher
  3. Filtrar score >= 0.40
  4. Ordenar por score desc

- `src/use_cases/matcher.rs`
  - `DuplicateMatcher::score(row, req) -> f32`
  - Pesos: nombre 40%, género 15%, año nacimiento 30%, lugar nacimiento 15%
  - Umbrales: ProbableDuplicate >= 0.70, PossibleDuplicate >= 0.40
  - Normalizar texto con unicode-normalization antes de comparar

- `src/use_cases/create_relationship.rs`
  ```
  pub fn create_relationship(conn, draft: &RelationshipDraft) -> Result<()>
  ```
  - Verificar que no exista relación idéntica
  - Insertar en `relationships`
  - Insertar facts en `relationship_facts`

- `src/use_cases/attach_source.rs`
  ```
  pub fn attach_source(conn, person_id, source_key) -> Result<()>
  ```
  - Verificar que la fuente no esté ya adjunta (evitar duplicados)

**Exponer en lib.rs:** `pub mod use_cases;`

---

## Etapa 4 — Tests

**Archivos a crear:**
- `tests/person_validation_tests.rs`
  - `empty_draft_blocks_on_no_names`
  - `living_with_death_fact_is_blocked`
  - `birth_after_death_is_blocked`
  - `birth_after_christening_is_blocked`
  - `death_after_burial_is_blocked`
  - `no_preferred_name_is_blocked`
  - `valid_draft_has_no_blocking_errors`
  - `warnings_do_not_block_save`
  - `marriage_age_too_young_generates_warning`
  - `unusual_death_age_generates_warning`

- `tests/duplicate_matching_tests.rs`
  - `identical_name_and_year_scores_probable`
  - `different_surnames_score_below_probable`
  - `missing_birth_year_reduces_score`
  - `gender_mismatch_reduces_score`
  - `place_similarity_increases_score`

- `tests/create_person_integration_tests.rs`
  - `create_standalone_person_succeeds`
  - `create_person_as_spouse_creates_relationship`
  - `create_person_blocked_on_probable_duplicate`
  - `create_person_with_override_bypasses_duplicate_block`
  - `create_person_stores_external_id`
  - `duplicate_relationship_is_rejected`
  - `migration_v10_is_idempotent`

---

## Etapa 5 — UI (GPUI)

**Archivos a crear:**
- `src/gui/views/person_form.rs`

**Structs:**
- `PersonFormState` — todo el estado del modal
- `AddPersonContext` — enum con variantes: Standalone, AsSpouseOf, AsParentOf, AsChildOf, AsMotherOf, AsFatherOf
- `DuplicateSearchState` — NotSearched | Searching | Done(Vec<DuplicateCandidate>) | Error(String)
- `SaveState` — Idle | Saving | Success { person_id } | Error(String)

**Funciones de render:**
- `render_person_form_modal(state, cx)` — modal completo
- `render_basic_data_section(state, cx)` — living toggle, género, nombre
- `render_vital_facts_section(state, cx)` — acordeón con nac/bautismo/def/entierro
- `render_relationship_section(state, cx)` — solo si contexto != Standalone
- `render_duplicates_section(state, cx)` — tabla con acciones
- `render_form_footer(state, cx)` — cancelar / guardar

**Integración con GpuiRoot:**
- Añadir `person_form: Option<PersonFormState>` a GpuiRoot (o sub-struct)
- Botón "+" en nodos del árbol abre el modal con el contexto correcto
- Al guardar con éxito: refrescar `tree_family` y `explorer`

---

## Decisiones tomadas

| Decisión | Elección |
|----------|----------|
| Schema existente | No tocar `person_facts`, crear `person_facts_v2` |
| IDs de persona | Mantener formato `GED-NNNNNNN` |
| Error handling | `anyhow` puro (sin `thiserror`, no está en Cargo.toml) |
| UUID | No usar; mantener `allocate_local_person_id` existente |
| Algoritmo de matching | Implementación propia (no añadir crates nuevos) |
| Crate `strsim` | Suposición: agregar en Etapa 3 si la precisión lo requiere |

---

## Integración GEDCOM — Completada

**Importer** (`src/gedcom/importer.rs`):
- `upsert_domain_tables_from_gedcom(conn, person_id, indi, fsid)` — llamada después de cada `upsert_person()`
- `parse_gedcom_name_parts(raw)` — divide "Given /Surname/" → (given_name, surname)
- `parse_gedcom_date_to_domain(value)` — parsea "15 MAR 1935", "ABT 1910", "BEF 1920", etc. → (NormalizedDate, DateQualifier)
- `gedcom_month_to_num(token)` — mapeo JAN-DEC → 1-12
- Popula `person_names`, `person_facts_v2` (Birth + Death), `person_external_ids` (fsid)

**Exporter** (`src/db/export.rs`):
- Lee `person_names WHERE preferred=1` → `gedcom_name_structured(given, surname)` para mejor NAME output
- Lee `person_external_ids WHERE source_system='familysearch'` → emite `1 _FSFTID {id}` por persona
- Lee `relationship_facts WHERE fact_type='Marriage'` → emite `1 MARR` con `2 DATE` / `2 PLAC` en registros FAM

---

## Riesgos abiertos

1. `relationships` no tiene columna `id` separada — los casos de uso deben usar la PK compuesta
2. `persons.raw_json NOT NULL` — `create_person_full` debe insertar `'{}'`
3. Normalización de texto con tildes — usar `unicode-normalization` (ya en deps) en matcher
4. El modal GPUI es el componente más complejo — reservar Etapa 5 hasta tener el backend estable
