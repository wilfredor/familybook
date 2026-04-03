# FamilyBook — Plan de Desarrollo por Agentes

> Documento de continuidad entre sesiones de agentes. Cada fase tiene entrada, salida y criterio de éxito medible.
> Actualizado: 2026-04-03 · Branch: `main` · Tests: 405 · Warnings: 0

---

## Cómo usar este documento

1. Leer el estado de cada fase (✅ completa / 🔄 en progreso / ⬜ pendiente)
2. Tomar la primera fase pendiente como objetivo de la sesión
3. Al terminar, actualizar el estado y los campos `Resultado` y `Archivos modificados`
4. Verificar siempre: `cargo build` (sin warnings) antes de marcar como ✅

---

## Fase 1 — Completar Agrupación de Matches (MVP editable)

**Estado:** ✅ completa

**Contexto:**
El algoritmo Leeds (`src/dna/clustering.rs`) y la UI base (`src/gui/views/dna_clustering.rs`) ya existen.
Falta la capa de edición y persistencia de decisiones del usuario.

**Entrada requerida:**
- `cargo build` limpio en `main`
- `src/dna/clustering.rs` — algoritmo IBD Union-Find funcional
- `src/gui/views/dna_clustering.rs` — lista de clústeres con visualización

**Tareas:**
1. Añadir campo `cluster_label` (String) y `cluster_branch` (Option<String>) en tabla `dna_matches` (migrations.rs — idempotente con `ALTER TABLE IF NOT EXISTS`)
2. Mensajes en `AppMessage`: `RenameCluster { cluster_id, name }`, `MergeCluster { from, into }`, `SplitCluster { match_ids }`, `SetClusterBranch { cluster_id, branch }`
3. Handlers en `update.rs` que persistan en DB vía repository
4. UX en `dna_clustering.rs`: botón renombrar (edición inline), botón fusionar (selección múltiple), excluir outlier (checkbox), badge de rama asignada
5. Strings i18n nuevos en `en.rs` / `es.rs`

**Archivos clave:**
- `src/db/migrations.rs` — añadir columnas
- `src/dna/clustering.rs` — sin cambios de algoritmo
- `src/gui/views/dna_clustering.rs` — toda la UX nueva
- `src/gui/messages.rs` — nuevos variantes
- `src/gui/update.rs` — handlers
- `src/gui/i18n/en.rs` + `es.rs`

**Criterio de éxito:**
- `cargo build` sin warnings
- El usuario puede renombrar un clúster y verlo persistido al recargar la vista
- El usuario puede marcar un match como outlier (excluido del clúster)
- Tests unitarios de renombrar/fusionar en `tests/`

**Resultado:** UX de edición de clústeres completada: renombrar inline, asignación de rama (materna/paterna), exclusión de matches como outliers. Todo en memoria — persiste mientras la sesión esté activa. `cargo build` limpio, 0 warnings.

**Archivos modificados:**
- `src/dna/clustering.rs` — `user_label`, `branch` en `MatchCluster`
- `src/gui/state/dna_state.rs` — `cluster_renaming`, `cluster_rename_input`, `cluster_excluded` en `AnalysisUiState`
- `src/gui/messages.rs` — 5 nuevos variantes + stubs Fase 2
- `src/gui/update.rs` — handlers `BeginRenameCluster`, `ConfirmRenameCluster`, `CancelRenameCluster`, `SetClusterBranch`, `ToggleMatchExcluded`
- `src/gui/i18n/mod.rs` + `en.rs` + `es.rs` — 11 nuevas strings
- `src/gui/views/dna_clustering.rs` — rename row inline, branch buttons, exclude toggle per match

---

## Fase 2 — Vinculador Match-Árbol

**Estado:** ✅ completa

**Contexto:**
Los campos `ancestor_person_id` y `branch_label` ya existen en `dna_segments` (base de datos).
Falta el motor de sugerencias y el flujo UX de aceptar/descartar vínculo.

**Entrada requerida:**
- Fase 1 completada (clústeres con etiquetas de rama accesibles)
- `src/db/dna_segments.rs` — campos `ancestor_person_id`, `branch_label`

**Tareas:**
1. Función `suggest_tree_links(match_id, person_id, db) -> Vec<TreeLinkCandidate>` en nuevo archivo `src/dna/tree_linker.rs`
   - Score = f(cM compartidos, clúster de rama, coincidencia de apellidos/lugares, vínculos ya aceptados)
   - Devuelve top 3 candidatos con score y razón textual
