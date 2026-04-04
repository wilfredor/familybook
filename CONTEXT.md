# FamilyBook — Contexto de Desarrollo

> Documento canónico para retomar el proyecto. Actualizado: 2026-04-03 · Branch: `main`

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

## Roadmap activo

### P1 — Alta prioridad (estabilización)

#### 1. Integración a `main`
**Por qué:** `radical-refactor` ya concentra casi toda la base activa del producto y conviene cerrar divergencia.
- Revisar diff completo y acordar estrategia de merge por bloques
- Mantener checklist de verificación post-merge (`cargo test`, flujo básico GUI, sync)

#### 2. ~~Cerrar warnings de tests~~ ✅
`TempDir::into_path()` → `keep()` en `create_person_integration_tests.rs` y `db_person_full.rs`; `unused_mut` en `dna_parser.rs`. Suite: **418+ tests, 0 warnings**.

#### 3. ~~Validar esquema único en DB real~~ ✅
`tests/db_migrations.rs` expandido a 6 tests: tablas, índices, configuración semilla, idempotencia, preservación de datos y recuperación de DB parcial.

### P2 — Prioridad media (producto)

#### 4. ~~DNA Summary enriquecido~~ ✅
Nueva tarjeta "Segmentos IBD" (conteo + total cM). Badges y etiquetas de tarjetas i18n. Fila de atajos "Sin datos · Importar" para cada tipo ausente. `DnaSummary` amplió con `segment_count` y `segment_total_cm`.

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
| Rotación svg | `.path(...)` → `.with_transformation(Transformation::rotate(...))` → `.id(...)` | `.id()` antes de `.path()` rompe (Stateful no tiene `.path()`) |
| Fan labels | SVG sprites por sector, cacheados en `FAN_LABEL_SVG_CACHE`, servidos via `FamilybookAssets` | `div` no soporta rotación en GPUI |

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
        ├── tree*.rs             (12 archivos)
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

- Branch: `main` (`HEAD` actual: `ca2992b`)
- Estado local: `7` archivos modificados
- Migraciones SQL versionadas `migrations/V1..V9` eliminadas del árbol local
- Nuevos módulos visibles: `src/db/dna_export.rs`, `src/db/snp_library.rs`, `src/db/haplogroup_db.rs`, `src/sync/snpedia_download.rs`, vistas DNA reorganizadas (`dna_analysis.rs`, `dna_chromosomes.rs`, `dna_origins.rs`, `dna_network_graph.rs`, `dna_snp_library.rs`)

### Validaciones rápidas recientes

- `cargo test -- --list 2>/dev/null | grep -E ': test$' | wc -l` → `418+`
- Suite compila y tests pasan
- Warnings en compilación/tests: `0`
- Fan chart canvas migration: Stage 4 completo ✅ (radial SVG label sprites, 3-line format, root name fix)
- Modos de árbol: **4 modos** — Standard, Fan, Symbols (cuadrado/círculo/rombo), Landscape (parejas horizontales pedigrí)
- Expansión de pareja no-raíz: ♥ en cada carta; selector contextual de pareja; hijos compartidos con bracket; expansión de ancestros de pareja expandida
- Guard de solapamiento en layout: pase final por fila que separa nodos a mínimo H_SPACING antes del reflow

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

1. ~~Resolver warnings de tests~~ ✅ — 418+ tests, 0 warnings.
2. ~~i18n completa~~ ✅ — ~430 strings, menú nativo dinámico (ES↔EN en tiempo real).
3. ~~Fan chart canvas migration~~ ✅ — Stage 4 done; radial SVG label sprites, 3-line format (given / SURNAME BOLD / years), root node fix.
4. ~~Modos Symbols y Landscape~~ ✅ — `tree_symbols.rs` (pedigrí clínico) + `tree_landscape.rs` (parejas horizontales), integrados en dropdown de layout.
5. ~~Expansión de pareja en cartas no-raíz~~ ✅ — ♥ con selector, hijos compartidos, expansión de ancestros de pareja expandida, guard de solapamiento.
6. Validar flujo manual mínimo GUI: abrir app, cargar persona, navegar Tree/Explorer/DNA.
5. Cerrar estrategia de sincronización final entre `main` y `radical-refactor` con checklist reproducible.

