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
- **Schema:** `SCHEMA_VERSION=16` + tablas idempotentes v17 (`dna_conflicts`) + v18 (`mrca_hypotheses`)
- **Fases DNA/core:** 0–13 ✅ completadas; 14–15 ⬜ pendientes
- **Flujo .fbook:** WS0–WS10 ✅ cerrados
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
| Spawn async | `cx.spawn(move \|this, cx: &mut AsyncApp\| …)` | sin `move` |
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

## Plan de desarrollo — Fases DNA/Core

### Completadas ✅ (Fases 0–13)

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
| 12 | Exportación GEDCOM — `gedcom/exporter.rs`; INDI/FAM/HEAD/TRLR UTF-8; botón en `data_io.rs` |
| 13 | Comparador de Kits — `dna_compare.rs`, `compare_ops.rs`, `CompareUiState`; Tab 10 (hasta 6 kits) |

### Pendientes ⬜ (Fases 14–15)

#### Fase 14 — Cronología de Evidencia por Caso
- Schema `case_events` — `id, case_id FK, event_type TEXT, payload JSON, created_at TEXT`
- `src/db/case_events.rs` — `append_case_event()`, `get_case_events(case_id)`
- Sub-panel "Historial" en detalle de caso; eventos en conflictos, hipótesis y cases ops
- **Criterio:** Cambiar estado de conflicto o validar hipótesis genera evento en historial. Build limpio.

#### Fase 15 — Panel de Estadísticas Avanzado
- `info.rs` — 3 secciones colapsables: Distribución geográfica (top-10 lugares), Longevidad (histograma décadas), Apellidos (top-15)
- `src/db/status.rs` — `get_place_distribution()`, `get_lifespan_histogram()`, `get_surname_counts()`
- **Criterio:** Panel Info muestra las 3 secciones con datos reales. Build limpio.

---

## Plan .fbook — Flujo de Proyecto

### Modelo conceptual

- `.fbook` = artefacto canónico del proyecto
- `db_path` + `assets_path` = working mirror local
- Abrir = importar `.fbook` al mirror; Guardar = exportar mirror al `.fbook`
- `current_fbook_path` = destino canónico del save (no ruta hipotética)
- `ExportFbook` ≡ `Save As`

### Work Streams completados ✅ (WS0–WS10)

| WS | Descripción |
|----|-------------|
| WS0 | Baseline — `OpenFbook`, `SaveProject`, `ExportFbook`, `recent_files` |
| WS1 | Helpers ciclo de vida — `create_empty_project_at_path`, `create_project_from_gedcom/backup/familysearch` |
| WS2 | Wizard rediseñado — botones directos, recientes inline, CTA "Continuar último proyecto" |
| WS3 | Menú nativo — `MenuNewEmptyProject/FromGedcom/FromBackup/FromFamilySearch`; `ExportFbook = Save As` |
| WS4 | Tab Data limpio — eliminada `render_import_section`; panel "Proyecto actual" con estado Saved/Unsaved |
| WS5 | FamilySearch integrado — `start_familysearch_import_from_startup()` crea `.fbook` desde el inicio |
| WS6 | Dirty tracking — `project_dirty`; badge `Unsaved`; confirmación en close/open/new/quit |
| WS7 | Recovery — `project_recovery.rs` con `StartupRecoveryOffer`; CTA de restaurar o descartar al iniciar |
| WS8 | Manifest enriquecido — `project_uuid`, `project_title`, `last_saved_at`, `source_kind` en `fbook/export.rs` |
| WS9 | Save state visible — `ProjectSaveState` (Idle/Saving/Failed); status bar con badges; timestamps |
| WS10 | Reopen last project — `reopen_last_project: bool` en GpuiRoot; cargado desde DB metadata al startup |

### Restricciones de implementación

1. No depender de menús efímeros en wizard (`wizard_import_menu_open` cierra en `on_any_mouse_down`)
2. No agregar a recientes una ruta antes de escribir el archivo en disco
3. `close_and_new_project()` hace backup preventivo — reutilizar esa lógica en flujos destructivos
4. `current_fbook_path` solo se setea cuando el flujo va a escribir inmediatamente
5. Guardar `.fbook` debe ser atómico: `tmp → validate → rename`
6. `manifest.json` permite previews ligeros de recientes sin importar el proyecto completo
7. Primero unificar comportamiento, luego limpiar nombres (`OpenFbook` vs `ImportFbook`)

---

## Plan Settings — Migración a estilo Zed

### Objetivo

La pantalla `Configuración` (antes `Ajustes`) debe adoptar la estructura de Zed:
- navegación lateral por categorías
- contenido principal con filas compactas de ajustes
- secciones con headers discretos y divisores
- sin tarjetas pesadas apiladas

### Arquitectura de información

| Categoría | Contenido |
|-----------|-----------|
| General | preferencias de inicio, ruta DB, estado del proyecto |
| Árbol | persona raíz, profundidad de pedigree |
| Apariencia | tema, idioma |
| FamilySearch | estado de conexión, OAuth, acciones conectar/auth/guardar |
| Acciones | recargar personas, abrir base en Finder, ir al árbol |

### Fases completadas ✅ (0–3)

| Fase | Descripción |
|------|-------------|
| 0 | Renombre a `Configuración`; strings i18n homogéneos; sin copy hardcoded inglés |
| 1 | Esqueleto Zed-like: `flex_row` sidebar izquierda + contenido derecho; navegación lateral funcional |
| 2 | Settings rows — `render_settings_row`, `render_settings_section_header` en `settings.rs`; paneles normalizados |
| 3 | Search funcional (`settings_search_query`, `settings_section_has_results`); categorías filtradas; polish |

### Pendiente ⬜

#### Fase 4 — Extras de paridad con Zed _(opcional)_
- Navegación por teclado entre sidebar y contenido, deep links internos, subpágina OAuth avanzada

### Regla de implementación

Primero refactor de layout → luego refinamiento visual → sin tocar semántica de handlers.

### Definición de "similar a Zed" para este repo

La pantalla cumple el objetivo si:
1. Tiene navegación lateral por categorías
2. El contenido principal usa filas compactas de ajustes
3. Las secciones se separan con headers discretos y divisores
4. La jerarquía visual está dominada por estructura, no por tarjetas
5. Los controles comparten un lenguaje visual común
6. El nombre visible es `Configuración`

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
    ├── settings_window.rs       ← dismiss_settings_popovers, on_settings_key_down
    ├── recent_files.rs          ← recientes con preview desde manifest.json (mtime/tamaño)
    ├── state/
    │   ├── dna_state.rs         ← DnaViewState (15 top-level + 9 sub-structs)
    │   └── tree_state.rs, explorer_state.rs, fs_state.rs, ...
    ├── i18n/ en.rs, es.rs
    ├── theme/
    └── views/
        ├── tree*.rs             (12 archivos) — Standard, Fan, Symbols, Landscape
        ├── explorer*.rs         (13 archivos)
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
