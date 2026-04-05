# FamilyBook — Contexto de Desarrollo

> Documento canónico para retomar el proyecto. Actualizado: 2026-04-05 · Branch: `main`
> Absorbe: AGENTS_PLAN.md · FBOOK_PROJECT_FLOW_PLAN.md · CONFIGURACION_ZED_CONTEXT.md

---

## Visión

Aplicación nativa de genealogía familiar con árbol interactivo, análisis de ADN, sincronización FamilySearch y generación de libro de familia en PDF.

**Stack:**
| Capa | Tecnología |
|------|-----------|
| GUI nativa | GPUI (Zed editor framework) |
| Base de datos | SQLite via rusqlite |
| Async runtime | tokio |
| Tests | `cargo test` — 418+ pasando, 0 fallos, 0 warnings |
| Build | `cargo build` desde `/Users/wilfredor/src/familybook` |

---

## Estado actual

- **Branch:** `main` — 0 errores, 0 warnings
- **Schema:** `SCHEMA_VERSION=20` (v17=`dna_conflicts`, v18=`mrca_hypotheses`+`case_events`, v19=`person_notes` columns, v20=`person_sources` columns + `source_fact_links` + `source_library`)
- **Fases completadas:** 0–20 ✅
- **Flujo .fbook:** WS0–WS10 ✅
- **Settings Zed-style:** Fase 0–3 ✅; Fase 4 ⬜ opcional

---

## Arquitectura de capas

```
src/domain/repositories.rs       ← traits canónicos (fuente de verdad única)
src/db/repository.rs             ← implementaciones Sqlite*Repository
src/db/cases.rs                  ← CRUD research_cases + case_matches
src/db/snp_library.rs            ← query_snp_library() JOIN dna_traits+dna_snp_annotations
src/db/dna_export.rs             ← export_all() → CSV matches/segments/clusters
src/sync/snp_download.rs         ← descarga anotaciones Ensembl REST API
src/sync/snpedia_download.rs     ← descarga resúmenes SNPedia (MediaWiki API, 1 req/s)
src/gui/state/                   ← TreeState, ExplorerState, FsState, DnaViewState (9 sub-structs),
                                    ConnectionState, HistoricalState, SyncState, Snapshots
src/gui/messages.rs              ← AppMessage enum (~150+ variantes)
src/gui/update.rs                ← handle_message dispatcher (Elm-like)
src/dna/                         ← clustering, kinship, roh, relationship_calc, tree_linker,
                                    match_scorer, conflict_detector, mrca, haplogroup
src/tree_export.rs               ← exportación SVG/PDF del árbol
```

---

## Estado DNA (`src/gui/state/dna_state.rs`)

```rust
DnaViewState {
    // Core (15 top-level)
    person_id, person_picker_open, person_search,
    import_menu_open, import_picker_open, import_pending_type,
    export_menu_open, export_result, export_loading,
    summary, ethnicity, matches, painter, haplogroups, traits,
    tab, loaded, loading, calc_cm_input,
    // Sub-structs (9 total)
    matches_ui:    MatchesUiState,       // Tab 2 — view_mode, selected, filter, sort, x_dna_filter
    chr_ui:        ChromosomesUiState,   // Tab 4 — toggle Ideograma|Tabla SNPs|X-ADN
    trait_ui:      TraitDbUiState,       // Tab 5 — rasgos / SNP traits
    analysis_ui:   AnalysisUiState,      // Tab 6 — sub_tab, roh_*, kinship_*
    snp_lib_ui:    SnpLibUiState,        // Tab 8 — SNP library global
    haplo_ui:      HaplogroupUiState,    // Tab 1 — haplogrupos
    cases_ui:      CasesUiState,         // Tab 9 — research cases
    conflicts_ui:  ConflictsUiState,     // Tab 6 sub-tab 4 — conflictos árbol-ADN
    hypotheses_ui: HypothesesUiState,    // Tab 6 sub-tab 5 — hipótesis MRCA
}
// Tab 6 sub-tabs: 0=Parentesco, 1=Clusters, 2=ROH, 3=Grafo, 4=Conflictos, 5=Hipótesis
```

---

## Tabs DNA (11 tabs, índices 0–10)