---

## Plan de nuevos módulos de producto (Genealogía genética ADN)

### MÓDULOS PROPUESTOS

1. Triangulación de Segmentos 360
- Función: Identifica grupos de 3 o más matches que comparten el mismo tramo para validar ancestro común.
- Problema: Compartir cM total no confirma origen en la misma línea ancestral.
- Caso real de uso: Separar en chr5 qué matches pertenecen a la rama materna de la bisabuela.
- Valor: Reduce falsos positivos y acelera confirmaciones de rama.
- Dificultad: alta
- Prioridad: alta

2. Pintado Cromosómico Avanzado por Pareja Ancestral
- Función: Asigna segmentos a parejas ancestrales con nivel de confianza y marcas de conflicto.
- Problema: Segmentos sin contexto genealógico claro.
- Caso real de uso: Un adoptado necesita ver qué parte del ADN ya está atribuida al lado paterno.
- Valor: Mapa visual accionable para decidir próximos análisis.
- Dificultad: alta
- Prioridad: alta

3. Agrupación Automática de Matches por Línea
- Función: Crea clústeres automáticos usando shared matches, segmentos y señales de árbol.
- Problema: Miles de matches sin estructura de trabajo.
- Caso real de uso: Organizar 9.000 matches nuevos en grupos investigables en una sesión.
- Valor: Convierte volumen en bloques de análisis concretos.
- Dificultad: media
- Prioridad: alta

4. Vinculador Match-Árbol
- Función: Propone la persona o pareja del árbol más probable para cada match.
- Problema: Matches sueltos que no se conectan al árbol.
- Caso real de uso: Resolver dónde encaja un match de 124 cM con apellido repetido en dos ramas.
- Valor: Transforma coincidencias en evidencia de parentesco útil.
- Dificultad: media
- Prioridad: alta

5. Motor de Hipótesis de Ancestro Común
- Función: Genera hipótesis de MRCA rankeadas con evidencia a favor y en contra.
- Problema: Demasiadas rutas posibles sin priorización.
- Caso real de uso: Elegir entre dos ancestros candidatos de la misma localidad y época.
- Valor: Enfoca tiempo en hipótesis con mejor retorno.
- Dificultad: alta
- Prioridad: alta

6. Comparador de Kits Familiares
- Función: Compara 2 a 6 kits para distinguir segmentos compartidos y exclusivos por rama.
- Problema: Difícil interpretar aportes de varios familiares testeados.
- Caso real de uso: Separar herencia del abuelo materno comparando hermanos y una tía.
- Valor: Mejora decisiones de testeo y análisis.
- Dificultad: media
- Prioridad: alta

7. Cronología de Evidencia
- Función: Ordena hallazgos, decisiones y cambios de hipótesis en una línea temporal.
- Problema: Pérdida de trazabilidad al retomar casos largos.
- Caso real de uso: Retomar un caso pausado 4 meses sin repetir trabajo ya descartado.
- Valor: Continuidad operativa y control del progreso real.
- Dificultad: baja
- Prioridad: media

8. Gestor de Investigación por Casos
- Función: Organiza cada investigación por objetivo, hipótesis, evidencia y estado.
- Problema: Notas dispersas y sin flujo claro.
- Caso real de uso: Gestionar en paralelo “abuelo desconocido” y “validación de línea paterna”.
- Valor: Orden diario y menor pérdida de contexto.
- Dificultad: baja
- Prioridad: alta

9. Tablero de Tareas de Análisis
- Función: Genera pendientes concretos desde matches sin clasificar, hipótesis abiertas y conflictos.
- Problema: No saber qué acción hacer primero.
- Caso real de uso: Entrar 2 horas por semana y ejecutar solo tareas de mayor impacto.
- Valor: Más avance por sesión de trabajo.
- Dificultad: baja
- Prioridad: alta