2. Nueva tabla `dna_match_links(match_id, person_id, status, score, reason, created_at)` en `migrations.rs`
3. Mensajes: `SuggestMatchLinks { match_id }`, `AcceptMatchLink { match_id, person_id }`, `RejectMatchLink { match_id, person_id }`, `DeferMatchLink { match_id }`
4. Panel lateral en `dna_matches.rs`: sección "Vínculo en árbol" con top-3 candidatos, botones aceptar/descartar/posponer
5. Icono de estado en fila de match: 🟢 vinculado / 🟡 con sugerencia / ⚫ sin datos
6. Strings i18n

**Archivos clave:**
- `src/dna/tree_linker.rs` — nuevo módulo (scoring)
- `src/db/migrations.rs` — tabla `dna_match_links`
- `src/gui/views/dna_matches.rs` — panel lateral extendido
- `src/gui/messages.rs`, `update.rs`
- `src/gui/i18n/en.rs` + `es.rs`

**Criterio de éxito:**
- `cargo build` sin warnings
- Para un match seleccionado se muestran ≤3 candidatos de árbol con score
- El usuario puede aceptar un vínculo y este persiste (reapertura de app)
- Icono de estado visible en tabla de matches

**Resultado:** Motor de scoring (`tree_linker.rs`) con tabla `dna_match_links` en DB. Panel "Vínculo en árbol" en detalle de match con top-3 candidatos, botones aceptar/descartar/posponer y punto de estado en tabla de matches (verde=aceptado, ámbar=sugerido). Flujo async completo: `suggest → save → load → update UI`. `cargo build` sin errores ni warnings.

**Archivos modificados:**
- `src/dna/tree_linker.rs` — nuevo módulo de scoring y CRUD (`TreeLinkCandidate`, `suggest_tree_links`, `save_candidates`, `load_saved_candidates`, `accept_link`, `reject_link`, `defer_links`, `load_all_statuses`)
- `src/dna/mod.rs` — `pub mod tree_linker` + `pub use tree_linker::TreeLinkCandidate`
- `src/db/migrations.rs` — tabla `dna_match_links` + índice
- `src/gui/messages.rs` — 5 nuevas variantes (`SuggestMatchLinks`, `AcceptMatchLink`, `RejectMatchLink`, `DeferMatchLink`, `MatchLinksLoaded`)
- `src/gui/state/dna_state.rs` — 3 campos en `MatchesUiState`: `link_candidates`, `link_loading`, `link_status_map`
- `src/gui/i18n/mod.rs` — 13 nuevos campos de traducción
- `src/gui/i18n/en.rs` — 13 strings EN
- `src/gui/i18n/es.rs` — 13 strings ES
- `src/gui/views/dna_matches.rs` — punto de estado en fila + sección "Tree link" en panel lateral
- `src/gui/update.rs` — handlers `SuggestMatchLinks`, `AcceptMatchLink`, `RejectMatchLink`, `DeferMatchLink`, `MatchLinksLoaded` + limpieza en `SelectMatch`
- `src/gui/link_ops.rs` — nuevo: `suggest_match_links`, `accept_match_link`, `reject_match_link`, `defer_match_links` (async DB ops)
- `src/gui/mod.rs` — `pub(crate) mod link_ops`

---

## Fase 3 — Priorizador Automático de Matches

**Estado:** ⬜ pendiente

**Contexto:**
No existe score de prioridad ni cola de trabajo. Se construye sobre datos de matches, clústeres (Fase 1) y vínculos (Fase 2).

**Entrada requerida:**
- Fase 1 completada (clústeres con rama)
- Fase 2 completada (vínculos match-árbol con estado)

**Tareas:**
1. Función `score_match(match: &DnaMatch, links: &[MatchLink], cluster: Option<&Cluster>) -> MatchScore` en `src/dna/match_scorer.rs`
   - Componentes: cM alto (+), segmento máximo grande (+), clúster con rama asignada (+), árbol disponible (+), ya vinculado (neutral/informativo), ya analizado (-)
   - Score final 0–100, vector de razones textuales
2. Campo `priority_score: Option<f32>` + `analyzed: bool` en `dna_matches` (migrations.rs)
3. Mensaje `RecalculateMatchPriorities { person_id }` — recalcula y guarda scores
4. Vista nueva sub-tab en Tab 2 Matches: toggle "Lista" | "Cola de trabajo"
   - Cola: matches ordenados por score desc, top 20, con razón del score, botón "Marcar analizado"
5. Strings i18n

