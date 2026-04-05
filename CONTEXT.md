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
- **Fases completadas:** 0–28 ✅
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

## Fases completadas ✅ (0–31)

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
| 21 | Hover-reveal en familiares + popover confirmación desvinculación — `hovered_relative`; overlay `.absolute().inset_0()` |
| 22 | Media BLOB — `media_blobs` table + `portrait_blob_id`; import BLOB; profile badge; hover-reveal delete; promote to source |
| 23 | Timeline histórico colapsable — `expanded_historical_events: HashSet<String>`; toggle ▶/▼ por evento histórico |
| 24 | Base de datos de Lugares — `places` table pre-poblada VE/ES; autocomplete `PlacesSearch*`; `places_seed.rs` |
| 25 | Vista Libro — `book.rs` visual preview + Markdown source + export PDF via pandoc |
| 26 | Importación GEDCOM multi-plataforma — detección Ancestry/FS/Gramps/MacFamilyTree; dry-run preview modal; resolución de conflictos por xref |
| 27 | Exportación GEDCOM con notas y fuentes — `NoteRec`/`SourceRec` en `GedcomData`; `1 NOTE`/`2 CONT`; shared `0 @Sxxx@ SOUR` records |
| 28 | Panel de Aniversarios — `db/anniversaries.rs`; vista `View::Anniversaries`; ventana 7/30/90 días; grupos por día; nacimientos/fallecimientos/matrimonios |
| 29 | Filtros avanzados Explorer — `filter_deceased: u8`, `filter_gender: Option<String>`, `filter_panel_open`; pills Sexo/Estado; filtrado en memoria sobre `person_lookup` |
| 30 | CRUD Hechos adicionales — `person_facts_v2` write helpers; `FactEditorState`; modal con tipo-pills + fecha/lugar/valor; ✎/✕ inline en ficha; `fact_id: Option<i64>` en `PersonFact` |
| 31 | Timeline agrupado · DNA auto-persona · Campos FS extras · Media adjunta a hecho — timeline histórico agrupa por año con ▶/▼; DNA import usa persona ya seleccionada; bautismo/entierro/ocupación/religión con quick-add; `fact_id` en `media_blobs` (schema v21); adjuntar imagen desde editor de hecho |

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

## Fases planificadas (próximas)

> Fases 21–28 completadas. Ver tabla de fases completadas arriba.

### Fase 21 — UX ficha de persona: hover-reveal en familiares + popover confirmación desvinculación ✅

**Problema:** En la ficha de persona la sección de familiares muestra el botón "eliminar" siempre visible (ocupa espacio y confunde), y al confirmar desvinculación aparece un banner en la parte superior que deforma el layout de la ficha.

**Solución:**
1. **Hover-reveal:** El botón de eliminar/desvincular solo se muestra cuando el mouse está sobre la fila del familiar. Usar `on_mouse_enter` / `on_mouse_leave` con estado hover local por `person_id` en `ExplorerState` (ej. `hovered_relative: Option<i64>`).
2. **Popover de confirmación:** Reemplazar el banner top-bar por un popover anclado a la fila (o centrado en la ficha) con dos botones: "Cancelar" y "Desvincular". Estado en `ExplorerState`: `confirm_unlink_relative: Option<(i64, RelationshipKind)>`. El popover usa el patrón overlay ya establecido (`.absolute()` relativo al contenedor de la sección).
3. **Semántica de eliminación:** La desvinculación elimina directamente el registro de la tabla `relationships`. No hay degradación de confianza — si se desvincula, se borra.

**Archivos afectados:**
- `src/gui/views/explorer_rels_siblings.rs` (y demás `explorer_rels_*.rs`)
- `src/gui/state/explorer_state.rs` — agregar campos `hovered_relative: Option<i64>` + `confirm_unlink_relative: Option<(i64, RelationshipKind)>`
- `src/gui/messages.rs` — variantes `HoverRelative(Option<i64>)`, `ConfirmUnlinkRelative(i64, RelationshipKind)`, `CancelUnlinkRelative`, `ExecuteUnlinkRelative(i64, RelationshipKind)`

---

### Fase 22 — Media: tipos múltiples, agregar/eliminar + foto de perfil + vinculación a fuentes

**Problema:** La galería de media permite importar archivos locales pero no cubre el ciclo completo: tipos más allá de imagen, eliminar con confirmación, seleccionar foto de perfil, ni vincular un item de media como fuente de evidencia.

**Tipos de media soportados:** imagen (jpg, png, webp, heic), documento (pdf), audio (mp3, m4a, wav), video corto (mp4, mov). El tipo se infiere de la extensión al importar.

**Almacenamiento:** Los archivos se guardan como `BLOB` en SQLite dentro del `.fbook`. No hay carpetas externas. El SHA-256 sidecar cubre todo el contenido incluyendo media automáticamente. Eliminar un item es `DELETE FROM media_files WHERE id = ?` — sin gestión de archivos externos.