10. Informes Automáticos de Caso
- Función: Produce reportes listos para entregar con resultados, evidencias y próximos pasos.
- Problema: Redacción manual lenta y poco consistente.
- Caso real de uso: Entrega mensual de avances a cliente de genealogía.
- Valor: Entregable vendible y estandarizado.
- Dificultad: media
- Prioridad: media

11. Detector de Conflictos Árbol-ADN
- Función: Señala vínculos del árbol incompatibles con cM y patrón de segmentos.
- Problema: Errores de parentesco que desvían la investigación.
- Caso real de uso: Un “primo segundo” con 18 cM dispara alerta de incompatibilidad fuerte.
- Valor: Evita semanas en ramas equivocadas.
- Dificultad: media
- Prioridad: alta

12. Búsqueda Global Genealógica
- Función: Busca en una sola barra matches, personas, apellidos, lugares, notas y segmentos.
- Problema: Pérdida de tiempo navegando vistas separadas.
- Caso real de uso: Encontrar en segundos “Navarro + Sonora + chr14”.
- Valor: Acceso inmediato a evidencia dispersa.
- Dificultad: baja
- Prioridad: media

13. Deduplicación de Personas y Coincidencias
- Función: Detecta y fusiona duplicados de personas del árbol y matches importados.
- Problema: Duplicados que distorsionan ramas y métricas.
- Caso real de uso: Unificar “María L. Pérez” y “Maria Luisa Perez” en una sola persona.
- Valor: Datos limpios y análisis más confiable.
- Dificultad: media
- Prioridad: media

14. Vista de Red de Matches
- Función: Muestra un grafo de matches, clústeres y conexiones por segmentos compartidos.
- Problema: Las tablas no revelan nodos puente ni comunidades.
- Caso real de uso: Detectar un match puente entre dos clústeres no conectados.
- Valor: Descubrimiento rápido de patrones ocultos.
- Dificultad: media
- Prioridad: media

15. Priorizador Automático de Matches Prometedores
- Función: Puntúa matches según probabilidad de resolver el objetivo activo del caso.
- Problema: Tiempo invertido en coincidencias de bajo retorno.
- Caso real de uso: Escoger 20 matches de alto valor entre 600 nuevos del mes.
- Valor: Más resultados con menos horas.
- Dificultad: media
- Prioridad: alta

### TOP 7

1. Agrupación Automática de Matches por Línea
- Qué hace: Crea clústeres por kit y asigna score de cohesión a cada grupo.
- Datos que usa: Matches, shared matches, cM total, número de segmentos, apellidos y lugares.
- Qué muestra: Lista de clústeres con tamaño, cM medio, apellidos dominantes y conexiones internas.
- Acciones del usuario: Renombrar, fusionar, dividir, marcar rama probable y excluir outliers.
- Resultado: Base ordenada de grupos listos para investigación.
- Umbral mínimo de utilidad: Agrupar al menos 60% de matches en clústeres útiles en kits con más de 1.000 matches.

2. Triangulación de Segmentos 360
- Qué hace: Detecta tríos/cuartetos triangulados por tramo cromosómico y los guarda como evidencia.
- Datos que usa: Cromosoma, inicio/fin, cM, SNPs, kit objetivo y matches entre sí.
- Qué muestra: Tabla de grupos triangulados, visor por cromosoma y confianza por grupo.
- Acciones del usuario: Ajustar umbrales, incluir/excluir kits, guardar triangulación y asignar rama.
- Resultado: Confirmación sólida de grupos con ancestro común real.
- Umbral mínimo de utilidad: Detectar al menos 1 grupo triangulado válido por cada 300 matches con datos de segmento.