| Idx | Nombre | Archivo | Notas |
|-----|--------|---------|-------|
| 0 | Resumen | `dna_summary.rs` | stat cards + fila accesos rápidos |
| 1 | Orígenes | `dna_origins.rs` | split: Etnicidad + Haplogrupos |
| 2 | Matches | `dna_matches.rs` | toggle Tabla\|Pintor + filtro "Solo X-DNA" |
| 3 | Pintor | `dna_painter.rs` | pintado cromosómico por rama |
| 4 | Cromosomas | `dna_chromosomes.rs` | toggle Ideograma\|Tabla SNPs\|X-ADN |
| 5 | Rasgos | `dna_trait_db.rs` | base de datos SNP traits |
| 6 | Análisis | `dna_analysis.rs` | 6 sub-tabs: Parentesco\|Clusters\|ROH\|Grafo\|Conflictos\|Hipótesis |
| 7 | Calc | `dna_calc.rs` | calculadora cM manual |
| 8 | Biblioteca SNP | `dna_snp_library.rs` | sin persona requerida |
| 9 | Casos | `dna_cases.rs` | gestor de investigación por casos |
| 10 | Comparar | `dna_compare.rs` | comparador multi-kit (hasta 6), segmentos superpuestos |

---

## Schema SQL

`src/db/migrations.rs` usa **esquema completo idempotente** (`SCHEMA_SQL`) — no hay migraciones versionadas.

**Tablas actuales:**
- Core: `persons`, `relationships`, `media_items`, `person_facts`, `person_names`
- Sync: `sync_runs`, `person_sync_state`, `sync_queue`
- DNA base: `dna_segments`, `dna_raw_snps`, `dna_matches`, `dna_ethnicity`, `dna_snp_annotations`, `dna_traits`
- DNA links/clusters: `dna_match_links`, `dna_clusters`
- Haplogroups: `haplogroup_db`, `haplogroup_scores`
- Structured data: `person_facts_v2`, `relationship_facts`, `person_external_ids`
- Investigación ADN (v16): `research_cases`, `case_matches`
- Conflictos (v17): `dna_conflicts`
- Hipótesis MRCA (v18): `mrca_hypotheses` (UNIQUE case_id + candidate_person_id)
- Notas (v19): `person_notes` con columnas `note_type`, `is_private`, `sort_order`
- Fuentes (v20): `person_sources` con campos ricos + `source_fact_links` + `source_library`

---

## Convenciones GPUI críticas

| Patrón | Correcto | Incorrecto |
|--------|----------|-----------|
| Canvas prepare | `\|_, _, _\| {}` (3 args) | `\|_, _\| {}` |
| Canvas paint | `\|_b, _, window: &mut gpui::Window, _\|` | sin tipo explícito |
| Colores | tokens del tema (`Hsla`) | `rgb()` directo |
| Rgba → Hsla | `gpui::Hsla::from(rgb(0xRRGGBBu32))` | asignar directo |
| Scroll | `.id(...)` antes de `.overflow_scroll()` | sin `.id()` |
| Interactividad | `.id(...)` antes de `.on_click(...)` | sin `.id()` |
| Spawn async | `cx.spawn(move \|this: WeakEntity<Self>, cx: &mut AsyncApp\| …)` | sin `move` |
| Keyword reservada | usar `depth` o `generations` | `gen` (reservada Rust 2024) |
| `ElementId` tuple | segundo elemento `usize` | `String` |
| Overlay | `div().absolute().inset_0().flex().justify_center()` | modificar `active_view` |
| Combobox float | `.relative()` en wrapper + `.absolute().top(px(N))` en dropdown | sin `.relative()` |

### Patrón async canónico

```rust
cx.spawn(move |this: WeakEntity<Self>, cx: &mut AsyncApp| async move {
    // trabajo async
    this.update(cx, |root, cx| {
        root.handle_message(AppMessage::XxxLoaded(result), cx);
    }).ok();
}).detach();
```

### Convenciones de código

- **i18n:** strings en `es.rs` y `en.rs`; campo en struct `Translations` en `i18n/mod.rs`; acceso: `let t = i18n::t(self.lang); t.mi_clave`
- **Mensajes:** variante en `AppMessage` → handler en `handle_message` → despachar con `cx.listener(...)`
- **Schema:** `CREATE TABLE IF NOT EXISTS` en sección idempotente de `migrations.rs`; también en `SCHEMA_SQL`; no incrementar `SCHEMA_VERSION` salvo migración destructiva

