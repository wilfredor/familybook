# FamilyBook — Plan de refactoring SOLID específico

> **Fecha:** 2026-04-06  
> **Estado:** Borrador ejecutable basado en el código actual de `main`  
> **Rama sugerida:** `refactor/solid`  
> **Alcance:** `src/gui/`, `src/use_cases/`, `src/domain/repositories.rs`, `src/db/repository.rs`  
> **No cambia:** esquema SQLite, `SCHEMA_VERSION`, API pública de `src/lib.rs`

---

## 1. Objetivo de este documento

Este plan convierte el refactoring SOLID en una secuencia de cambios **compilables, acotados y verificables**. El punto importante es que parte de las abstracciones **que ya existen** en el repo:

- `src/use_cases/create_person.rs` ya trabaja contra traits de dominio.
- `src/use_cases/load_person.rs` ya concentra lecturas dispersas en un snapshot.
- `src/db/repository.rs` ya implementa traits para `Sqlite*Repository<'conn>` y también para `Connection`.
- `GpuiRoot` ya tiene sub-estados útiles: `tree`, `explorer`, `fs`, `historical`, `sync`, `dna`, `conn`.

### No objetivos

- Reescribir toda la GUI de una vez.
- Introducir un `AppDb` genérico o una capa de DI nueva.
- Cambiar la UX o mezclar refactor con features.
- Volver async los traits de dominio.

---

## 2. Línea base real del repositorio

| Elemento | Estado actual | Evidencia |
|---|---|---|
| Router central | `src/gui/update.rs` tiene **2239 líneas** y un único `match msg` | `handle_message` inicia en L6 |
| Mensajes globales | `src/gui/messages.rs` tiene **734 líneas** y `AppMessage` define **125 variantes** | enum en L12 |
| Estado raíz | `GpuiRoot` está en `src/gui/mod.rs` L418-L530 y mezcla shell UI, proyecto, estado de vista y persistencia | `mod.rs` |
| Vista gigante 1 | `src/gui/views/tree_fan.rs` tiene **2470 líneas** | render + geometry + paint + SVG + tests |
| Vista gigante 2 | `src/gui/views/dna_markers.rs` tiene **1788 líneas** | render + ideograma + tabla + helpers |
| Operaciones mezcladas | `src/gui/book_dna_ops.rs` tiene **1417 líneas** | libro + ADN + export + haplogrupos |
| Import/restore mezclado | `src/gui/backup_import_ops.rs` tiene **1075 líneas** | import + preview + restore |
| Use cases exportados hoy | `attach_source`, `create_person`, `create_relationship`, `find_duplicates`, `load_person`, `load_tree`, `matcher` | `src/use_cases/mod.rs` |
| Acceso DB directo en GUI | Hay **135** ocurrencias de `db::open_connection` bajo `src/gui/` | `rg -c "db::open_connection" src/gui` |

### 2.1 Hotspots de `db::open_connection` en `src/gui/`

| Archivo | Ocurrencias | Comentario |
|---|---:|---|
| `src/gui/book_dna_ops.rs` | 19 | ADN, exportaciones y haplogrupos en el mismo módulo |
| `src/gui/update.rs` | 17 | El router todavía ejecuta trabajo de dominio |
| `src/gui/media_ops.rs` | 8 | CRUD media + promote/open |
| `src/gui/cases_ops.rs` | 8 | Casos de investigación |
| `src/gui/dna_ops.rs` | 6 | Carga y mutaciones ADN |
| `src/gui/backup_import_ops.rs` | 5 | Preview + restore + migración de DB |
| `src/gui/person_edit_ops.rs` | 5 | Edición de persona |
| `src/gui/sources_ops.rs` | 5 | CRUD de fuentes |
| `src/gui/tree_expansion.rs` | 5 | Cargas on-demand del árbol |
| `src/gui/mod.rs` | 4 | Preferencias y estado de proyecto en el shell root |

Hay muchos módulos más con 1-4 aperturas directas de conexión. Por eso la fase DIP debe ejecutarse por prioridades, no como un commit monolítico.

### 2.2 Archivos de vista con mayor impacto al migrar `AppMessage::*`

