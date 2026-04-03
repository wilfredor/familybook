# FamilyBook — Contexto de Desarrollo

> Documento canónico para retomar el proyecto. Actualizado: 2026-04-03 · Branch: `radical-refactor`

---

## Visión

Aplicación nativa de genealogía familiar con árbol interactivo, análisis de ADN, sincronización FamilySearch y generación de libro de familia en PDF.

**Stack:**
| Capa | Tecnología |
|------|-----------|
| GUI nativa | GPUI (Zed editor framework) |
| Base de datos | SQLite via rusqlite |
| Async runtime | tokio |
| Tests | `cargo test` — 402 pasando, 0 fallos, 0 warnings |
| Build | `cargo build` desde `/Users/wilfredor/src/familybook` |

---

## Roadmap activo

### P1 — Alta prioridad (estabilización)

#### 1. Integración a `main`
**Por qué:** `radical-refactor` ya concentra casi toda la base activa del producto y conviene cerrar divergencia.
- Revisar diff completo y acordar estrategia de merge por bloques
- Mantener checklist de verificación post-merge (`cargo test`, flujo básico GUI, sync)

#### 2. ~~Cerrar warnings de tests~~ ✅
`TempDir::into_path()` → `keep()` en `create_person_integration_tests.rs` y `db_person_full.rs`; `unused_mut` en `dna_parser.rs`. Suite: **402 tests, 0 warnings**.

#### 3. Validar esquema único en DB real
**Por qué:** `src/db/migrations.rs` pasó a esquema completo idempotente (sin historial vN).
- Probar apertura/uso sobre DB existente y DB nueva
- Confirmar que `run_migrations()` no rompe datos ni índices

### P2 — Prioridad media (producto)

#### 4. DNA Summary enriquecido
**Por qué:** la tab `Resumen` debería condensar métricas clave cross-tab.
- KPIs de segments, matches, ROH, anotaciones y cobertura de datos
- Atajos directos a tabs con datos faltantes

#### 5. Matches mejorado
**Por qué:** `dna_matches.rs` ya lista y pagina, pero falta más profundidad de análisis por match.
- Panel lateral fijo con detalle de match seleccionado
- Orden/filtros adicionales (lado ancestral, mayor segmento, inferencia de relación)

#### 6. Vista de relación entre dos personas (Conexiones)
**Por qué:** `connections.rs` existe pero el cálculo de camino más corto entre dos personas podría mejorar con visualización en el árbol.
- Resaltar el path en el árbol cuando hay una conexión activa
- Mostrar relación calculada ("primo segundo por línea materna")

#### 7. Estadísticas de ADN comparativas
**Por qué:** Comparar etnias o cM compartidos entre dos personas cargadas sería útil para identificar patrones.
- Panel de comparación en Tab 2 Matches: seleccionar match → ver su perfil de etnicidad junto al tuyo
- Requiere importar datos del match y enriquecer `dna_matches.rs`

### P3 — Baja prioridad (mejoras opcionales)

#### 8. Análisis X-DNA
- El cromosoma X tiene herencia no-Mendeliana (los hombres solo lo heredan de la madre)
- Añadir lógica de path X-DNA en `src/dna/kinship.rs`
- Overlay X-DNA en Tab 4 Cromosomas

#### 9. Network graph de matches
- Grafo visual de quién comparte ADN con quién (D3-style con GPUI canvas)
- Basado en datos de `dna_matches` ya cargados
- Posible sub-tab en Tab 6 Análisis

#### 10. Firma digital de backups
- Hash SHA-256 del .fbook al exportar, verificación al importar
- Añadir en `src/gui/backup_ops.rs`

#### 11. Recordatorios y auto-backup
- Notificación en la app si no se ha hecho backup en N días
- Basado en `src/db/runs.rs` (ya trackea operaciones)

---

## Arquitectura de capas