**Schema:**
```sql
CREATE TABLE IF NOT EXISTS media_files (
    id        INTEGER PRIMARY KEY,
    person_id INTEGER NOT NULL REFERENCES persons(id) ON DELETE CASCADE,
    filename  TEXT NOT NULL,
    mime_type TEXT NOT NULL,   -- 'image/jpeg' | 'application/pdf' | 'audio/mp3' | 'video/mp4' etc.
    data      BLOB NOT NULL,
    size_bytes INTEGER NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);
```

**Solución:**
1. **Agregar media:** Botón "+ Agregar" con file picker multi-tipo. Lee el archivo del sistema → inserta BLOB en `media_files`.
2. **Eliminar media:** Botón "✕" visible en hover (mismo patrón que Fase 21). Confirmar con popover. `DELETE FROM media_files WHERE id = ?`.
3. **Seleccionar foto de perfil:** En items de tipo imagen, mostrar botón "Usar como perfil" si no hay foto asignada, o "Cambiar perfil" si ya hay una. El item actualmente seleccionado muestra badge "Perfil" y opción "Quitar de perfil". Referencia por `media_files.id` en tabla `persons` (campo `profile_media_id: Option<i64>`).
4. **Vincular como fuente:** Cualquier item de media puede ser promovido a fuente de evidencia mediante botón "Usar como fuente" → crea entrada en `source_library` con tipo `media` y referencia al `media_files.id`. Integra con el sistema de Referencias/Citaciones de Fase 17.

**Archivos afectados:**
- `src/gui/views/explorer_media.rs` (o sección dentro de `explorer*.rs`)
- `src/gui/media_ops.rs` — `import_media_blob()`, `set_profile_media()`, `promote_media_to_source()`
- `src/gui/messages.rs` — `SetProfileMedia(i64, i64)`, `ClearProfileMedia(i64)`, `PromoteMediaToSource(i64)`
- `src/db/repository.rs` — `insert_media_blob()`, `delete_media_blob()`, `update_profile_media()`
- `src/db/migrations.rs` — tabla `media_files` + columna `profile_media_id` en `persons`

---

### Fase 23 — Línea de tiempo: acontecimientos históricos colapsables por persona

**Problema:** En la línea de tiempo de la ficha de persona, los eventos históricos globales aparecen siempre expandidos mezclados con los eventos personales, dificultando la lectura.

**Comportamiento:** El estado de expansión es **por persona** (no global), y persiste mientras la sesión está abierta. Cada vez que se abre una ficha, los eventos históricos comienzan colapsados. Los eventos personales siempre están expandidos.

**Solución:**
- Los eventos de tipo histórico (provenientes de `historical_events`) se renderizan colapsados por defecto mostrando solo título y año.
- Toggle ▶/▼ individual por evento para expandir su descripción completa.
- Estado: `expanded_historical_events: HashSet<i64>` en `ExplorerState` — se limpia al navegar a otra persona.
- Variante nueva: `ToggleHistoricalEvent(i64)` en `AppMessage`.

**Archivos afectados:**
- `src/gui/views/explorer*.rs` — sección timeline / línea de tiempo
- `src/gui/state/explorer_state.rs` — `expanded_historical_events: HashSet<i64>`
- `src/gui/messages.rs` — `ToggleHistoricalEvent(i64)`

---

### Fase 24 — Base de datos de Lugares geopolíticos con períodos históricos

**Problema:** Los campos de lugar (nacimiento, muerte, etc.) son texto libre. No hay normalización, autocompletar, ni capacidad de representar divisiones político-administrativas que cambian con el tiempo (ej. un pueblo que perteneció a diferentes municipios/estados según el siglo).

**Inspiración:** FamilySearch — seleccionar un lugar *y* el período histórico en que ese lugar existió con esa jerarquía.

**Modelo de datos propuesto:**
```sql
CREATE TABLE places (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,          -- nombre oficial (ej. "Caracas", "Estado Miranda")
    level TEXT NOT NULL,         -- 'locality'|'sector'|'district'|'municipality'|'state'|'country'
    parent_id INTEGER REFERENCES places(id),
    valid_from INTEGER,          -- año inicio (NULL = desde siempre)
    valid_to   INTEGER,          -- año fin   (NULL = hasta hoy)
    latitude REAL,
    longitude REAL,
    notes TEXT
);
CREATE INDEX places_name ON places(name COLLATE NOCASE);
```

**Jerarquía:** Pueblo → Sector → Distrito → Municipio → Estado → País. Cada nivel lleva `valid_from`/`valid_to` para reorganizaciones territoriales históricas.

**Pre-población:** La BD se entrega pre-poblada con lugares de Venezuela, España y otros países de alta relevancia genealógica latinoamericana. Solo se usan **nombres oficiales**; los alias/variantes NO se almacenan (simplifica el modelo).

**Migración de datos existentes:** Los campos de texto libre (`birth_place`, `death_place`) se mantienen como están. En la UI, aparece un botón "Vincular lugar" junto al campo de texto libre para que el usuario lo asocie manualmente a un `place_id`. El autocompletado facilita este proceso filtrando por texto libre existente.