---

## Fases completadas ✅ (0–20)

| Fase | Descripción |
|------|-------------|
| 0 | Prototipo Python — Backend HTTP, UI web, SQLite schema v1→v5 |
| 1 | Reorganización Estado DNA — `DnaViewState` plano → 9 sub-structs tipados |
| 2 | Fusión Tabs DNA — 12 tabs → 10 tabs; Import dropdown; Export CSV |
| 3 | Gestor de Casos — `research_cases`, `case_matches` (schema v16); Tab 9 |
| 4 | Vinculador Match-Árbol — `tree_linker.rs` (top-3 por cM+cluster+apellidos) + `match_scorer.rs` |
| 5 | Detector Conflictos — `conflict_detector.rs` (3 reglas); `dna_conflicts` (v17); badge `(N)` |
| 6 | Motor Hipótesis MRCA — `mrca.rs` (BFS 5 gen, score 0-100); `mrca_hypotheses` (v18) |
| 7 | Settings Zed-style + Fix Navegación — sidebar `SettingsSection`, barra búsqueda, filas descriptivas |
| 8 | Árbol Landscape + Layout — `tree_landscape.rs`; 4 modos: Standard, Fan, Symbols, Landscape |
| 9 | Análisis X-DNA — `analyze_x_dna()`, `XDnaTesterMode`; Tab 4 modo X-ADN; filtro Tab 2 |
| 10 | Firma SHA-256 Backups — `.fbook.sha256` sidecar; banner amber si > 7 días sin backup |
| 11 | Settings Popover + Comboboxes — `settings_open: bool`; overlay backdrop 900×640; Escape cierra |
| 12 | Exportación GEDCOM — `gedcom/exporter.rs`; INDI/FAM/HEAD/TRLR UTF-8 |
| 13 | Comparador de Kits — `dna_compare.rs`, `compare_ops.rs`; Tab 10 (hasta 6 kits) |
| 14 | Cronología de Evidencia por Caso — `case_events.rs`; sub-panel Historial en detalle de caso |
| 15 | Panel de Estadísticas Avanzado — `info.rs` 3 secciones; `get_extended_stats()` con distribuciones |
| 16 | Notas CRUD — `NoteEditorState`; modal editor; notas con tipo badge + acciones ✎/🗑 |
| 17 | Referencias/Citaciones — `SourceEditorState`; formulario rico; `source_library` global; vinculación a hechos |
| 18 | Árbol de Descendientes — `TreeLayoutMode::Descendants`; BFS; layout hojas→padres centrados |
| 19 | Family Group Sheet — exporta ficha familiar HTML; botón "Sheet" en cabecera del explorador |
| 20 | Hermanos en ficha de persona — `person_siblings` en snapshot + `ExplorerState`; `render_rels_siblings_section` entre Padres y Cónyuge |

---

## Mejoras UX completadas ✅

- Notificaciones silenciosas al abrir proyecto; badge "Unsaved" dot sin border
- Fan tree: `root_height_cap` + `overflow_hidden`; pan preservado al expandir generación
- Eliminada sección "Relationships" de ficha de persona
- Eventos históricos con i18n; purga automática al cambiar idioma; range slider doble thumb
- Ajustes FamilySearch limpiados ("Connect", "Sincronizar" condicional, sin "Save settings")
- Navegación por teclado entre nodos (flechas + Enter)
- Highlight de nodos desde búsqueda global
- Undo/Redo real (stack 50, Cmd+Z/Cmd+Y)
- Batch edit — checkboxes + set birth/death place + mark deceased
- Panel de atajos de teclado (overlay `?`, 6 secciones)
- Map view — proyección equirectangular, geocodificación estática ~100 lugares, pins nacimiento/fallecimiento
- Media gallery: import local, empty state CTA, botón "✕ Remove" en items locales
- Edición rápida de lugar de nacimiento/muerte desde panel de hechos (personas locales)
- Familiares directos en ficha: padres, hermanos, cónyuge(s), hijos con mini-grafo

---

## Pendiente ⬜

- **Settings Fase 4** _(opcional)_: navegación teclado sidebar, deep links, subpágina OAuth avanzada

---

## Datos de referencia embebidos