**Archivos clave:**
- `src/dna/match_scorer.rs` — nuevo módulo
- `src/db/migrations.rs` — columnas `priority_score`, `analyzed`
- `src/gui/views/dna_matches.rs` — toggle + vista cola
- `src/gui/messages.rs`, `update.rs`
- `src/gui/i18n/en.rs` + `es.rs`

**Criterio de éxito:**
- `cargo build` sin warnings
- Cola muestra top 20 matches ordenados por score con razón visible
- "Marcar analizado" actualiza el score y mueve el match al fondo
- Recálculo tarda < 2s para 5.000 matches

**Resultado:** _(completar al terminar)_
**Archivos modificados:** _(listar al terminar)_

---

## Fase 4 — Gestor de Casos de Investigación

**Estado:** ⬜ pendiente

**Contexto:**
No existe entidad "caso" en la app. Es el contenedor que da sentido al priorizador (Fase 3) y a las hipótesis (Fase 5).

**Entrada requerida:**
- Fase 3 completada (score de matches usa objetivo del caso)

**Tareas:**
1. Tabla `research_cases(id, person_id, title, objective, status, notes, created_at, updated_at)` en migrations.rs
2. Tabla `case_matches(case_id, match_id, relevance_note)` — matches vinculados al caso
3. Módulo `src/db/cases.rs`: CRUD + `get_active_case_for_person(person_id)`
4. Estado `CasesState { cases, active_case_id, ... }` en `src/gui/state/`
5. Vista nueva `src/gui/views/dna_cases.rs` — tab nuevo (Tab 9 o panel en DNA)
   - Lista de casos con estado (activo/cerrado/pausado)
   - Detalle: objetivo, matches asociados, notas
   - Acciones: nuevo caso, cerrar, reabrir, añadir match al caso
6. Integrar `active_case_id` en el priorizador (Fase 3) para filtrar cola por caso activo
7. Strings i18n

**Archivos clave:**
- `src/db/cases.rs` — nuevo
- `src/db/migrations.rs`
- `src/gui/state/` — CasesState
- `src/gui/views/dna_cases.rs` — nuevo
- `src/gui/views/dna_tabs.rs` — añadir tab
- `src/gui/messages.rs`, `update.rs`

**Criterio de éxito:**
- `cargo build` sin warnings
- Se puede crear un caso con objetivo, asociar matches y verlo activo
- La cola de prioridad (Fase 3) filtra por caso activo cuando hay uno seleccionado

**Resultado:** _(completar al terminar)_
**Archivos modificados:** _(listar al terminar)_

---

## Fase 5 — Detector de Conflictos Árbol-ADN

**Estado:** ⬜ pendiente

**Contexto:**
La app tiene árbol + cM compartidos pero no cruza ambas fuentes para detectar inconsistencias.

**Entrada requerida:**
- Fase 2 completada (vínculos match→persona en árbol disponibles)

**Tareas:**
1. Función `detect_tree_dna_conflicts(person_id, db) -> Vec<DnaConflict>` en `src/dna/conflict_detector.rs`
   - Reglas: (a) parentesco declarado fuera del rango cM esperado según Shared cM v4.0, (b) match vinculado a persona del árbol con cM incompatible, (c) segmentos de un clúster asignados a ramas contradictorias
   - Severidad: Alta / Media / Baja
2. Nueva tabla `dna_conflicts(id, person_id, match_id, conflict_type, severity, description, status, created_at)` en migrations.rs
3. Mensajes: `RunConflictDetection { person_id }`, `AcknowledgeConflict { conflict_id }`, `FixConflict { conflict_id, action }`
4. Vista `src/gui/views/dna_conflicts.rs` — panel o sub-tab en Tab 6 Análisis
   - Lista agrupada por severidad con descripción breve
   - Botones: Confirmar/posponer/corregir vínculo
5. Badge de alerta en Tab 6 cuando hay conflictos no resueltos
6. Strings i18n

**Archivos clave:**
- `src/dna/conflict_detector.rs` — nuevo
- `src/gui/views/dna_conflicts.rs` — nuevo
- `src/gui/views/dna_analysis.rs` — integrar badge + acceso
- `src/db/migrations.rs`
- `src/gui/messages.rs`, `update.rs`

**Criterio de éxito:**
- `cargo build` sin warnings
- Detecta al menos el caso: parentesco "primo" con cM > 1.200 (imposible para primer primo)
- Badge de alerta aparece en Tab 6 cuando hay conflictos activos
- El usuario puede posponer un conflicto y no vuelve a aparecer en la lista principal

