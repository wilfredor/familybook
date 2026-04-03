# FamilyBook — Contexto de Desarrollo por Fases

> Documento de referencia para retomar el proyecto en cualquier conversación.
> Actualizado: 2026-04-03 · Branch activo: `radical-refactor`

---

## Visión general

**FamilyBook** es una aplicación de genealogía familiar con:
- Árbol genealógico interactivo
- Análisis de ADN (12 pestañas especializadas)
- Sincronización con FamilySearch
- Importación/exportación GEDCOM, ZIP, 7z, .fbook
- Generación de libro de familia en PDF

**Stack técnico:**
| Capa | Tecnología |
|------|-----------|
| GUI nativa | GPUI (framework de Zed editor) |
| Base de datos | SQLite via rusqlite |
| Runtime async | tokio |
| Tests | cargo test (279 pasando, 0 fallos) |
| Build | `cargo build` desde raíz `/Users/wilfredor/src/familybook` |

---

## Fase 0 — Prototipo Python (completada, archivada)

**Estado:** Completada. El backend Python sigue existiendo en el repo pero la GUI principal es Rust.

**Qué se construyó:**
- Servidor HTTP Python (`familybook_app.py`) con `ThreadingHTTPServer`
- Base de datos SQLite en `output/familybook.sqlite`
- UI web: `ui/index.html` + `ui/app.js` + `ui/styles.css` (vanilla JS)
- Puerto 8766, host 127.0.0.1

**Esquema SQL — versiones:**
| Versión | Cambio |
|---------|--------|
| v1-v3 | Schema inicial (personas, relaciones, eventos, fuentes) |
| v4 | Añade `memory_key/source_key` a `media_items`, `last_relationships_at`, `fs_relationship_id` |
| v5 | Añade tabla `dna_segments` |

**APIs REST implementadas:**
- `GET/POST /api/people` — CRUD personas
- `GET/POST /api/backup/full7z` — backup 7z (requiere py7zr)
- `POST /api/import/backup` — importar ZIP o 7z
- `POST /api/import/gedcom` — importar GEDCOM
- `GET /api/book/markdown`, `GET /api/book/pdf` — libro familia (pandoc)
- `GET /api/backup/capabilities` → `{py7zr, pandoc, pandoc_path}`
- `POST/GET/DELETE /api/people/{id}/dna` — segmentos ADN

**Archivos clave Python:**
- `familybook_db.py` — schema, migraciones, persistencia
- `familybook_mirror.py` — queries de lectura + `generate_book_markdown()`
- `familybook_app.py` — servidor HTTP, todos los endpoints
- `familybook_gedcom.py` — parser + importador GEDCOM

---

## Fase 1 — GUI Rust inicial (completada)

**Estado:** Completada en branch previo, fusionada.

**Qué se construyó:**
- Aplicación nativa GPUI con ventana completa
- Vista Explorer: lista de personas + detalle + edición
- Vista Tree: árbol genealógico básico
- Vista Sync: sincronización FamilySearch (OAuth)
- Vista DNA: tabs básicos (summary, ethnicity, matches, painter, haplogroups, traits)
- Sistema i18n (Español / English) en `src/gui/i18n/`
- Sistema de temas claro/oscuro en `src/gui/theme/`

**Arquitectura inicial:**
```
GpuiRoot (god struct)
├── fields dispersos (~80 campos)
├── update.rs (dispatcher Elm-like)
└── views/ (archivos de render)
```

---

## Fase 2 — Radical Refactor (completada, branch: `radical-refactor`)

**Estado:** Completada. Tests: 260/260 pasando al finalizar. Branch aún no fusionado a `main`.

**Motivación:** Archivos de hasta 1,760 líneas, duplicaciones en 6+ sitios, god struct imposible de mantener.

### 2.1 — Capa de dominio

**Archivos en `src/domain/`:**
```
repositories.rs     ← traits canónicos (fusión de 2 archivos previos)
person.rs           ← tipos de dominio persona
relationship.rs     ← tipos de dominio relación
dto.rs              ← Data Transfer Objects
domain_methods.rs   ← lógica de dominio pura
text.rs             ← helpers de texto
validation.rs       ← validaciones
value_objects.rs    ← value objects (fechas, lugares, etc.)
```

**Traits en `domain/repositories.rs`:**
`PersonQueries`, `PersonCommands`, `PersonRepository`,
`RelationshipQueries`, `RelationshipCommands`, `RelationshipRepository`,
`EventQueries`, `EventCommands`, `EventRepository`,
`ExternalIdRepository`, `SourceRepository`