| Archivo | Usos de `AppMessage::*` |
|---|---:|
| `src/gui/views/explorer_panels.rs` | 22 |
| `src/gui/views/dna_matches.rs` | 19 |
| `src/gui/views/dna.rs` | 18 |
| `src/gui/views/explorer_detail.rs` | 17 |
| `src/gui/views/dna_trait_db.rs` | 15 |
| `src/gui/views/data.rs` | 14 |
| `src/gui/views/explorer.rs` | 13 |
| `src/gui/views/wizard.rs` | 12 |
| `src/gui/views/dna_markers.rs` | 11 |
| `src/gui/views/dna_cases.rs` | 10 |

Esto define el orden de migración de call sites cuando `AppMessage` se parta.

---

## 3. Diagnóstico SOLID aterrizado al código

### 3.1 SRP — Single Responsibility Principle

- `update.rs` no sólo enruta mensajes: también abre conexiones, arma `spawn`, decide navegación, hace mutaciones de estado y persiste cambios.
- `GpuiRoot` mezcla cuatro niveles distintos:
  - infraestructura (`db_path`, `assets_path`, handles de scroll),
  - shell UI (`active_view`, `notice`, overlays),
  - proyecto (`current_fbook_path`, `project_dirty`, `pending_project_action`, recovery),
  - features (`tree`, `explorer`, `dna`, `sync`, `historical`, `conn`).
- `book_dna_ops.rs` contiene un método real de libro (`load_book_if_needed`) y más de veinte métodos de ADN (`load_dna_for_person`, `load_snp_markers`, `save_trait_form`, `export_dna_csv`, `compute_haplogroups`, etc.).
- `tree_fan.rs` mezcla `render_tree_fan_scene`, cálculo geométrico, painting canvas, SVG, helpers de texto y tests.

### 3.2 OCP — Open/Closed Principle

Agregar una feature todavía obliga a tocar:

1. `src/gui/messages.rs`
2. `src/gui/update.rs`
3. una o varias vistas que emiten `AppMessage::*`
4. a veces `src/gui/mod.rs` si además se agrega estado

Eso hace que el núcleo de la app cambie por casi cualquier feature transversal.

### 3.3 ISP — Interface Segregation Principle

- `AppMessage` obliga a todos los emisores a conocer las 125 variantes.
- `PersonQueries` contiene `get_person_detail`, pero el mock actual no lo satisface de forma útil: `MockPersonRepository::get_person_detail` devuelve `Ok(None)` en `src/domain/repositories.rs` L294-L298.

### 3.4 LSP — Liskov Substitution Principle

`MockPersonRepository` no es un sustituto completo para tests del panel de detalle porque no puede devolver `PersonDetail`. En la práctica, los tests de lectura detallada quedan empujados a usar SQLite real o a no cubrir ese camino.

### 3.5 DIP — Dependency Inversion Principle

El problema real hoy no es “usar mal un `AppDb`”; el problema es que **no existe** un `AppDb` en `GpuiRoot`. La GUI depende de `db_path: PathBuf` y abre conexiones concretas con `db::open_connection` en cada módulo.

Abstracciones ya disponibles para reutilizar:

- `create_person_in_tree(...)` en `src/use_cases/create_person.rs`
- `load_person::load(&Connection, person_id)` en `src/use_cases/load_person.rs`
- `SqlitePersonRepository<'conn>`, `SqliteRelationshipRepository<'conn>`, `SqliteEventRepository<'conn>` en `src/db/repository.rs`
- Implementaciones de traits directamente sobre `Connection` en `src/db/repository.rs`

Corolario: el plan debe apoyarse en esas piezas; **no** inventar constructores como `SqlitePersonRepository::open(&self.db_path)` porque hoy no existen.

---

## 4. Arquitectura objetivo realista

```text
┌─────────────────────────────────────────────────────────────┐
│ GUI / GPUI                                                 │
│  views/* emiten SubMsg por dominio                         │
│  update.rs = router fino + pocas orquestaciones cruzadas   │
│  handlers/* = lógica de coordinación por dominio           │
└─────────────────────────────┬───────────────────────────────┘
                              ▼
┌─────────────────────────────────────────────────────────────┐
│ Application / Use Cases                                    │
│  create_person, load_person, load_tree, batch edits, CRUD  │
│  de facts/notes/sources, project preferences, etc.         │
└─────────────────────────────┬───────────────────────────────┘
                              ▼
┌─────────────────────────────────────────────────────────────┐
│ Domain                                                     │
│  repositories.rs define traits pequeñas y composables      │
└─────────────────────────────┬───────────────────────────────┘
                              ▼
┌─────────────────────────────────────────────────────────────┐
│ Infrastructure                                              │
│  db/repository.rs + db/* concretos                         │
│  rusqlite::Connection sigue siendo síncrona                │
└─────────────────────────────────────────────────────────────┘
```