3. Vinculador Match-Árbol
- Qué hace: Propone top 3 conexiones probables entre match y persona/pareja del árbol.
- Datos que usa: cM, clúster, árbol, apellidos, lugares, fechas y vínculos ya confirmados.
- Qué muestra: Tarjeta de match con candidatos, score y evidencia principal.
- Acciones del usuario: Aceptar vínculo, descartar candidato, posponer y anotar decisión.
- Resultado: Matches conectados al árbol con trazabilidad.
- Umbral mínimo de utilidad: Ofrecer candidato accionable en al menos 40% de matches con datos de árbol.

4. Motor de Hipótesis de Ancestro Común
- Qué hace: Genera hipótesis MRCA y las rankea por fuerza de evidencia.
- Datos que usa: Triangulación, clústeres, cM, árbol, lugares, fechas y evidencia registrada.
- Qué muestra: Ranking de hipótesis con “a favor / en contra / faltante”.
- Acciones del usuario: Activar hipótesis, descartar, comparar hipótesis y registrar validación parcial.
- Resultado: Ruta de investigación enfocada en hipótesis concretas.
- Umbral mínimo de utilidad: Entregar al menos 2 hipótesis distinguibles para cada clúster principal.

5. Detector de Conflictos Árbol-ADN
- Qué hace: Marca relaciones del árbol incompatibles con los datos de ADN.
- Datos que usa: Parentesco declarado, cM compartidos, segmentos, triangulaciones y vínculos aceptados.
- Qué muestra: Lista de conflictos por severidad con explicación breve y vínculo afectado.
- Acciones del usuario: Confirmar conflicto, posponer, corregir vínculo y documentar motivo.
- Resultado: Menos errores de parentesco activos en los casos.
- Umbral mínimo de utilidad: Detectar y explicar al menos 90% de incompatibilidades claras en relaciones etiquetadas.

6. Priorizador Automático de Matches Prometedores
- Qué hace: Calcula score de impacto y ordena matches por valor esperado para el objetivo actual.
- Datos que usa: cM, segmento máximo, fuerza de clúster, disponibilidad de árbol, triangulación y estado del caso.
- Qué muestra: Ranking con score, motivo del score y acción recomendada.
- Acciones del usuario: Ajustar pesos, cambiar objetivo, marcar analizado y mover a seguimiento.
- Resultado: Cola de trabajo de alto retorno.
- Umbral mínimo de utilidad: Reducir al menos 30% el tiempo para encontrar matches útiles en caso nuevo.

7. Pintado Cromosómico Avanzado por Pareja Ancestral
- Qué hace: Asigna segmentos a parejas ancestrales y destaca zonas ambiguas o conflictivas.
- Datos que usa: Segmentos triangulados, matches vinculados al árbol y relaciones confirmadas.
- Qué muestra: Cromosomas pintados por color de pareja ancestral, cobertura y conflictos.
- Acciones del usuario: Reasignar segmento, bloquear asignaciones, filtrar por rama y exportar vista.
- Resultado: Mapa de cobertura ancestral del genoma analizado.
- Umbral mínimo de utilidad: Alcanzar al menos 20% de cobertura confiable en casos con familiares mínimos testeados.

### TOP 3 PARA DESARROLLO INMEDIATO

1. Agrupación Automática de Matches por Línea
- MVP: Clústeres automáticos por kit con score de cohesión y edición manual básica.
- Incluye: Generación inicial de clústeres, renombrar, fusionar/dividir, excluir outliers, guardar en caso.
- No incluye: Modo avanzado para endogamia, clústeres multi-kit, asignación automática de ancestro.
- Motivo de prioridad: Convierte listas masivas en unidades accionables y habilita casi todo el flujo posterior.
- Dependencias: Sin dependencias obligatorias.

2. Vinculador Match-Árbol
- MVP: Sugerencia de top 3 candidatos de vínculo por match con flujo de aceptar/rechazar.
- Incluye: Score por cM + clúster + apellidos/lugares, registro de decisión y estado “pendiente”.
- No incluye: Edición automática del árbol, hipótesis MRCA completas, validación documental automática.
- Motivo de prioridad: Pasa de “match suelto” a evidencia integrada en árbol desde la primera versión.
- Dependencias: Mejora mucho con clústeres del módulo de Agrupación; puede operar sin ellos en modo básico.