### 2.2 — Capa de base de datos

**Archivos en `src/db/`:**
```
repository.rs           ← implementaciones SQLite (Sqlite*Repository wrappers)
migrations.rs           ← SCHEMA_VERSION + apply_migration_vN()
person_facts.rs         ← shim compat v2-first con fallback legacy
person_facts_v2.rs      ← almacenamiento estructurado canónico
person_names.rs         ← queries de nombres de personas
relationships.rs        ← queries de relaciones
events.rs               ← queries de eventos
sources.rs              ← queries de fuentes
media.rs                ← queries de multimedia
external_ids.rs         ← IDs externos (FamilySearch, etc.)
external_payloads.rs    ← payloads externos cacheados
import.rs               ← importación de datos
metadata.rs             ← metadatos de la base de datos
runs.rs                 ← historial de ejecuciones/operaciones
status.rs               ← estado de la base de datos
sync.rs                 ← operaciones de sincronización en DB
timeline.rs             ← timeline de eventos
dedupe.rs               ← detección de duplicados
export.rs               ← GEDCOM export
export_builder.rs       ← builder para exportación
dna.rs                  ← re-exports y tipos de respuesta DNA
dna_segments.rs         ← tabla dna_segments (IBD segments)
dna_snp_annotations.rs  ← tabla dna_snp_annotations (anotaciones Ensembl)
dna_traits_crud.rs      ← CRUD tabla dna_trait_entries
```

### 2.3 — Estado GUI tipado

**`src/gui/state/` (sub-structs tipados, extraídos del god struct):**
```
tree_state.rs           ← TreeState: zoom, pan, drag, expansion caches, pedigree
explorer_state.rs       ← ExplorerState: persona activa, media, historial, form
fs_state.rs             ← FsState: auth FamilySearch, config, inputs
dna_state.rs            ← DnaViewState: todos los campos DNA (ver Fase 3)
connection_state.rs     ← ConnectionState: rutas de conexión entre personas
historical_state.rs     ← HistoricalState: eventos históricos
sync_state.rs           ← SyncState: estado de sincronización activa
snapshots.rs            ← snapshots de estado para deshacer/historial
```

### 2.4 — Refactor de vistas (explorer)

**Archivos en `src/gui/views/explorer*.rs` (13 archivos):**
```
explorer.rs                 ← render principal + lista de personas
explorer_detail.rs          ← panel de detalle de persona
explorer_dialogs.rs         ← diálogos modales
explorer_edit_form.rs       ← formulario inline de edición
explorer_header.rs          ← cabecera de la vista
explorer_media.rs           ← galería de multimedia
explorer_media_detail.rs    ← detalle de elemento multimedia
explorer_panels.rs          ← composición de paneles
explorer_rels.rs            ← relaciones (vista principal)
explorer_rels_parents.rs    ← relaciones: padres
explorer_rels_children.rs   ← relaciones: hijos
explorer_rels_spouses.rs    ← relaciones: cónyuge/pareja
explorer_rels_graph.rs      ← grafo de relaciones
```

**Constantes/helpers extraídos a `src/gui/mod.rs`:**
- `SPINNER_FRAMES: [&str; 4]` (antes duplicado en 6 archivos)
- `fn is_local_person(pid: &str) -> bool` (antes duplicado en 5 sitios)
- `fn open_rel_link_mode(...)` (antes duplicado en 3 sitios)

### 2.5 — Árbol genealógico interactivo

**Archivos en `src/gui/views/tree*.rs` (10 archivos):**
```
tree.rs                 ← render principal + find_person_lookup_matches
tree_canvas.rs          ← canvas de dibujo del árbol
tree_layout.rs          ← algoritmo de layout (posiciones x,y de nodos)
tree_types.rs           ← tipos: TreeNode, TreeEdge, TreeLayout
tree_controls.rs        ← barra de controles (zoom, pan, export)
tree_node_cards.rs      ← tarjetas visuales de personas
tree_node_buttons.rs    ← botones de acción en nodos (añadir, colapsar)
tree_collapse.rs        ← lógica de colapso/expansión de ramas
tree_helpers.rs         ← helpers compartidos
tree_ui.rs              ← composición UI de la vista árbol
```