### Reglas de diseño

1. El async vive en GPUI (`spawn`, `background_executor`), no en los traits de dominio.
2. Las escrituras pasan por use cases o helpers de dominio; la GUI no llama `insert/update/delete` directamente.
3. Las lecturas pueden seguir usando funciones tipo `load_person::load` mientras no exista una abstracción mejor y estable.
4. `update.rs` debe terminar como router, no como módulo de negocio.

---

## 5. Mapa de módulos destino

| Módulo destino | Secciones actuales de `AppMessage` | Lógica existente a reutilizar |
|---|---|---|
| `UiMsg` | Navigation, Status / Info, UI / Theme / Language, global search, tree highlight, carga lazy de Map/Anniversaries | `theme_settings_ops.rs`, `status_connection_ops.rs`, `map_ops.rs` |
| `ProjectMsg` | Project management, Backup / Data, GEDCOM Import Preview, startup recovery | `backup_ops.rs`, `backup_import_ops.rs`, `project_recovery.rs`, `recent_files.rs` |
| `ExplorerMsg` | Person / Explorer, Relationship management, Person form, People list / search, batch edit, places autocomplete, advanced filters, histórico inline del detail panel | `person_ops.rs`, `person_edit_ops.rs`, `person_link_ops.rs`, `people_lookup_ops.rs` |
| `TreeMsg` | Tree, descendants on-demand, export/print tree | `tree_loading_ops.rs`, `tree_expansion.rs`, `tree_interaction.rs`, `tree_viewport.rs` |
| `MediaMsg` | Media | `media_ops.rs` |
| `DnaMsg` | DNA, tree-link, X-DNA, comparator, prioritizer, cases, case history, conflicts, hypotheses, haplogrupos, import ADN desde FS | `dna_ops.rs`, `book_dna_ops.rs`, `cases_ops.rs`, `compare_ops.rs`, `priority_ops.rs`, `conflict_ops.rs`, `hypotheses_ops.rs` |
| `SyncMsg` | Sync / FamilySearch, auth, settings | `sync_worker.rs`, `sync_snapshot_ops.rs`, `fs_auth.rs`, `fs_auth_events.rs`, `fs_settings.rs` |
| `ConnectionsMsg` | Connections view | estado y helpers actuales de `GpuiRoot` |
| `SourcesMsg` | Sources CRUD | `sources_ops.rs` |
| `NotesMsg` | Notes CRUD | `notes_ops.rs` |
| `FactsMsg` | Fact editor, marriage editor | hoy está mayormente inline en `update.rs`; debe extraerse a `facts_ops.rs` y `marriage_ops.rs` |
| `HistoricalMsg` | Historical view, anniversaries | `historical_ops.rs`, `historical_edit_ops.rs` |
| `BookMsg` | Book | `family_sheet_ops.rs` + parte libro de `book_dna_ops.rs` |
| `DedupeMsg` | Dedupe | `dedupe_ops.rs` |

Nota: `DnaMsg` es grande incluso después de la separación. Eso es aceptable en la primera pasada si evita reabrir `update.rs`. Si queda por encima de ~40 variantes, la segunda ronda puede partirlo internamente (`dna_matches`, `dna_analysis`, `dna_cases`).

---

## 6. Fases del refactoring

### FASE A — Partir `AppMessage` sin mover lógica

**Objetivo:** reemplazar el mega-enum por sub-enums de dominio manteniendo compatibilidad de call sites.

**Importante:** el cambio `messages.rs` -> `messages/mod.rs` debe ser atómico; Rust no permite convivir con ambos.

**Estructura objetivo:**

```text
src/gui/messages/
  mod.rs
  ui.rs
  project.rs
  explorer.rs
  tree.rs
  media.rs
  dna.rs
  sync.rs
  connections.rs
  sources.rs
  notes.rs
  facts.rs
  historical.rs
  book.rs
  dedupe.rs
```

**Wrapper final:**

