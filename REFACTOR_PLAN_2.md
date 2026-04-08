# FamilyBook — Plan de Refactorización Fase 2

> Generado: 2026-04-08
> Rama: `main` — HEAD: `812e7b2`
> Estrategia: **velocidad máxima** — sin compilaciones ni tests intermedios. Solo al final (GF.1).

---

## Estrategia de agentes

Sonnet puede ejecutar el plan completo solo. Para máxima eficiencia de tokens, usar la siguiente distribución:

| Agente | Modelo recomendado | Tareas |
|--------|-------------------|--------|
| Principal | `claude-sonnet-4.6` | G0.1, G1.1, G1.2, G1.3, G3.1–G3.3, G4.1–G4.2, GF.1 |
| Sub-agentes paralelos | `claude-haiku-4.5` | G2.1, G2.2, G2.3, G2.4, G2.5, G2.6, G2.7, G2.8, G2.9, G2.10, G2.11 |

**G2 son splits mecánicos**: el agente sólo necesita leer el archivo, identificar bloques de funciones, y moverlos a nuevos archivos siguiendo el patrón de split documentado abajo. Haiku lo maneja bien porque las instrucciones son exactas.

**G0, G1, G3, G4 requieren criterio**: entender por qué falla un test, diseñar una abstracción, decidir qué reemplaza un `unwrap`. Usar Sonnet.

Si se usa un solo agente para todo, usar `claude-sonnet-4.6` y lanzar los G2 como sub-agentes `task` en paralelo con `model: "claude-haiku-4.5"`.

---

## Estado actual del proyecto

- **Lenguaje**: Rust (edición 2021), binario + lib crate en el mismo workspace
- **GUI**: GPUI (framework de Zed) — patrón actor con `GpuiRoot` como estado central
- **DB**: SQLite via `rusqlite` 0.31 bundled + `deadpool-sqlite` 0.8
- **Async**: tokio
- **`cargo check`**: 0 errores, ~30 warnings
- **`cargo test`**: 228 pasando, 1 fallo pre-existente (`db_book::generate_book_markdown_spanish_contains_expected_sections`)

---

## Arquitectura del proyecto

```
src/
  lib.rs                  ← crate raíz, re-exporta módulos públicos
  main.rs                 ← binario, arranca GpuiRoot
  application/            ← NUEVA capa de servicios (Fase 1)
    mod.rs
    person_service.rs     ← PersonService wrapping db::people
    dna_service.rs        ← DnaService wrapping dna::analysis
    project_service.rs    ← ProjectService wrapping fbook::import/export
  db/                     ← acceso directo a SQLite
    mod.rs                ← open_connection(path) → Result<Connection>
    people.rs, sources.rs, notes.rs, media.rs, book/, mappers/, ...
  domain/
    mod.rs
    model.rs              ← PersonData, RelationshipData (DTOs puros)
  dna/
    analysis.rs           ← get_dna_summary(), get_dna_matches()
    parser.rs
  fbook/
    import.rs             ← peek_fbook_manifest(), import_fbook(conn, assets, path)
    export.rs             ← export_fbook(conn, assets, path) → FbookManifest
    manifest.rs           ← NO EXISTE AÚN (G1.1: mover FbookManifest aquí)
  gui/
    mod.rs                ← GpuiRoot struct (estado central)
    update.rs             ← router principal de mensajes (1597 L — split en G2.3)
    update_tree.rs        ← handlers de TreeMsg (ya separado en Fase 1)
    messages/
      mod.rs              ← AppMessage enum (~280 variantes)
      tree.rs             ← TreeMsg enum (24 variantes)
      book.rs, dna.rs, settings.rs, ...
    state/
      mod.rs
      layout_state.rs     ← LayoutState con 19 campos UI (extraído en Fase 1)
    views/
      tree_fan/           ← directorio (split en Fase 1)
      tree_canvas/
        mod.rs
        renderer.rs       ← render_tree_canvas_layer (1124 L)
        geometry.rs
        interaction.rs    ← STUB VACÍO (G1.2: implementar)
      explorer_panels/    ← directorio (split en Fase 1)
      dna_matches/        ← directorio (split en Fase 1)
      info/               ← directorio (split en Fase 1)
      tree_layout.rs      ← 1738 L — split en G2.2
      explorer.rs         ← 1169 L — split en G2.5
      explorer_media.rs   ← 1194 L — split en G2.4
      explorer_detail.rs  ← 1070 L — split en G2.7
      dna_chr_browser.rs  ← 1100 L — split en G2.6
      dna_clustering.rs   ←  981 L — split en G2.9
      dna_snp_library.rs  ←  885 L — split en G2.10
    dna_ops.rs            ← 1789 L — split en G2.1
    backup_import_ops.rs  ← 1064 L — split en G2.8
    i18n/
      mod.rs              ← 1256 L — split en G2.11
      en.rs, es.rs        ← strings por idioma
```