**Características del árbol:**
- Zoom + pan con herramienta mano
- Animación de reflow suave (interpolación de layout)
- Expansión/colapso de ramas (ancestros y descendientes) — toggleable
- Nodos circulares y tarjetas rectangulares (tamaño fijo al hacer zoom)
- Profundidad de pedigree configurable
- Exportación SVG / PDF / imprimir
- Menú inline de añadir nodo

**Operaciones tree en `src/gui/`:**
```
tree_expansion.rs       ← lógica de expansión de ramas
tree_interaction.rs     ← interacciones de usuario (click, drag)
tree_loading_ops.rs     ← carga async de datos del árbol
tree_viewport.rs        ← gestión del viewport (zoom/pan state)
```

---

## Fase 3 — Suite de ADN (completada, branch: `radical-refactor`)

**Estado:** 12 pestañas implementadas y compilando. 103 tests pasando.

### Estructura de archivos ADN

**Algoritmos en `src/dna/`:**
```
mod.rs                  ← exports públicos
analysis.rs             ← DnaMatchItem, DnaSnpRow (con anotaciones Ensembl), queries
clustering.rs           ← IBD clustering (Leeds Method, Union-Find) + 4 tests
kinship.rs              ← triangulación de segmentos + predicción de relación
parser.rs               ← parsers CSV/TSV para distintos formatos DNA
relationship_calc.rs    ← Shared cM Project v4.0 data + cálculo probabilístico + 5 tests
roh.rs                  ← detección de ROH (Runs of Homozygosity) + 5 tests
```

**Descarga en `src/sync/snp_download.rs`:**
- `fetch_ensembl_batch()` + `download_snp_annotations()`
- Ensembl REST API, 200 RSIDs/batch, 400ms delay entre requests

**Vistas en `src/gui/views/` (11 archivos):**
```
dna.rs              ← render principal + header + picker de persona + tabs
dna_tabs.rs         ← tabs 1-5: ethnicity, matches, painter, haplogroups, traits
dna_summary.rs      ← tab 0: summary dashboard con flags de disponibilidad
dna_matches.rs      ← tab 2: lista de matches DNA (top 100)
dna_painter.rs      ← tab 3: chromosome painter SVG
dna_markers.rs      ← tab 6: SNP encyclopedia + ideograma cromosómico + ROH overlay
dna_trait_db.rs     ← tab 7: base de datos de rasgos (CRUD)
dna_kinship.rs      ← tab 8: análisis de parentesco + triangulación
dna_chr_browser.rs  ← tab 9: chromosome browser (vista de segmentos por cromosoma)
dna_clustering.rs   ← tab 10: cluster analysis IBD (Leeds Method)
dna_calc.rs         ← tab 11: calculadora de relaciones (Shared cM Project v4.0)
```

**Operaciones en `src/gui/`:**
```
dna_ops.rs          ← importación DNA, carga para persona
book_dna_ops.rs     ← ROH detection, SNP stats, descarga anotaciones Ensembl
```

### Pestañas DNA — detalle por tab

| Tab | Nombre | Archivo | Descripción |
|-----|--------|---------|-------------|
| 0 | Summary | `dna_summary.rs` | Flags de disponibilidad de datos por persona |
| 1 | Ethnicity | `dna_tabs.rs` | Barras de composición étnica por región |
| 2 | Matches | `dna_matches.rs` | Lista de matches DNA (top 100) |
| 3 | Painter | `dna_painter.rs` | Chromosome painter SVG |
| 4 | Haplogroups | `dna_tabs.rs` | Haplogrupos paternos/maternos |
| 5 | Traits | `dna_tabs.rs` | Rasgos genéticos predichos |
| 6 | Marcadores | `dna_markers.rs` | SNP encyclopedia + ideograma hg38 + ROH + Ensembl annotations |
| 7 | Trait DB | `dna_trait_db.rs` | CRUD de base de datos de rasgos personalizada |
| 8 | Kinship | `dna_kinship.rs` | Análisis de parentesco + triangulación IBD |
| 9 | Chr Browser | `dna_chr_browser.rs` | Explorador de segmentos por cromosoma |
| 10 | Clusters | `dna_clustering.rs` | Clustering IBD (Leeds Method) con detalle por cluster |
| 11 | Calculadora | `dna_calc.rs` | Calculadora de relaciones por cM compartidos |

### Estado DNA (`src/gui/state/dna_state.rs`)