```rust
#[derive(Debug, Clone)]
pub(crate) enum AppMessage {
    Ui(UiMsg),
    Project(ProjectMsg),
    Explorer(ExplorerMsg),
    Tree(TreeMsg),
    Media(MediaMsg),
    Dna(DnaMsg),
    Sync(SyncMsg),
    Connections(ConnectionsMsg),
    Sources(SourcesMsg),
    Notes(NotesMsg),
    Facts(FactsMsg),
    Historical(HistoricalMsg),
    Book(BookMsg),
    Dedupe(DedupeMsg),
}
```

**Mecanismo de transición recomendado:**

```rust
impl From<ExplorerMsg> for AppMessage {
    fn from(value: ExplorerMsg) -> Self { Self::Explorer(value) }
}
```

Eso permite migrar vistas con `ExplorerMsg::SelectPerson(pid).into()` y evita un parche masivo con wrappers explícitos en cada listener.

**Orden de migración de call sites:**

1. `explorer_panels.rs`
2. `dna_matches.rs`
3. `dna.rs`
4. `explorer_detail.rs`
5. `dna_trait_db.rs`
6. `data.rs`
7. `explorer.rs`
8. `wizard.rs`
9. `dna_markers.rs`
10. `dna_cases.rs`

**Criterio de salida de Fase A**

- `src/gui/messages.rs` desaparece y queda reemplazado por `src/gui/messages/mod.rs`.
- Todas las vistas ya emiten sub-mensajes.
- `update.rs` todavía puede seguir haciendo el `match`, pero ya sobre variantes wrapper.
- No se cambia comportamiento.

---

### FASE B — Convertir `update.rs` en router fino

**Objetivo:** sacar la coordinación por dominio de `update.rs`.

**Trait canónico:**

```rust
pub(crate) trait MessageHandler<Msg> {
    fn handle_msg(&mut self, msg: Msg, cx: &mut Context<GpuiRoot>);
}
```

**Estructura objetivo:**

```text
src/gui/handlers/
  mod.rs
  ui_handler.rs
  project_handler.rs
  explorer_handler.rs
  tree_handler.rs
  media_handler.rs
  dna_handler.rs
  sync_handler.rs
  connections_handler.rs
  sources_handler.rs
  notes_handler.rs
  facts_handler.rs
  historical_handler.rs
  book_handler.rs
  dedupe_handler.rs
```

**Orden de extracción recomendado:**

1. `ui_handler.rs` y `project_handler.rs`  
   Menos riesgo de lógica de detalle; quitan navegación, shell y persistencia de proyecto.
2. `tree_handler.rs` y `media_handler.rs`
3. `sources_handler.rs`, `notes_handler.rs`, `facts_handler.rs`
4. `explorer_handler.rs`
5. `dna_handler.rs`
6. `sync_handler.rs`, `historical_handler.rs`, `dedupe_handler.rs`

**Excepciones que pueden quedarse temporalmente en el router**

- `NavigateTo(View::Map)` porque dispara carga lazy de `map_people`.
- `NavigateTo(View::Anniversaries)` porque dispara `LoadAnniversaries`.
- `GlobalSearchNavigate` porque decide entre Tree y Explorer.
- `StartFamilySearchProject` porque ramifica según `workspace_active`.

Esas ramas son coordinación transversal; no merece la pena forzarlas a un handler demasiado pronto.

**Estado final esperado de `update.rs`**

- `match` solo hace dispatch por wrapper.
- A lo sumo conserva 3-4 orquestaciones cruzadas.
- No abre DB.
- No contiene lógica CRUD inline.

---

### FASE C — Extraer use cases para escrituras

**Objetivo:** sacar operaciones de escritura del router y de módulos GUI adyacentes.

**Patrones reales a reutilizar**

- Escrituras: `src/use_cases/create_person.rs`
- Lecturas agrupadas: `src/use_cases/load_person.rs`
- Repositorios concretos: `src/db/repository.rs`

**Ejemplo correcto de uso**

```rust
let conn = db::open_connection(&db_path)?;
let repo = SqlitePersonRepository::new(&conn);
let updated = BatchPersonEditUseCase::new(repo)
    .batch_set_death_place(&ids, &place)?;
```

**No usar** ejemplos del tipo `SqlitePersonRepository::open(&self.db_path)` porque hoy no existen.

#### FASE C1 — Sacar escrituras de `update.rs`

Prioridad exacta por variantes actuales:

- `BatchApplyDeathPlace`
- `BatchMarkDeceased`
- `QuickSetBirthPlace`
- `QuickSetDeathPlace`
- `SaveFact`
- `DeleteFact`
- `SaveMarriageFact`
- `ToggleFactLink`

**Use cases mínimos a crear:**

```text
src/use_cases/
  batch_person_edit.rs
  person_fact_crud.rs
  marriage_fact.rs
  relationship_delete.rs
  person_delete.rs
```

#### FASE C2 — Sacar CRUD de módulos GUI laterales

Archivos objetivo:

- `src/gui/person_edit_ops.rs`
- `src/gui/notes_ops.rs`
- `src/gui/sources_ops.rs`
- `src/gui/media_ops.rs`
- `src/gui/historical_edit_ops.rs`

**Use cases candidatos:**

```text
src/use_cases/
  notes_crud.rs
  sources_crud.rs
  media_crud.rs
  historical_events_crud.rs
```

#### FASE C3 — Mantener lecturas complejas en adapters existentes

No reescribir todavía:

- `use_cases::load_person::load`
- cargas complejas del árbol
- lecturas analíticas de ADN

Primero se eliminan escrituras inline; luego se decide si una lectura merece un repository trait o un helper estable.

**Criterio de salida de Fase C**

- `update.rs` ya no contiene escrituras SQL inline.
- Ninguna rama de escritura GUI llama directamente `familybook::db::*::insert/update/delete`.
- Los nuevos use cases dependen de traits o de adapters concretos ya existentes.

---

### FASE D — Reducir `GpuiRoot` moviendo estado de shell/proyecto

**Objetivo:** aprovechar que ya existen `tree`, `explorer`, `fs`, `historical`, `sync`, `dna`, `conn` y sacar del root lo que hoy sigue siendo estado top-level de shell.

#### D1 — Mover flags y paths, no inputs complejos

**Mover a `ProjectState`:**

- `current_fbook_path`
- `project_dirty`
- `project_save_state`
- `project_dirty_seq`
- `project_saved_seq`
- `project_active_save_seq`
- `pending_project_save`
- `workspace_recovery_mode`
- `reopen_last_project`
- `wizard_import_menu_open`
- `showing_recent_fbooks`
- `confirm_close_project`
- `pending_project_action`
- `continue_pending_project_action_after_save`
- `gedcom_pending_import`
- `gedcom_conflict_resolutions`

**Mover a `UiState`:**

- `global_search_open`
- `shortcuts_overlay_open`
- `theme_combo_open`
- `lang_combo_open`
- `settings_section`
- `settings_open`
- `person_id_tooltip`
- `person_id_tooltip_copied`
- `person_id_overlay_pid`
- `person_id_overlay_anchor`
- `person_id_overlay_copied_pid`
- `person_id_overlay_hovered`
- `person_id_overlay_trigger_hovered`

**Mover a `BackupState`:**

- `auto_backup_restore_confirm`
- `startup_recovery_offer`

**Mantener top-level en D1:**

- `db_path`
- `assets_path`
- `scroll_handle`
- `sync_log_scroll_handle`
- `notice`
- `workspace_active`
- `active_view`
- `search_input`
- `tree_search_input`
- `map_filter`
- `map_people`
- `map_people_loaded`

**Posponer a D2 por churn de render:**

- `global_search_input`
- `settings_search_input`
- `person_edit_undo_stack`
- `person_edit_redo_stack`

#### Archivos a crear

```text
src/gui/state/
  project_state.rs
  ui_state.rs
  backup_state.rs
```

`src/gui/state/mod.rs` debe re-exportarlos igual que hoy re-exporta `tree_state`, `dna_state`, etc.

**Criterio de salida de Fase D**

- `GpuiRoot` vuelve a ser principalmente infraestructura + agregador de sub-estados.
- Las mutaciones de proyecto y shell UI ya no tocan campos top-level dispersos.
- No se intenta extraer `MapState`, `BookState` o `InfoState` en la misma fase.

---

### FASE E — Partir archivos gigantes por cortes naturales

#### E.1 `tree_fan.rs` -> 5 archivos

El archivo actual ya expone los cortes de forma bastante clara:

- `render_tree_fan_scene`, `fan_person_hover_card`, `build_fan_labels_layer`
- `fan_cached_geometry`, `build_fan_chart_geometry`, `fan_world_bounds`, helpers polares
- `paint_fan_canvas_scene`, `paint_polygon`, `paint_polyline`
- `build_fan_chart_svg`, `build_traditional_fan_chart_svg`, `build_familysearch_fan_chart_svg`, `push_*svg`
- helpers de texto: `wrap_name_lines_with_limit`, `ellipsize`, `initials_for_label`, `split_name_for_label`, `build_sector_label_svg`

**Estructura objetivo:**

```text
src/gui/views/tree_fan/
  mod.rs
  geometry.rs
  paint.rs
  svg_export.rs
  text.rs
```

**Nota de implementación:** dejar los tests en `mod.rs` en la primera pasada simplifica reexports y evita mover demasiadas referencias internas al mismo tiempo.

#### E.2 `dna_markers.rs` -> 4 archivos

Puntos de corte reales del archivo:

- `render_dna_markers`
- `render_snp_table`, `render_chr_snp_list`
- `render_ideogram_overview`, `render_chromosome_detail`
- helpers `genotype_color`, `category_badge_color`, `consequence_color`, `chrom_index`, `roh_interpretation`

**Estructura objetivo:**

```text
src/gui/views/dna_markers/
  mod.rs
  data.rs
  table.rs
  ideogram.rs
```

#### E.3 `book_dna_ops.rs` -> 4 módulos coherentes

El archivo actual tiene un único método claramente “Book”: `load_book_if_needed`. Todo lo demás es ADN.

**Estructura objetivo:**

```text
src/gui/
  book_ops.rs
  dna_snapshot_ops.rs
  dna_export_ops.rs
  haplogroup_ops.rs
```

**Mover exactamente:**

- `book_ops.rs`  
  `load_book_if_needed`
- `dna_snapshot_ops.rs`  
  `load_dna_for_person`, `load_dna_snapshot`, `load_snp_markers`, `load_roh`, `load_chromosome_detail`, `load_trait_db`, `open_trait_form`, `save_trait_form`, `delete_trait`, `load_snp_genome_stats`, `load_snp_library`, `fetch_snpedia_page`
- `dna_export_ops.rs`  
  `import_traits_csv`, `start_snp_annotation_download`, `export_dna_csv`, `export_dna_matches_csv`, `export_dna_segments_csv`, `export_dna_traits_csv`, `export_dna_ethnicity_csv`
- `haplogroup_ops.rs`  
  `import_haplo_db`, `refresh_haplo_db_stats`, `compute_haplogroups`

**Criterio de salida de Fase E**

- `tree_fan.rs`, `dna_markers.rs` y `book_dna_ops.rs` dejan de ser módulos monolíticos.
- No se rompe la API interna de render ni se cambian mensajes.

---

### FASE F — Segregar `get_person_detail` del resto de consultas de persona

**Objetivo:** corregir la mezcla actual entre consultas básicas de persona y detalle enriquecido.

**Cambio propuesto en `src/domain/repositories.rs`:**

```rust
pub trait PersonQueries {
    fn list_people(&self, query: &str, limit: u32, offset: u32) -> Result<Vec<PersonRow>>;
    fn count_people(&self, query: &str) -> Result<i64>;
    fn get_person(&self, person_id: &str) -> Result<Option<PersonRow>>;
    fn list_people_lookup(&self) -> Result<Vec<PersonLookupRow>>;
    fn find_name_candidates(...) -> Result<Vec<CandidateRow>>;
    fn person_exists(&self, person_id: &str) -> Result<bool>;
}

pub trait PersonDetailQueries {
    fn get_person_detail(&self, person_id: &str) -> Result<Option<PersonDetail>>;
}
```

**Implementaciones a tocar:**

- `SqlitePersonRepository<'conn>`
- `Connection`
- `MockPersonRepository`

**Recomendación práctica:** en vez de crear un mock totalmente nuevo, extender `MockPersonRepository` con un mapa de detalles de prueba suele producir menos churn en tests existentes.

**Criterio de salida de Fase F**

- Los tests del panel de detalle pueden usar mock útil.
- `PersonQueries` ya no obliga a cargar detalle enriquecido.

---

### FASE G — Eliminar `db::open_connection` de `src/gui/`

**Objetivo final DIP:** ningún archivo bajo `src/gui/` debe abrir una conexión directamente.

#### Orden realista por hotspots