- `dna_markers.rs`: `CEN[(f32,f32,f32); 23]`, `DARK_BANDS`, `CHROMS`, `ACROCENTRIC` — hg38
- `dna/relationship_calc.rs`: `RELATIONSHIPS: &[RelRange]` — 21 relaciones Shared cM Project v4.0
- `dna/clustering.rs`: `CLUSTER_COLORS: [u32; 10]`

---

## Mapa de archivos clave

```
src/
├── main.rs, lib.rs
├── tree_export.rs               ← SVG/PDF árbol
├── domain/
│   ├── repositories.rs          ← traits canónicos
│   └── person.rs, relationship.rs, dto.rs, domain_methods.rs, validation.rs
├── db/
│   ├── repository.rs            ← implementaciones SQLite
│   ├── migrations.rs            ← schema completo (CREATE TABLE IF NOT EXISTS)
│   ├── cases.rs                 ← CRUD research_cases + case_matches
│   ├── timeline.rs              ← get_person_timeline()
│   └── dna.rs, dna_segments.rs, dna_snp_annotations.rs, dna_traits_crud.rs,
│       snp_library.rs, haplogroup_db.rs, dna_export.rs
├── dna/
│   ├── kinship.rs               ← triangulación IBD + analyze_x_dna() + XDnaTesterMode
│   ├── relationship_calc.rs     ← Shared cM Project v4.0
│   ├── clustering.rs            ← IBD Leeds Method
│   ├── roh.rs                   ← ROH detection
│   ├── haplogroup.rs            ← motor snipsa (yfind2/mtfind)
│   ├── parser.rs                ← parsers CSV/TSV multi-formato
│   ├── tree_linker.rs           ← vinculador match→árbol (top-3 candidatos)
│   ├── match_scorer.rs          ← priorizador matches por objetivo de caso
│   ├── conflict_detector.rs     ← 3 reglas: cM, linked, cluster
│   └── mrca.rs                  ← BFS 5 gen, score 0-100, evidencia For/Against/Missing
├── sync/
│   ├── familysearch.rs, oauth.rs, oauth_server.rs
│   ├── snp_download.rs          ← Ensembl REST API
│   └── snpedia_download.rs      ← SNPedia MediaWiki API
└── gui/
    ├── messages.rs              ← AppMessage (~150+ variantes)
    ├── update.rs                ← handle_message dispatcher
    ├── backup_ops.rs            ← write/verify SHA-256 sidecar + Sha256Verify enum
    ├── backup_import_ops.rs     ← OpenFbook, NewProject, helpers ciclo de vida
    ├── dna_ops.rs               ← import DNA (DNA_ERA_START=2000)
    ├── cases_ops.rs, priority_ops.rs, conflict_ops.rs, hypotheses_ops.rs
    ├── media_ops.rs             ← import_local_media_file, delete_local_media_item
    ├── settings_window.rs       ← dismiss_settings_popovers, on_settings_key_down
    ├── recent_files.rs          ← recientes con preview desde manifest.json
    ├── state/
    │   ├── dna_state.rs         ← DnaViewState (15 top-level + 9 sub-structs)
    │   └── tree_state.rs, explorer_state.rs, fs_state.rs, ...
    ├── i18n/ en.rs, es.rs
    ├── theme/
    └── views/
        ├── tree*.rs             (12 archivos) — Standard, Fan, Symbols, Landscape, Descendants
        ├── explorer*.rs         (14 archivos) — incl. explorer_rels_siblings.rs
        ├── dna*.rs              (19 archivos)
        ├── person_form*.rs      (5 archivos)
        ├── connections*.rs      (5 archivos)
        ├── settings*.rs         (4 archivos) — overlay popover, sidebar Zed-style
        ├── data*.rs             (3 archivos) — banner recordatorio backup
        ├── info.rs, historical.rs, dedupe.rs, sync.rs, book.rs, wizard.rs
        └── global_search.rs
```

---

## Herramientas y Runbook

| Herramienta | Estado |
|-------------|--------|
| pandoc | `/opt/homebrew/bin/pandoc` ✓ |
| py7zr | No instalado — deshabilitado graciosamente |
| cargo | Siempre desde raíz: `cargo build` |

```bash
cd /Users/wilfredor/src/familybook
cargo build          # verificar que compila
cargo test           # solo si se solicita explícitamente
```