```rust
DnaViewState {
    // Core
    person_id, person_picker_open, person_search,
    summary, ethnicity, matches, painter, haplogroups, traits,
    tab, loaded, loading,
    // Tab 6: SNP Markers
    markers_search, snp_filter, snp_page, snp_rows, snp_total,
    snp_loading, snp_chr_counts, selected_chromosome, chr_snps,
    chr_snps_loading, selected_snp_idx,
    // Tab 7: Trait DB
    trait_db_search, trait_db_filter, trait_db_page, trait_db_rows,
    trait_db_total, trait_db_loading, trait_db_selected, trait_form_open,
    trait_form_rsid/category/name/allele/effect/confidence/source_url,
    trait_form_error, trait_import_result,
    // Tab 8: Kinship
    kinship_selected, tri_groups, tri_computed, kinship_show_tri,
    // ROH
    roh_segments, roh_summary, roh_loading, roh_loaded,
    // SNP QC Stats
    snp_genome_stats, snp_stats_loading,
    // Tab 10: Clusters
    clusters, clusters_computed, cluster_min_match_cm, cluster_min_seg_cm,
    cluster_selected, cluster_show_singletons,
    // Tab 9: Chr Browser
    browser_selected_chr,
    // Ensembl annotations download
    snp_annot_loading, snp_annot_progress, snp_annot_result,
    // Tab 11: Calculadora
    calc_cm_input,
}
```

### Schema SQL — versiones DNA

| Versión | Cambio |
|---------|--------|
| v5 | `dna_segments` (IBD segments) |
| v6-v9 | `dna_raw_snps`, `dna_matches`, `dna_ethnicity`, etc. |
| v10 | `dna_trait_entries` |
| v11 | `dna_snp_annotations` (gene, consequence, MAF, minor_allele, clinical_significance, source, fetched_at) |

### Datos de referencia embebidos

**En `dna_markers.rs` (y copiados en `dna_chr_browser.rs`, `dna_clustering.rs`):**
- `CEN[(f32, f32, f32); 23]` — posiciones centroméricas hg38 (cen_start, cen_end, chr_total) en Mbp
- `DARK_BANDS: &[(u8, f32, f32)]` — ~60 bandas heterocromáticas oscuras hg38 (chr_idx, start, end)
- `CHROMS: [&str; 23]` — nombres de cromosomas ("1"…"22", "X")
- `ACROCENTRIC: [bool; 23]` — flags de cromosomas acrocéntricos (13,14,15,21,22)

**En `dna/relationship_calc.rs`:**
- `RELATIONSHIPS: &[RelRange]` — 21 relaciones del Shared cM Project v4.0 con (min, mean, max, generations)

**En `dna/clustering.rs`:**
- `CLUSTER_COLORS: [u32; 10]` — 10 colores vibrantes para visualizar clusters

---

## Fase 4 — Dashboard Info (completada)

**Estado:** Implementado y compilando en `radical-refactor`.

**Archivo:** `src/gui/views/info.rs` (reescrito completamente)

**Qué tiene:**
1. **Fila de tarjetas estadísticas** — Personas / Relaciones / Multimedia / Sincronizaciones (con números grandes en color)
2. **Gráfico de barras: nacimientos por década** — canvas GPUI, pre-computa rectángulos fuera del closure, escala dinámica
3. **Dos columnas:**
   - Izquierda: tablas de la DB con etiquetas traducidas y conteos formateados
   - Derecha: analytics de personas (% con nacimiento, fallecimiento, vinculados a FS, año más antiguo/reciente) + stats DNA si está cargado
4. **Footer** — ruta de la base de datos

**Helper `format_count(n: usize) -> String`:** formatea `1200` → `"1.2k"`, `3_500_000` → `"3.5M"`.

---

## Arquitectura de mensajes y dispatch

**Patrón Elm:** toda acción de usuario emite un `AppMessage` → `handle_message()` en `update.rs` lo despacha.

**Archivo:** `src/gui/messages.rs` — enum `AppMessage` con ~70 variantes organizadas por sección:
- Navigation, Person/Explorer, Relationship, Person Form
- People list, Tree, Media, Backup/Data
- DNA (30+ variantes), Dedupe, Historical, Book
- Sync/FamilySearch, Connections, Status, UI/Theme/Language

---

## Convenciones técnicas GPUI clave