---

## Reglas de ejecución (OBLIGATORIAS)

1. **Sin `cargo check` entre tareas** — acumular cambios, compilar solo en GF.1
2. **Sin `cargo test` hasta GF.1**
3. **Cambios directos sin verificación intermedia**
4. **Lanzar agentes en paralelo** para los splits de G2 (son independientes)
5. **Al hacer un split de `foo.rs` a `foo/`**: SIEMPRE borrar `foo.rs` o habrá error E0761

---

## Patrones establecidos en Fase 1 (usar consistentemente)

### Split de archivo grande a directorio
```
# Antes: src/gui/views/foo.rs  (1500 líneas)
# Después:
src/gui/views/foo/
  mod.rs        ← re-exporta tipos públicos + impl GpuiRoot vacío o con glue
  part_a.rs     ← pub(super) fn render_xxx(...)
  part_b.rs     ← pub(super) fn render_yyy(...)

# En mod.rs:
pub(super) mod part_a;
pub(super) mod part_b;
use part_a::render_xxx;  // NO pub(super) use — re-exportar pub(super) falla en Rust
```

### Visibilidad
- Funciones internas al módulo: `pub(super)`
- Funciones llamadas desde fuera del módulo: `pub(crate)`
- `pub(super) use foo::bar` — **NO FUNCIONA** en Rust; usar `use foo::bar` (privado)

### GPUI: self vs this
- Dentro de `render()` y closures GPUI: el estado es capturado como `this` (no `self`)
- `self.layout.field` en métodos normales
- `this.layout.field` en closures GPUI (`cx.on_action`, `cx.subscribe`, etc.)

### Múltiples `impl GpuiRoot`
- Rust permite múltiples bloques `impl` en el mismo módulo
- Los archivos de split usan `impl GpuiRoot { ... }` en cada archivo
- Todos deben estar en el mismo módulo para que compile

### AppMessage → sub-enums
- Patrón: `AppMessage::Tree(TreeMsg::LoadTree { ... })`
- `From<TreeMsg> for AppMessage` ya implementado
- Para nuevos sub-enums: añadir variante en `AppMessage`, crear enum en `messages/`, implementar `From`

---

## Gotchas conocidos

| Problema | Solución |
|----------|----------|
| `E0761` al crear `foo/mod.rs` | Borrar `foo.rs` primero |
| `pub(super) use` falla | Usar `use` privado en su lugar |
| `deadpool-sqlite` versión | Usar 0.8 (no 0.9 — requiere rusqlite 0.32) |
| `PersonNoteRow.subject` | Es `Option<String>`, no `String` |
| `RichPersonSourceRow.citation` | Es `Option<String>` |
| `SourceFormData` no tiene `note`/`sort_order` | Tiene `notes`, `author`, `publisher`, etc. |
| `calc_probabilities(cm, min_prob)` | Toma 2 args, no 1 |
| `DnaViewState` necesita `#[derive(Debug)]` | Ya tiene, no agregar de nuevo |

---

## Tareas pendientes

### G0 — Bug fix crítico

**G0.1** — Corregir test `db_book` español
- Archivo: `tests/db_book.rs` línea ~81
- Falla: `assert!(md.contains("- [Acta de Nacimiento](https://example.com/source/root)"))`
- Causa probable: `BookConfig::default()` tiene `show_sources = false`
- Fix: revisar `src/db/book/builder.rs` struct `BookConfig`, cambiar default o hacer el test usar config explícita con `show_sources: true`

---

### G1 — Deuda estructural

**G1.1** — Unificar `FbookManifest` duplicado
- `src/fbook/import.rs:17` define `pub struct FbookManifest`
- `src/fbook/export.rs:25` define otra `pub struct FbookManifest`
- Crear `src/fbook/manifest.rs` con definición canónica unificada
- Reexportar `pub use manifest::FbookManifest` en ambos módulos
- Actualizar `src/fbook/mod.rs` para declarar `pub mod manifest`

**G1.2** — Implementar `tree_canvas/interaction.rs`
- Archivo actual: `src/gui/views/tree_canvas/interaction.rs` — 1 sola línea comentario
- Buscar en `renderer.rs` toda lógica de hit-testing, hover state, click handlers
- Mover a `interaction.rs` como `pub(super)` functions
- Actualizar `mod.rs` para usar `interaction::`

**G1.3** — Conectar capa de servicios en GUI
- 38 sitios en `src/gui/` hacen `use familybook::db::` o `use crate::db::` directamente
- Migrar `src/gui/update.rs` y `src/gui/*_ops.rs` para recibir/usar `PersonService`, `DnaService`, `ProjectService`
- Los servicios están en `src/application/` (registrado en `lib.rs` como `pub mod application`)