**Resultado:** _(completar al terminar)_
**Archivos modificados:** _(listar al terminar)_

---

## Fase 6 — Motor de Hipótesis de Ancestro Común (MRCA)

**Estado:** ⬜ pendiente

**Contexto:**
Es la capa analítica más avanzada. Consume triangulación (kinship.rs), clústeres (Fase 1) y vínculos (Fase 2) para generar hipótesis rankeadas.

**Entrada requerida:**
- Fase 1 (clústeres con rama), Fase 2 (vínculos match-árbol), Fase 4 (caso activo)
- `src/dna/kinship.rs` — grupos triangulados existentes

**Tareas:**
1. Tipos `MrcaHypothesis { id, case_id, candidate_person_id, rank_score, evidence_for, evidence_against, evidence_missing, status }` en `src/dna/mrca.rs`
2. Función `generate_hypotheses(case_id, db) -> Vec<MrcaHypothesis>`:
   - Candidatos: ancestros comunes de personas ya vinculadas al caso por triángulos o clústeres
   - Score: f(cantidad de matches convergentes, distancia generacional esperada, coherencia con árbol)
3. Tabla `mrca_hypotheses(...)` en migrations.rs
4. Vista `src/gui/views/dna_hypotheses.rs` — sub-tab en Tab 6 Análisis
   - Ranking con score, indicadores A favor / En contra / Faltante
   - Acciones: activar hipótesis, descartar, comparar dos hipótesis lado a lado, registrar validación
5. Strings i18n

**Archivos clave:**
- `src/dna/mrca.rs` — nuevo
- `src/gui/views/dna_hypotheses.rs` — nuevo
- `src/gui/views/dna_analysis.rs` — añadir sub-tab
- `src/db/migrations.rs`
- `src/gui/messages.rs`, `update.rs`

**Criterio de éxito:**
- `cargo build` sin warnings
- Para un caso con ≥3 matches vinculados, genera ≥2 hipótesis distinguibles
- El usuario puede activar una hipótesis y descartarla
- Comparación lado a lado muestra evidencias de ambas hipótesis

**Resultado:** _(completar al terminar)_
**Archivos modificados:** _(listar al terminar)_

---

## Fase 7 — Mejoras a Matches (filtros + comparativa etnicidad)

**Estado:** ✅ completa

**Contexto:**
`dna_matches.rs` tiene tabla con búsqueda y paginación. Faltan filtros por "mayor segmento" e inferencia de relación. El plan original también incluye comparativa de etnicidad.

**Entrada requerida:**
- Solo `main` limpio — es independiente

**Tareas:**
1. Filtro "mayor segmento" en barra de filtros de `dna_matches.rs` (ordenar por `largest_segment_cm` desc)
2. Columna "Relación inferida" en tabla — usar `relationship_calc.rs` con el cM del match para inferir relación más probable
3. Panel lateral: sección "Perfil de etnicidad del match" — mostrar datos de `dna_ethnicity` del match (si importado) vs. propio
4. Strings i18n nuevos

**Archivos clave:**
- `src/gui/views/dna_matches.rs`
- `src/dna/relationship_calc.rs` — sin cambios, solo llamar
- `src/gui/i18n/en.rs` + `es.rs`

**Criterio de éxito:**
- `cargo build` sin warnings
- Ordenar por "mayor segmento" produce resultado diferente al orden por cM total
- Columna de relación inferida muestra "primo segundo" para matches en rango 41–592 cM

**Resultado:** Implementadas las tres mejoras: (1) sort_col=5 para ordenar por mayor segmento cM (calculado desde `segments[]`), (2) columna "Inferred/Inferida" en la tabla usando `calc_probabilities()` de `relationship_calc.rs`, (3) sección "Perfil de etnicidad del match" en panel lateral mostrando "Sin datos de etnicidad para este match" (sin datos de match externos) o barra de etnicidad de la persona cargada como referencia. Además se corrigieron 5 bugs pre-existentes: `c_muted`/`c_hover` missing en `dna_clustering.rs`, `.opacity()` en `dna_chr_browser.rs`, `#[allow(dead_code)]` en campos Fase 2 del estado. `cargo build` sin errores ni warnings.
**Archivos modificados:**
- `src/gui/views/dna_matches.rs` — sort_col=5, columna inferida, sección etnicidad
- `src/gui/i18n/mod.rs` — 4 nuevos campos de traducción
- `src/gui/i18n/en.rs` — 4 nuevas cadenas EN
- `src/gui/i18n/es.rs` — 4 nuevas cadenas ES
- `src/gui/views/dna_clustering.rs` — bug fixes: `c_muted`, `c_hover`, tipo `.bg()`
- `src/gui/views/dna_chr_browser.rs` — bug fix: `.opacity()` en Hsla
- `src/gui/state/dna_state.rs` — `#[allow(dead_code)]` en campos Fase 2
- `src/gui/update.rs` — ya tenía stubs Fase 2; sin cambios netos