```
src/domain/repositories.rs       ← traits canónicos (fuente de verdad única)
src/db/repository.rs             ← implementaciones Sqlite*Repository
src/db/snp_library.rs            ← query_snp_library() JOIN dna_traits+dna_snp_annotations
src/db/dna_export.rs             ← export_all() → CSV matches/segments/clusters
src/sync/snp_download.rs         ← descarga anotaciones Ensembl REST API
src/sync/snpedia_download.rs     ← descarga resúmenes SNPedia (MediaWiki API, 1 req/s)
src/gui/state/                   ← TreeState, ExplorerState, FsState, DnaViewState,
                                    ConnectionState, HistoricalState, SyncState, Snapshots
src/gui/messages.rs              ← AppMessage enum (~150 variantes)
src/gui/update.rs                ← handle_message dispatcher (Elm-like)
src/dna/                         ← algoritmos: clustering, kinship, roh, relationship_calc
src/tree_export.rs               ← exportación SVG/PDF del árbol
```

### Estado DNA (`src/gui/state/dna_state.rs`)

```rust
DnaViewState {
    // Core
    person_id, person_picker_open, person_search,
    import_menu_open, import_picker_open, import_pending_type,
    export_menu_open, export_result, export_loading,
    summary, ethnicity, matches, painter, haplogroups, traits,
    tab, loaded, loading, calc_cm_input,
    // Sub-structs
    matches_ui: MatchesUiState,       // Tab 2
    chr_ui:     ChromosomesUiState,   // Tab 4
    trait_ui:   TraitDbUiState,       // Tab 5
    analysis_ui: AnalysisUiState,     // Tab 6
    snp_lib_ui: SnpLibUiState,        // Tab 8
    haplo_ui:   HaplogroupUiState,    // Tab 1
}
// Acceso: self.dna.matches_ui.view_mode, self.dna.chr_ui.rows, etc.
```

### Schema SQL

`src/db/migrations.rs` usa **esquema completo idempotente** (`SCHEMA_SQL`) y no mantiene migraciones versionadas vN.

**Tablas clave actuales:**
- Core: `persons`, `relationships`, `media_items`, `person_facts`, `person_names`
- Sync: `sync_runs`, `person_sync_state`, `sync_queue`
- DNA: `dna_segments`, `dna_raw_snps`, `dna_matches`, `dna_ethnicity`, `dna_snp_annotations`, `dna_traits`
- Haplogroups: `haplogroup_db`, `haplogroup_scores`
- Structured data: `person_facts_v2`, `relationship_facts`, `person_external_ids`

---

## Convenciones GPUI críticas

| Patrón | Correcto | Incorrecto |
|--------|----------|-----------|
| Canvas prepare | `\|_, _, _\| {}` (3 args) | `\|_, _\| {}` |
| Canvas paint | `\|_b, _, window: &mut gpui::Window, _\|` | sin tipo explícito |
| Colores | tokens del tema (`Hsla`) | `rgb()` directo |
| Rgba → Hsla | `gpui::Hsla::from(rgb(0xRRGGBBu32))` | asignar directo |
| Acceso bounds | `bounds.origin.x` | `bounds.size.width.0` (privado) |
| Scroll | `.overflow_hidden()` | `.overflow_x_scroll()` (no existe) |
| Spawn async | `cx.spawn(move \|this, cx: &mut AsyncApp\| …)` | sin `move` |
| Keyword reservada | usar `g` o `generations` | `gen` (reservada en Rust 2024) |
| Interactividad | siempre `.id(...)` antes de `.on_click(...)` | sin `.id()` |
| Pre-computar | dimensiones y colores fuera del closure de paint | capturar `&self` |

---

## Datos de referencia embebidos

**`dna_markers.rs` / `dna_chr_browser.rs` / `dna_clustering.rs`:**
- `CEN[(f32, f32, f32); 23]` — centromeros hg38 (Mbp)
- `DARK_BANDS: &[(u8, f32, f32)]` — ~60 bandas heterocromáticas hg38
- `CHROMS: [&str; 23]` — nombres de cromosomas
- `ACROCENTRIC: [bool; 23]` — flags acrocéntricos

**`dna/relationship_calc.rs`:**
- `RELATIONSHIPS: &[RelRange]` — 21 relaciones Shared cM Project v4.0