1. `update.rs`
2. `book_dna_ops.rs` / nuevos módulos ADN
3. `media_ops.rs`
4. `cases_ops.rs`
5. `dna_ops.rs`
6. `person_edit_ops.rs`, `sources_ops.rs`, `tree_expansion.rs`, `backup_import_ops.rs`
7. `mod.rs`, `tree_loading_ops.rs`, `status_connection_ops.rs`, `link_ops.rs`
8. restos de baja frecuencia

#### Regla final

- Escrituras: use case o adapter de dominio.
- Lecturas simples: repository trait o helper concentrado.
- Validaciones de archivos/backup que hoy viven en vistas GUI deben moverse a `src/db/` o `src/fbook/`, no quedarse en `src/gui/views/`.

**Verificación automatizable**

```bash
rg "db::open_connection" src/gui
```

Ese comando debe quedar sin resultados.

---

## 7. Orden de ejecución recomendado

```text
A mensajes
→ B handlers/router
→ C use cases de escritura
→ D estado shell/proyecto
→ E vistas gigantes
→ F segregación de repositorios
→ G cierre DIP
```

### Secuencia de commits sugerida

```text
refactor(messages): split AppMessage into domain sub-enums
refactor(router): extract domain handlers from update.rs
refactor(use-cases): remove inline writes from update.rs
refactor(state): extract project/ui/backup state from GpuiRoot
refactor(views): split tree_fan into geometry/paint/svg/text
refactor(views): split dna_markers into data/table/ideogram
refactor(gui): split book_dna_ops into book/dna/export/haplogroup modules
refactor(domain): separate PersonDetailQueries from PersonQueries
refactor(gui): remove remaining direct db::open_connection calls
```

Regla práctica: **una fase = un tipo de cambio**. No mezclar “split de mensajes” con “nueva lógica de dominio” en el mismo commit.

---

## 8. Invariantes a preservar

1. `SCHEMA_VERSION` no cambia.
2. `src/lib.rs` no cambia su API pública.
3. El patrón async de GPUI sigue igual: `spawn` + `background_executor`.
4. El refactor no introduce silencios nuevos ante error.
5. Cada fase compila por sí sola.

---

## 9. Métricas de salida

| Métrica | Línea base | Objetivo |
|---|---:|---:|
| Variantes leaf en `AppMessage` | 125 en 1 enum | 13-14 sub-enums |
| Líneas en `update.rs` | 2239 | < 150 al final de B, ideal < 80 al final del refactor |
| `db::open_connection` en `src/gui/` | 135 | 0 |
| Archivos críticos > 1400 líneas | 4 confirmados | 0 |
| Use cases exportados en `src/use_cases/mod.rs` | 7 | 12+ |
| Archivos en `src/gui/handlers/` | 0 | 12+ |

---

## 10. Antipatrones a evitar

| Antipatrón | Por qué evitarlo |
|---|---|
| Inventar un `AppDb` genérico en mitad del refactor | Añade una abstracción nueva y no resuelve el acoplamiento real |
| Crear `Sqlite*Repository::open(PathBuf)` sólo para “encajar” con el plan | Esconde el lifetime real de `Connection` y se desvía del diseño actual |
| Meter toda la lógica en un `router.rs` nuevo | Sólo cambia de archivo el mismo god-object |
| Partir `AppMessage` y reescribir comportamiento a la vez | Hace imposible aislar regresiones |
| Mover todos los `Entity<GpuiTextInput>` en la misma fase que los flags | Dispara churn en render y listeners |
| Dejar `book_dna_ops.rs` como forwarder permanente | Mantiene el acoplamiento aunque cambie de nombre |
| Pasar traits de dominio a `async fn` | `rusqlite` es síncrono; el async está en la capa GUI |

---

## 11. Comandos de seguimiento útiles

```bash
# Estado del router
wc -l src/gui/update.rs

# Estado del enum/mensajes
rg "pub\\(crate\\) enum AppMessage" src/gui/messages*

# Acceso DB directo desde GUI
rg "db::open_connection" src/gui

# Hotspots de tamaño
wc -l src/gui/update.rs src/gui/views/tree_fan.rs src/gui/views/dna_markers.rs src/gui/book_dna_ops.rs
```

---

*Actualizar este documento cuando cambie la línea base o cuando una fase se cierre por completo. Si una métrica cambia en el código, la cifra del plan debe cambiar con ella.*