| Patrón | Correcto | Incorrecto |
|--------|----------|-----------|
| Canvas prepare closure | `\|_, _, _\| {}` (3 args) | `\|_, _\| {}` (2 args) |
| Canvas paint closure | `\|_b, _, window: &mut gpui::Window, _\|` | sin tipo explícito |
| Colores | `gpui::Hsla` (tokens del tema) | mezclar con `rgb()` → `Rgba` |
| Conversión Rgba→Hsla | `gpui::Hsla::from(rgb(0xRRGGBBu32))` | asignar directamente |
| Acceso a bounds | `bounds.origin.x` / `bounds.origin.y` | `bounds.size.width.0` (campo privado) |
| Overflow scroll | `.overflow_scroll()` | `.overflow_x_scroll()` (no existe) |
| Spawn async | `cx.spawn(move \|this, cx: \&mut AsyncApp\| { … })` | capturar `AsyncApp` en `background_executor` (no es Send) |
| Keyword reservada | no usar `gen` como nombre de variable | `gen` es reservada en Rust 2024 |

---

## Pruebas

```
cargo test           # 279 tests pasando, 0 fallos
```

**Tests por módulo:**
| Módulo | Tests |
|--------|-------|
| `dna::clustering` | 4 (overlapping, non-overlapping, transitive, min_cm_filter) |
| `dna::kinship` | 3 (predict_relationship, triangulation x2) |
| `dna::roh` | 5 (hom_segment, gap_breaks, long_segment, category, het_tolerated) |
| `dna::relationship_calc` | 5 (first_cousin, parent_child, distant, sum_to_one, range_lookup) |
| `sync::snp_download` | 1 (annotation_struct_fields) |
| `gui::fs_config` | 4 (serialize con mutex — tocan env vars) |
| `db_migrations` | 3 (fresh_v11, legacy_v3→v11, idempotent) |
| DB / domain / other | ~254 |

---

## Próximas áreas sin implementar

| Área | Descripción | Prioridad |
|------|-------------|-----------|
| Merge `radical-refactor` → `main` | 39 commits, 175 archivos, 279 tests ✓, 0 warnings ✓ — listo para revisar | Alta |
| DNA Summary (tab 0) | Dashboard enriquecido con stats cross-tab | Media |
| Matches mejorado (tab 2) | Filtro, sort, detalle lateral por match | Media |
| Exportación DNA | CSV de matches/segments/clusters | Baja |
| Network graph matches | Grafo visual de quién comparte con quién | Baja |
| X-DNA analysis | Análisis específico del cromosoma X (herencia diferente) | Baja |
| Firma digital backups | Validación de integridad de .fbook | Baja |

---

## Herramientas del sistema

| Herramienta | Ruta / Estado |
|-------------|---------------|
| pandoc | `/opt/homebrew/bin/pandoc` ✓ disponible |
| py7zr | No instalado por defecto — funcionalidad deshabilitada graciosamente si no está |
| cargo | Compilar siempre desde raíz: `cargo build` en `/Users/wilfredor/src/familybook` |

---

## Mapa de archivos clave (referencia rápida)