3. Priorizador Automático de Matches Prometedores
- MVP: Ranking de matches por objetivo del caso con score explicable y cola de trabajo.
- Incluye: Score configurable, vista de top matches, motivos del score, marcar “analizado/no analizado”.
- No incluye: Aprendizaje automático por comportamiento histórico, priorización colaborativa por equipo.
- Motivo de prioridad: Aumenta avance semanal inmediato sin exigir análisis completo de toda la base.
- Dependencias: Usa mejor datos de Agrupación y Vinculador; funcional con datos base de matches.

---

## Verificación real vs plan (auditoría 2026-04-03)

### Verificación ejecutada

- Branch actual: `main` (`HEAD` `ca2992b`)
- Divergencia: `main..radical-refactor = 0` y `radical-refactor..main = 1`
- `cargo build -q` ✅
- `cargo test -q` ✅ (sin fallos)
- Conteo actual de tests: `405` (`cargo test -- --list | grep ': test$' | wc -l`)
- Warnings de compilación/tests detectados en ejecución: `0`

### Contraste con Roadmap activo

1. Integración a `main` — **parcial avanzado**
- Estado real: el trabajo ya está en `main`; `radical-refactor` no tiene commits por delante.
- Gap contra plan: actualizar checklist/documentación para cerrar explícitamente este ítem.
- Evidencia: salida de `git branch --all` y `git rev-list --count`.

2. Cerrar warnings de tests — **completado**
- Estado real: `cargo test` sin warnings visibles.
- Evidencia: ejecución `cargo test` (sin líneas `warning:`).

3. Validar esquema único en DB real — **completado**
- Estado real: `tests/db_migrations.rs` contiene 6 tests de esquema/idempotencia/índices/recuperación.
- Evidencia: `tests/db_migrations.rs`.

4. DNA Summary enriquecido — **completado**
- Estado real: `DnaSummary` incluye `segment_count` y `segment_total_cm`; tarjeta IBD visible en resumen.
- Evidencia: `src/dna/analysis.rs` y `src/gui/views/dna_summary.rs`.

5. Matches mejorado — **parcial avanzado**
- Estado real: tabla con búsqueda, filtro, orden, paginación y panel lateral de detalle.
- Gap contra plan: no se ve filtro específico por “mayor segmento” ni inferencia nueva calculada en esta vista.
- Evidencia: `src/gui/views/dna_matches.rs`.

6. Vista de relación entre dos personas (Conexiones) — **completado**
- Estado real: muestra relación calculada, rutas y botón “Ver en árbol” con resaltado de path.
- Evidencia: `src/gui/views/connections_pair.rs`, `src/gui/views/connections_pair_helpers.rs`, `src/gui/update.rs`, `src/gui/views/tree_node_cards.rs`.

7. Estadísticas de ADN comparativas — **no iniciado**
- Estado real: no hay panel de comparación de etnicidad persona vs match en Matches.
- Evidencia: ausencia de lógica de comparación en `src/gui/views/dna_matches.rs`.

8. Análisis X-DNA — **no iniciado**
- Estado real: no hay lógica dedicada X-DNA en kinship/cromosomas.
- Evidencia: sin implementación específica en `src/dna/kinship.rs` y vistas DNA.

9. Network graph de matches — **completado (versión base)**
- Estado real: sub-tab de grafo con nodos, clusters y selección.
- Gap contra plan: sin física dinámica compleja; layout circular por clusters.
- Evidencia: `src/gui/views/dna_network_graph.rs`.

10. Firma digital de backups — **no iniciado**
- Estado real: no hay firma/hash de respaldo en flujo backup/restore de Data.
- Evidencia: `src/gui/views/data.rs`, `src/gui/views/data_io.rs`.