**UI:**
- Combobox con búsqueda por texto libre → filtra `places` por nombre (COLLATE NOCASE), mostrando jerarquía contextual filtrada por el año del evento.
- Al seleccionar, se muestra la cadena completa: "Caracas · Municipio Libertador · Distrito Capital · Venezuela".
- Opción "Crear lugar nuevo" para lugares no catalogados.
- Panel de administración de lugares en la sección de Datos.

**Archivos afectados (nuevos):**
- `src/db/places.rs` — CRUD + `search_places(query, year)` + `get_place_hierarchy(id, year)`
- `src/db/places_seed.rs` — datos iniciales embebidos (Venezuela, España, otros)
- `src/gui/views/places_picker.rs` — combobox con autocomplete + jerarquía contextual
- `src/gui/state/places_state.rs` — `PlacesPickerState`

**Archivos modificados:**
- `src/db/migrations.rs` — tabla `places` + bump `SCHEMA_VERSION`
- `src/domain/person.rs` — campos `birth_place_id: Option<i64>`, `death_place_id: Option<i64>` (coexisten con `birth_place: String` para retrocompatibilidad)
- `src/gui/views/person_form*.rs` — añadir `PlacesPicker` junto a inputs de texto libre; vinculación opcional no destructiva

---

### Fase 25 — Vista Libro: previsualización fiel a libro genealógico

**Problema:** La sección "Libro" (`src/gui/views/book.rs`) muestra actualmente una lista plana de personas en lugar de una previsualización que se asemeje a un libro genealógico real.

**Solución — estructura del libro genealógico:**
1. **Páginas simuladas:** Layout A4 con márgenes, cabecera (título del libro) y pie de página (número de página). El usuario navega entre páginas con flechas o miniatura lateral.
2. **Agrupación estándar:** Familias ordenadas generacionalmente (abuelos → padres → hijos). Cada unidad familiar (pareja + hijos) ocupa una sección con foto de perfil, datos vitales y notas.
3. **Narrativa autobiográfica:** GPUI auto-genera un párrafo desde los hechos registrados: _"Juan nació en 1890 en Caracas, hijo de Pedro y María. Se casó con Ana en 1915..."_. El usuario puede editar solo el **texto narrativo** en un `textarea` de Markdown simple (no el layout completo).
4. **Split-view:** Dos modos — `Preview` (solo GPUI renderizado) y `Split` (izquierda: textarea Markdown de la narrativa de la persona seleccionada; derecha: página renderizada en GPUI actualizada en tiempo real). El usuario edita narrativa, no estructura.
5. **Índice:** Página inicial con lista alfabética de personas + número de página.
6. **Exportación PDF:** GPUI compila la narrativa editada + datos estructurados → genera Markdown/HTML completo → `pandoc` → PDF con imágenes de media embebidas (desde BLOBs de Fase 22).

**Archivos afectados:**
- `src/gui/views/book.rs` — refactor completo; `BookViewMode` enum (Preview | Source | Split)
- `src/gui/state/book_state.rs` (nuevo) — `BookState { current_page, view_mode, source_overrides: HashMap<i64, String> }`
- `src/tree_export.rs` — reutilizar para mini-árboles embebidos en páginas
- `src/gui/messages.rs` — `BookNextPage`, `BookPrevPage`, `BookSetViewMode`, `BookEditPersonText(i64, String)`

---

### Fase 26 — Importación GEDCOM desde plataformas específicas

**Motivación:** Las plataformas genealógicas (Ancestry, MacFamilyTree, FamilySearch, Gramps) exportan GEDCOM estándar pero con extensiones propietarias de metadatos (`_APID`, `_UID`, `_FSFTID`, etc.) que contienen IDs vinculantes, fuentes externas y referencias cruzadas valiosas.

**Solución:**
- Parser GEDCOM de importación (`src/gedcom/importer.rs`) que lee INDI/FAM/SOUR/NOTE/OBJE y mapea al schema interno.
- Soporte de extensiones por plataforma detectada automáticamente (por tags presentes en el HEAD):
  - **Ancestry:** `_APID` → origen Ancestry; `_UID` → ID persistente
  - **FamilySearch:** `_FSFTID` → ID árbol FS; integración con sync existente
  - **Gramps/MacFamilyTree:** tags `_GRAMPS` / `_MTTAG`
- Las fuentes GEDCOM (`SOUR`) se importan a `source_library`.
- Los objetos multimedia (`OBJE`) se importan si la ruta es accesible, o se registran como pendientes.
- Conflictos con personas existentes (por nombre+fecha) se presentan en una pantalla de revisión (similar al deduplicador existente en `dedupe.rs`).

**Archivos afectados (nuevos):**
- `src/gedcom/importer.rs` — parser GEDCOM de entrada + detección de plataforma
- `src/gedcom/platform_tags.rs` — mapeo de tags propietarios por plataforma

**Archivos modificados:**
- `src/gui/views/wizard.rs` o nuevo `import_wizard.rs` — flujo de importación con revisión de conflictos
- `src/gui/messages.rs` — `ImportGedcom(PathBuf)`, `GedcomImportConflictResolved(...)`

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