**`dna/clustering.rs`:**
- `CLUSTER_COLORS: [u32; 10]` — colores para clusters IBD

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
│   ├── person_facts.rs/_v2.rs   ← hechos de persona
│   ├── relationships.rs, events.rs, sources.rs, media.rs
│   ├── timeline.rs              ← get_person_timeline() (backend listo, sin GUI)
│   ├── dedupe.rs, export.rs, export_builder.rs, import.rs
│   └── dna.rs, dna_segments.rs, dna_snp_annotations.rs, dna_traits_crud.rs,
│       snp_library.rs, haplogroup_db.rs, dna_export.rs
├── dna/
│   ├── analysis.rs              ← tipos + queries
│   ├── clustering.rs            ← IBD Leeds Method
│   ├── kinship.rs               ← triangulación
│   ├── relationship_calc.rs     ← Shared cM Project v4.0
│   ├── roh.rs                   ← ROH detection
│   ├── haplogroup.rs            ← motor snipsa (yfind2/mtfind)
│   └── parser.rs                ← parsers CSV/TSV multi-formato
├── sync/
│   ├── familysearch.rs          ← sync principal FS
│   ├── oauth.rs, oauth_server.rs
│   ├── snp_download.rs          ← Ensembl REST API
│   └── snpedia_download.rs      ← SNPedia MediaWiki API
└── gui/
    ├── messages.rs              ← AppMessage (~150 variantes)
    ├── update.rs                ← handle_message dispatcher
    ├── dna_ops.rs               ← import DNA: import_dna_provider_for, import_dna_segments_for,
    │                               run_pending_dna_import, refresh_dna_after_import
    ├── book_dna_ops.rs          ← ROH, SNP stats, descarga Ensembl, carga SNP library
    ├── state/
    │   ├── dna_state.rs         ← DnaViewState (15 top-level + 6 sub-structs)
    │   └── tree_state.rs, explorer_state.rs, fs_state.rs, connection_state.rs, ...
    ├── i18n/ en.rs, es.rs
    ├── theme/
    └── views/
        ├── tree*.rs             (10 archivos)
        ├── explorer*.rs         (13 archivos)
        ├── dna*.rs              (16 archivos)
        ├── person_form*.rs      (5 archivos)
        ├── connections*.rs      (5 archivos)
        ├── settings*.rs         (4 archivos)
        ├── data*.rs             (3 archivos)
        ├── info.rs              ← dashboard estadísticas
        ├── historical.rs        ← eventos históricos + Wikipedia sync
        ├── dedupe.rs            ← deduplicación de personas
        ├── sync.rs              ← FamilySearch sync view
        ├── book.rs              ← libro de familia (markdown → PDF)
        └── wizard.rs            ← asistente inicial
```

---

## Herramientas del sistema

| Herramienta | Estado |
|-------------|--------|
| pandoc | `/opt/homebrew/bin/pandoc` ✓ |
| py7zr | No instalado — deshabilitado graciosamente |
| cargo | Siempre desde raíz: `cargo build` |

---

## Estado actual (working tree)

- Branch: `radical-refactor` (`HEAD` actual: `0dd8d4d`)
- Estado local: `41` modificados, `9` borrados, `14` nuevos
- Migraciones SQL versionadas `migrations/V1..V9` eliminadas del árbol local
- Nuevos módulos visibles: `src/db/dna_export.rs`, `src/db/snp_library.rs`, `src/db/haplogroup_db.rs`, `src/sync/snpedia_download.rs`, vistas DNA reorganizadas (`dna_analysis.rs`, `dna_chromosomes.rs`, `dna_origins.rs`, `dna_network_graph.rs`, `dna_snp_library.rs`)

### Validaciones rápidas recientes

- `cargo test -- --list 2>/dev/null | grep -E ': test$' | wc -l` → `402`
- Suite compila y lista tests correctamente
- Warnings detectados en tests (no bloqueantes):
  - uso de `TempDir::into_path` deprecado en `tests/create_person_integration_tests.rs` y `tests/db_person_full.rs`
  - `unused_mut` en `tests/dna_parser.rs`

---

## Runbook rápido

```bash
cd /Users/wilfredor/src/familybook
cargo build
cargo test
```

Comandos útiles de inspección:

```bash
git status --short
find src -maxdepth 3 -type f | sort
```

---

## Próxima sesión sugerida

1. ~~Resolver warnings de tests~~ ✅ — 402 tests, 0 warnings.
2. i18n completa ✅ — ~430 strings, menú nativo dinámico (ES↔EN en tiempo real).
3. Validar flujo manual mínimo GUI: abrir app, cargar persona, navegar Tree/Explorer/DNA.
4. Definir estrategia de merge `radical-refactor` → `main` con checklist reproducible.