11. Recordatorios y auto-backup — **parcial**
- Estado real: existe panel de auto-backups y restauración confirmada.
- Gap contra plan: no hay recordatorio por inactividad de backup en N días.
- Evidencia: `src/gui/views/data.rs` (sección `render_auto_backups_section`).

### Contraste con el plan de nuevos módulos ADN

1. Triangulación de Segmentos 360 — **parcial**
- Implementado: detección de grupos triangulados + panel de visualización.
- Falta: umbrales configurables, guardar evidencia por caso, inclusión/exclusión de kits.
- Evidencia: `src/dna/kinship.rs`, `src/gui/views/dna_kinship.rs`.

2. Pintado Cromosómico Avanzado por Pareja Ancestral — **parcial**
- Implementado: pintado por `branch_key` y soporte de `ancestor_person_id` en datos.
- Falta: confianza, conflictos, reasignación manual y vista por pareja ancestral.
- Evidencia: `src/dna/analysis.rs`, `src/gui/views/dna_painter.rs`.

3. Agrupación Automática de Matches por Línea — **parcial**
- Implementado: clustering por segmentos (Leeds) + UI de clusters/red.
- Falta: edición de clústeres (renombrar/fusionar/dividir) y flujo por caso.
- Evidencia: `src/dna/clustering.rs`, `src/gui/views/dna_clustering.rs`.

4. Vinculador Match-Árbol — **no iniciado (solo base de datos auxiliar)**
- Implementado: campos `ancestor_person_id`/`branch_label` en segmentos.
- Falta: sugerencias top-N y flujo aceptar/descartar vínculo.
- Evidencia: `src/db/dna_segments.rs`, `src/dna/analysis.rs`.

5. Motor de Hipótesis de Ancestro Común — **no iniciado**
- Evidencia: sin módulo/flujo de hipótesis MRCA en vistas/estado DNA.

6. Comparador de Kits Familiares — **no iniciado**
- Evidencia: no hay UI de comparación multi-kit en vistas DNA.

7. Cronología de Evidencia — **no iniciado**
- Nota: existe timeline de vida/histórico de persona, no cronología de evidencia ADN.
- Evidencia: `src/db/timeline.rs`.

8. Gestor de Investigación por Casos — **no iniciado**
- Evidencia: no hay entidad/vista de “caso de investigación” ADN.

9. Tablero de Tareas de Análisis — **no iniciado**
- Evidencia: no hay backlog/tareas ADN en estado o vistas.

10. Informes Automáticos de Caso — **no iniciado**
- Evidencia: no existe generador de informe de caso ADN.

11. Detector de Conflictos Árbol-ADN — **no iniciado**
- Evidencia: no hay regla/visor de incompatibilidades árbol vs cM/segmentos.

12. Búsqueda Global Genealógica — **parcial**
- Implementado: búsqueda global de personas (paleta).
- Falta: búsqueda unificada de matches, segmentos, notas y lugares.
- Evidencia: `src/gui/views/global_search.rs`.

13. Deduplicación de Personas y Coincidencias — **parcial**
- Implementado: deduplicación de personas.
- Falta: deduplicación específica de coincidencias ADN (matches).
- Evidencia: `src/db/dedupe.rs`, `src/gui/views/dedupe.rs`.

14. Vista de Red entre Matches — **completado (versión base)**
- Implementado: grafo de matches por clusters con selección.
- Evidencia: `src/gui/views/dna_network_graph.rs`.

15. Priorización Automática de Matches Prometedores — **no iniciado**
- Evidencia: no existe score de prioridad por objetivo de caso.

### Estado de TOP 3 para desarrollo inmediato

1. Agrupación Automática de Matches por Línea — **parcial**
- Núcleo listo: algoritmo + visualización.
- Pendiente MVP definido: edición de clúster y persistencia de decisiones por caso.

2. Vinculador Match-Árbol — **no iniciado**
- Núcleo pendiente: motor de sugerencias y UX de validación.

3. Priorizador Automático de Matches Prometedores — **no iniciado**
- Núcleo pendiente: scoring configurable + cola accionable.