```
src/
├── main.rs                         ← punto de entrada
├── lib.rs                          ← crate root, re-exports
├── tree_export.rs                  ← exportación SVG/PDF del árbol
├── domain/
│   ├── repositories.rs             ← traits canónicos (fuente de verdad)
│   ├── person.rs, relationship.rs  ← tipos de dominio
│   ├── dto.rs, domain_methods.rs   ← DTOs y lógica pura
│   └── text.rs, validation.rs, value_objects.rs
├── db/
│   ├── repository.rs               ← implementaciones SQLite
│   ├── migrations.rs               ← SCHEMA_VERSION + migraciones
│   ├── person_facts.rs / _v2.rs    ← almacenamiento de hechos de persona
│   ├── person_names.rs             ← queries de nombres
│   ├── relationships.rs, events.rs, sources.rs, media.rs
│   ├── external_ids.rs, external_payloads.rs
│   ├── import.rs, export.rs, export_builder.rs
│   ├── metadata.rs, status.rs, runs.rs, timeline.rs
│   ├── sync.rs, dedupe.rs
│   └── dna.rs, dna_segments.rs, dna_snp_annotations.rs, dna_traits_crud.rs
├── dna/
│   ├── analysis.rs                 ← tipos + queries DNA
│   ├── clustering.rs               ← IBD clustering (Leeds Method)
│   ├── kinship.rs                  ← triangulación + kinship
│   ├── relationship_calc.rs        ← Shared cM Project v4.0
│   ├── roh.rs                      ← ROH detection
│   └── parser.rs                   ← parsers CSV/TSV
├── sync/
│   ├── familysearch.rs             ← sync FamilySearch principal
│   ├── oauth.rs, oauth_server.rs   ← autenticación OAuth
│   ├── provider.rs, queue.rs       ← provider pattern + cola de sync
│   ├── snp_download.rs             ← descarga anotaciones Ensembl
│   ├── historical.rs               ← eventos históricos externos
│   ├── historical_wikitext.rs      ← parser de wikitext histórico
│   └── tree_import_db.rs / _helpers.rs / _persist.rs / _utils.rs
└── gui/
    ├── mod.rs                      ← GpuiRoot struct
    ├── messages.rs                 ← AppMessage (~70 variantes)
    ├── update.rs                   ← handle_message dispatcher
    ├── render.rs                   ← render raíz
    ├── actions.rs                  ← acciones de usuario
    ├── app_wiring.rs               ← inicialización y wiring de la app
    ├── keyboard.rs, input.rs, input_element.rs, focus.rs
    ├── person_ops.rs, person_edit_ops.rs, person_link_ops.rs
    ├── people_lookup_ops.rs        ← búsqueda y lookup de personas
    ├── backup_ops.rs, backup_import_ops.rs
    ├── data_loading.rs             ← carga de datos al iniciar
    ├── dedupe_ops.rs               ← operaciones de deduplicación
    ├── dna_ops.rs, book_dna_ops.rs ← operaciones DNA
    ├── historical_ops.rs, historical_edit_ops.rs
    ├── fs_auth.rs, fs_auth_events.rs, fs_config.rs, fs_settings.rs
    ├── sync_worker.rs, sync_snapshot_ops.rs
    ├── status_connection_ops.rs    ← gestión de conexiones de estado
    ├── theme_settings_ops.rs       ← cambio de tema/idioma
    ├── tree_expansion.rs, tree_interaction.rs
    ├── tree_loading_ops.rs, tree_viewport.rs
    ├── state/
    │   ├── tree_state.rs
    │   ├── explorer_state.rs
    │   ├── fs_state.rs
    │   ├── dna_state.rs
    │   ├── connection_state.rs
    │   ├── historical_state.rs
    │   ├── sync_state.rs
    │   └── snapshots.rs
    ├── i18n/
    │   ├── mod.rs                  ← struct Translations
    │   ├── en.rs, es.rs
    ├── theme/                      ← tokens de color claro/oscuro
    └── views/
        ├── tree.rs + tree_canvas.rs + tree_layout.rs + tree_types.rs
        │   tree_controls.rs + tree_node_cards.rs + tree_node_buttons.rs
        │   tree_collapse.rs + tree_helpers.rs + tree_ui.rs       (10 archivos)
        ├── explorer.rs + explorer_detail.rs + explorer_edit_form.rs
        │   explorer_header.rs + explorer_panels.rs + explorer_dialogs.rs
        │   explorer_media.rs + explorer_media_detail.rs
        │   explorer_rels.rs + explorer_rels_parents.rs + explorer_rels_children.rs
        │   explorer_rels_spouses.rs + explorer_rels_graph.rs     (13 archivos)
        ├── dna.rs + dna_summary.rs + dna_tabs.rs + dna_matches.rs
        │   dna_painter.rs + dna_markers.rs + dna_trait_db.rs
        │   dna_kinship.rs + dna_chr_browser.rs + dna_clustering.rs + dna_calc.rs
        │                                                          (11 archivos)
        ├── person_form.rs + person_form_sections.rs + person_form_extra_sections.rs
        │   person_form_logic.rs + person_form_types.rs           (5 archivos)
        ├── connections.rs + connections_hub.rs + connections_hub_helpers.rs
        │   connections_pair.rs + connections_pair_helpers.rs     (5 archivos)
        ├── settings.rs + settings_panels.rs + settings_appearance_panel.rs
        │   settings_fs_panel.rs                                  (4 archivos)
        ├── data.rs + data_io.rs + data_io_archive.rs             (3 archivos)
        ├── info.rs                 ← dashboard
        ├── historical.rs           ← eventos históricos
        ├── dedupe.rs               ← deduplicación de personas
        ├── sync.rs                 ← vista sincronización FS
        ├── book.rs                 ← vista libro familia
        └── wizard.rs               ← asistente inicial
```