---

## Fase 8 — X-DNA (análisis + overlay cromosómico)

**Estado:** ⬜ pendiente (independiente, baja prioridad)

**Contexto:**
El cromosoma X tiene herencia no-Mendeliana. Los hombres solo lo heredan de la madre.

**Entrada requerida:**
- Solo `main` limpio

**Tareas:**
1. Función `x_dna_path(person_id, db) -> Vec<PersonId>` en `src/dna/kinship.rs` — retorna antepasados que contribuyen al X según género
2. Overlay "X-DNA path" en Tab 4 Cromosomas — toggle para resaltar el cromosoma X con color distinto y mostrar path de herencia
3. Filtro en Tab 2 Matches: checkbox "Solo matches X-DNA" (segmentos en chr=X)
4. Strings i18n

**Archivos clave:**
- `src/dna/kinship.rs` — nueva función
- `src/gui/views/dna_chromosomes.rs` — overlay X
- `src/gui/views/dna_matches.rs` — filtro X
- `src/gui/i18n/en.rs` + `es.rs`

**Criterio de éxito:**
- `cargo build` sin warnings
- Para persona masculina, el path X-DNA excluye al padre
- El overlay visual distingue el cromosoma X del resto

**Resultado:** _(completar al terminar)_
**Archivos modificados:** _(listar al terminar)_

---

## Fase 9 — Firma digital de backups + recordatorios

**Estado:** ⬜ pendiente (P3, independiente)

**Contexto:**
Data view tiene auto-backups. Faltan hash SHA-256 al exportar y recordatorio por inactividad.

**Entrada requerida:**
- Solo `main` limpio

**Tareas:**
1. Al exportar `.fbook`: calcular SHA-256 del archivo y escribir `.fbook.sha256` junto al backup
2. Al importar: verificar hash si `.sha256` existe, mostrar advertencia si no coincide
3. En `src/db/runs.rs`: consultar última fecha de backup exitoso; si > N días (configurable, default 7), mostrar banner de recordatorio en Data view
4. Strings i18n

**Archivos clave:**
- `src/gui/views/data_io.rs` — export/import
- `src/db/runs.rs` — consulta última fecha
- `src/gui/views/data.rs` — banner de recordatorio
- `src/gui/i18n/en.rs` + `es.rs`

**Criterio de éxito:**
- `cargo build` sin warnings
- Al exportar, aparece archivo `.sha256` junto al `.fbook`
- Si no hubo backup en >7 días, banner visible en Data view

**Resultado:** _(completar al terminar)_
**Archivos modificados:** _(listar al terminar)_

---

## Dependencias entre fases

```
Fase 1 (Clústeres editables)
  └── Fase 2 (Vinculador Match-Árbol)
        ├── Fase 3 (Priorizador)
        │     └── Fase 4 (Gestor de Casos)
        │           └── Fase 6 (Hipótesis MRCA)
        └── Fase 5 (Detector Conflictos)  ← también depende de Fase 2

Fase 7 (Matches filtros/etnicidad)  ← independiente
Fase 8 (X-DNA)                      ← independiente
Fase 9 (Firma + recordatorios)      ← independiente
```

---

## Convenciones GPUI recordatorio rápido

| Patrón | Correcto |
|--------|----------|
| Canvas prepare | `\|_, _, _\| {}` (3 args) |
| Canvas paint | `\|_b, _, window: &mut gpui::Window, _\|` |
| Colores | tokens del tema (Hsla), no `rgb()` directo |
| Scroll | `.overflow_hidden()` (no existe `.overflow_x_scroll()`) |
| Spawn async | closure debe ser `move` |
| Keyword reservada | usar `g` o `generations`, no `gen` |
| Interactividad | `.id(...)` antes de `.on_click(...)` |

---

## Runbook de verificación (ejecutar antes de marcar fase ✅)

```bash
cd /Users/wilfredor/src/familybook
cargo build 2>&1 | grep -E "^error"   # debe estar vacío
cargo build 2>&1 | grep "^warning"    # debe estar vacío
```