---

### G2 — Splits de archivos grandes (lanzar en paralelo)

**G2.1** — `src/gui/dna_ops.rs` (1789 L) → directorio `dna_ops/`
- Separar: operaciones de análisis, importación de kits DNA, exportación

**G2.2** — `src/gui/views/tree_layout.rs` (1738 L) → directorio `tree_layout/`
- Separar: motor de layout, construcción de nodos, coordenadas

**G2.3** — `src/gui/update.rs` (1597 L) → handlers separados
- Crear: `src/gui/update_book.rs`, `update_media.rs`, `update_settings.rs`
- Siguiendo patrón de `update_tree.rs` ya existente

**G2.4** — `src/gui/views/explorer_media.rs` (1194 L) → directorio `explorer_media/`
- Separar: galería, visor, uploader

**G2.5** — `src/gui/views/explorer.rs` (1169 L) → directorio `explorer/`
- Separar: sidebar, toolbar, composición principal

**G2.6** — `src/gui/views/dna_chr_browser.rs` (1100 L) → directorio `dna_chr_browser/`
- Separar: vista por cromosoma, segmentos, rendering

**G2.7** — `src/gui/views/explorer_detail.rs` (1070 L) → directorio `explorer_detail/`
- Separar: header de persona, hechos/facts, layout principal

**G2.8** — `src/gui/backup_import_ops.rs` (1064 L) → directorio `backup_import_ops/`
- Separar: lógica backup, lógica import, handlers de mensajes

**G2.9** — `src/gui/views/dna_clustering.rs` (981 L) → directorio `dna_clustering/`
- Separar: algoritmo de clustering, renderer de matriz

**G2.10** — `src/gui/views/dna_snp_library.rs` (885 L) → directorio `dna_snp_library/`
- Separar: búsqueda/filtrado, tabla de resultados

**G2.11** — `src/gui/i18n/mod.rs` (1256 L) → `i18n/loader.rs` + `i18n/formatter.rs`
- Mantener `mod.rs` como facade
- `loader.rs`: carga y selección de idioma
- `formatter.rs`: funciones de formato (fechas, números, nombres)

---

### G3 — Limpieza de código

**G3.1** — Eliminar `let _ =` en `src/gui/` (40+ casos silencian errores IO/DB)
- Reemplazar por `if let Err(e) = ... { log::warn!(...) }` o propagar con `?`
- Buscar con: `grep -rn "let _ =" src/gui/`

**G3.2** — Reducir `.unwrap()` en producción (119 casos)
- Archivos prioritarios: `src/gui/`, `src/db/`
- Reemplazar por `?`, `.ok()`, `unwrap_or_default()`, o `expect("mensaje descriptivo")`
- NO tocar código de tests

**G3.3** — Resolver 77 warnings clippy
- Principales categorías: `collapsible_if`, `too_many_arguments` (>7 args), `&mut Vec` → `&mut [_]`
- Ejecutar `cargo clippy 2>&1 | grep "warning\["` para ver lista completa

---

### G4 — Optimización de rendimiento

**G4.1** — Reducir `.clone()` en render hot paths
- 1586 `.clone()` en `src/gui/`
- Identificar los 20 más frecuentes con: `grep -n "\.clone()" src/gui/views/ -r | sort | head -30`
- Reemplazar con `Arc<T>` para datos grandes compartidos, o referencias `&T`
- Priorizar: datos de personas, segmentos DNA, strings de i18n

**G4.2** — Memoización en `tree_layout`
- `src/gui/views/tree_layout.rs` recalcula posiciones de nodos en cada frame de render
- Añadir campo `tree_layout_cache: Option<TreeLayoutCache>` en `LayoutState`
- Invalidar cuando cambie `tree_version: u64` (incrementar en cada mutación del árbol)
- `TreeLayoutCache` debe contener posiciones pre-calculadas por `person_id`

---

### GF — Verificación final

**GF.1** — Compilación y tests finales
- `cargo check` — corregir todos los errores acumulados de G1–G4
- `cargo test` — todos deben pasar (incluyendo G0.1)
- `cargo clippy` — 0 warnings nuevos introducidos

---

## Dependencias entre tareas

- G0.1 → independiente
- G1.1 → independiente
- G1.2 → independiente
- G1.3 → depende de que G1.1 esté hecho (usa ProjectService)
- G2.x → todos independientes entre sí (lanzar en paralelo)
- G3.x → después de G2 (los archivos ya spliteados son más fáciles de limpiar)
- G4.x → después de G2
- GF.1 → última tarea, depende de todas las anteriores

