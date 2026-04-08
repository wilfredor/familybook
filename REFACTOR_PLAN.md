# FamilyBook — Plan de Refactorización

> Generado: 2026-04-08  
> Actualizado: 2026-04-08 (auditoría extendida × 2)  
> Base: auditoría completa de 296 archivos Rust (~106k líneas)

---

## Resumen Ejecutivo

El proyecto tiene buena separación conceptual (dominio / DB / GUI), pero la implementación acumula deuda técnica significativa:

- **SQL Injection** en `dna_traits_crud.rs` y `snp_library.rs` — parámetros de usuario interpolados en SQL directamente
- **38 archivos GUI** acceden directamente a la BD (violación de capas)
- **`update.rs`** tiene 2 816 líneas y 335 ramas `match` en una sola función
- **`AppMessage`** acumula 307 variantes en un enum god-object
- **355 `unwrap()`/`expect()`** en producción; 175 `let _ =` suprimiendo errores silenciosamente
- **Sin transacciones atómicas** en operaciones de sync multi-paso (`sync/queue.rs`)
- **2 000 `.clone()`** en 169 archivos — especialmente grave en paths de renderizado
- Vistas superponen responsabilidades: layout + lógica de negocio + persistencia
- Sin biblioteca de componentes de formulario reutilizable
- Sin DTOs de dominio: el dominio importa tipos de BD directamente
- Sin connection pooling — cada operación abre conexión nueva
- Sin módulo de constantes — números mágicos dispersos en ~10 ubicaciones
- **i18n incompleto** — módulo `i18n` existe pero `info.rs:table_label()` lo bypasea con strings hardcodeadas
- **Datos hg38 duplicados** — centrómeros definidos en `dna_chr_browser.rs` Y `dna_markers.rs`
- **Sistema de migraciones caótico** — `SCHEMA_VERSION=21` pero código referencia "Fase 31"; tablas definidas dos veces
- **Sin crash reporting** — sin visibilidad de errores en producción
- **Cargo.toml** — dependencias faltantes para calidad (tracing, mime_guess, proptest)

---

## Vulnerabilidades de Seguridad — CRÍTICO

### SQL Injection

**Severidad: CRÍTICA** — compromiso directo de la base de datos posible.

**`src/db/dna_traits_crud.rs:48-50`**
```rust
// VULNERABLE — input de usuario interpolado en SQL sin escapar
let pat = format!("%{filter}%");
let where_clause =
    format!("WHERE rsid LIKE '{pat}' OR trait_name LIKE '{pat}' OR effect LIKE '{pat}'");
```
Input `' OR '1'='1` devuelve todos los registros ignorando el filtro.

**`src/db/snp_library.rs:58-59`**  
Parámetro `category` concatenado en SQL string. El reemplazo de string usado es insuficiente.

**`src/db/events.rs:84`** y **`src/db/status.rs:208,218`**  
Nombres de tabla interpolados con `format!()` — no parametrizables con `?`, pero deben validarse contra whitelist.

**Solución inmediata:**
```rust
// Parámetros siempre con ? y bind
let sql = "SELECT * FROM dna_traits WHERE rsid LIKE ?1 OR trait_name LIKE ?1";
stmt.query([format!("%{filter}%")])?
```

Para nombres de tabla: validar contra whitelist antes de interpolar.

### Unsafe en entorno de tests

`src/gui/fs_config.rs:335,343,353,357` usa `unsafe { std::env::set_var() }` para manipular variables de entorno en tests. Esto causa polución entre tests paralelos si el guard no hace drop correctamente.

**Solución:** `std::env::set_var` requiere unsafe en Rust 2024 por ser inherentemente no thread-safe. Reemplazar con variables de entorno por thread usando `std::thread_local!` o un harness de test dedicado.

---

## Cargo.toml — Dependencias y Configuración

### Edition posiblemente incorrecta

`Cargo.toml:4` declara `edition = "2024"`. En Rust estable, las ediciones válidas son 2015, 2018, 2021. Si compila, es porque se usa un toolchain nightly que la acepta como edición futura. Esto puede romper en versiones estables o CI con versión distinta de Rust.

**Acción:** Verificar si el proyecto requiere nightly; documentarlo explícitamente en README. Si no requiere nightly, cambiar a `edition = "2021"`.

### Dependencias faltantes — calidad y rendimiento

| Crate | Propósito | Justificación |
|-------|-----------|---------------|
| `deadpool-sqlite` | Connection pooling | Requerido por F5.1 — sin esto cada operación abre una conexión nueva |
| `tracing` + `tracing-subscriber` | Logging estructurado async | Reemplaza `log` + `env_logger`; mejor para contextos async |
| `mime_guess` | Detección de MIME types | Actualmente en `src/db/media_items.rs` los tipos están hardcodeados |
| `proptest` (dev) | Property-based testing | Requerido por F6.4 — tests para algoritmos DNA |

### Dependencias a revisar

- `gpui = "0.2.2"` — pinado a patch version exacto, inusual. Si GPUI tiene actualizaciones de seguridad o bugfixes, no se recibirán. Revisar si hay razón para el pin o si se puede usar `"0.2"`.
- `sevenz-rust` (feature opcional) — verificar que se usa realmente en producción y no solo en código comentado.

---

## Sistema de Migraciones — Problemas

### SCHEMA_VERSION vs numeración de Fases

`src/db/migrations.rs:11` declara `SCHEMA_VERSION = 21` pero los comentarios internos referencian "Fase 22", "Fase 24", "Fase 31". Esto crea confusión:

- ¿Qué número identifica el schema real?
- ¿Cuántas migraciones han corrido?
- Un contribuidor nuevo no puede determinar el estado actual del schema leyendo el código

**Solución:** Usar un solo sistema de versionado. Opciones:
1. Mantener `SCHEMA_VERSION` numérico lineal, eliminar referencias a "Fase" en migrations.rs
2. O hacer `SCHEMA_VERSION = 31` para que coincida con la fase actual

### Tablas definidas en dos lugares

Las tablas `research_cases`, `case_matches`, `dna_conflicts`, `mrca_hypotheses`, `places` aparecen:
1. En `SCHEMA_SQL` (definición canónica)
2. En bloques idempotentes `CREATE TABLE IF NOT EXISTS` separados (líneas 97–206)

Esto crea riesgo de divergencia: si se modifica una definición se puede olvidar la otra.

**Solución:** Una sola fuente de verdad en `SCHEMA_SQL`. Los bloques idempotentes solo para `ALTER TABLE ADD COLUMN` (agregar columnas a tablas ya existentes en deployments viejos).

### Sin rollback capability

Las migraciones son append-only. No existe sistema de down-migrations. Si una migración mala llega a producción, el único recurso es restaurar backup.

**Mejora recomendada:** Documentar esta limitación explícitamente. Para el futuro, considerar un sistema de migraciones más robusto como `refinery` o `sqlx migrate`.

### ALTER TABLE silenciados

Líneas 54, 55, 61, 121, 122, 124, 126, 128, 132, 137, 141, 174, 191, 192, 209, 213, 223, 224 usan `let _ = tx.execute_batch(...)` para silenciar errores de `ALTER TABLE`. Si una columna ya existe, el error "duplicate column" se ignora — esto es correcto para idempotencia. Pero si el error es otro (nombre de tabla incorrecto, permisos, corrupción), también se ignora.

**Mejora:** Filtrar solo `SqliteFailure` con código `SQLITE_ERROR` + mensaje "duplicate column":
```rust
match tx.execute_batch("ALTER TABLE foo ADD COLUMN bar TEXT") {
    Ok(_) => {},
    Err(e) if e.to_string().contains("duplicate column") => {},
    Err(e) => return Err(e.into()),
}
```

---

## Archivos Más Problemáticos

| # | Archivo | Líneas | Problemas principales |
|---|---------|--------|-----------------------|
| 1 | `src/gui/update.rs` | 2 816 | God dispatcher: 335 match-arms, mutación de estado + efectos colaterales mezclados |
| 2 | `src/gui/views/tree_fan.rs` | 2 470 | Geometría + renderizado + caché SVG + interacción en un solo archivo; 31+ clones en path de paint |
| 3 | `src/gui/views/explorer_panels.rs` | 1 823 | 12+ funciones render (~bio, timeline, notas, fuentes, media, descendientes) sin separación |
| 4 | `src/gui/views/dna_markers.rs` | 1 788 | Visualización + filtrado + paginación + ordenamiento mezclados; datos hg38 duplicados |
| 5 | `src/gui/views/tree_layout.rs` | 1 738 | Motor de posicionamiento acoplado al renderizado |
| 6 | `src/gui/views/dna_matches.rs` | 1 703 | Filtrado + ordenamiento + paginación + tree-linking + queue en una vista |
| 7 | `src/gui/book_dna_ops.rs` | 1 540 | Generación de libro + operaciones DNA: sin cohesión; dos dominios distintos |
| 8 | `src/gui/views/tree_canvas.rs` | 1 573 | Geometría de brackets + render + interacción mezclados; constantes geométricas definidas dentro de condicionales |
| 9 | `src/gui/messages/mod.rs` | 1 161 | 307 variantes; navegación, UI, persistencia y dominio sin clasificar |
| 10 | `src/gui/mod.rs` | 870 | `GpuiRoot` con 71 campos; estado UI + negocio + persistencia mezclado |
| 11 | `src/gui/views/info.rs` | 891 | 8 responsabilidades: chart canvas + stats DB + analytics + i18n bypass + componentes UI inline |
| 12 | `src/gui/state/dna_state.rs` | 591 | 166 campos en 3 structs acoplados; sin límites claros de dominio |

---

## Manejo de Errores — Análisis

### `.unwrap()` / `.expect()` en producción

**355 instancias en 76 archivos** — crashes en producción ante datos inesperados.

Ubicaciones de alto riesgo:

| Archivo | Línea | Problema |
|---------|-------|---------|
| `src/gui/views/tree_fan.rs` | 1958, 2171, 2176 | `.unwrap()` en `words.pop()` y operaciones de vector |
| `src/gui/fs_config.rs` | 323, 391, 465 | `.unwrap()` en locks Mutex y conversiones de path |
| `src/gui/views/tree_layout.rs` | 347, 1544–1556 | `.unwrap()` en remoción de HashMap |
| `src/dna/mrca.rs` | 290 | `.unwrap()` en `partial_cmp()` sin manejo de NaN |
| `src/dna/roh.rs` | 255 | `.unwrap()` en deque vacío sin bounds check |

### `let _ =` — Supresión silenciosa de errores

**175 instancias en 48 archivos.** Operaciones fallidas ignoradas completamente.

- `src/db/migrations.rs` — 25 instancias (aceptable para migraciones idempotentes)
- `src/gui/update.rs` — 17 instancias en manejadores de mensajes
- `src/sync/queue.rs` — 7 instancias en contexto async

**Solución:** Usar `anyhow::Result` / `thiserror` consistentemente; loggear errores en lugar de silenciarlos.

---

## Async / Concurrencia — Problemas

### Cancelación de tareas incompleta

- `src/gui/sync_worker.rs:63` — Cancellation tokens creados pero no chequeados en paths de error
- Sin cleanup al cancelar tareas pendientes

### Deadlocks potenciales

- `src/domain/repositories.rs:251–342` — múltiples `.lock().unwrap()` en secuencia sin timeout
- `src/gui/fs_config.rs:323` — lock anidado posible con `LOCK.get_or_init(|| Mutex::new(())).lock()`

### Retry sin backoff exponencial

```rust
// src/sync/familysearch.rs:8-9  — ACTUAL
const RETRY_ATTEMPTS: usize = 3;
const RETRY_DELAY: Duration = Duration::from_secs(1);  // fijo
```

Debe usar backoff exponencial con jitter para evitar thundering herd:
```rust
let delay = Duration::from_millis(100 * 2_u64.pow(attempt) + rand_jitter());
```

### Operaciones multi-paso sin transacción

`src/sync/queue.rs:64-115` ejecuta 6+ funciones DB en secuencia sin atomicidad:
```
start_sync_run() → mark_queue_*() → persist_bundle() → finalize_sync_run()
```
Si cualquier paso falla, la BD queda en estado inconsistente.

---

## Rendimiento — Clone y Allocations

### Clones en path de renderizado (`tree_fan.rs`)

31+ `.clone()` en `tree_fan.rs` (líneas 1958, 2171, 2176, 2230, 2235, 2429, 2441).  
`FanChartGeometry` contiene `Vec<FanSectorGeometry>` con múltiples `String` — clonado durante layout y paint.

**Impacto:** O(n×m) allocations donde n=ancestros, m=hermanos por ancestro.  
**Solución:** `Arc<FanChartGeometry>` — clone de puntero, no de datos.

### Clones en operaciones async (`book_dna_ops.rs`)

`person_id` y `db_path` clonados 5+ veces en 83 líneas:
```rust
let pid = person_id.clone();  // líneas 11,12,72,164...
```
**Solución:** `Arc<str>` para IDs de persona.

### PersonDetail carga completa siempre

`src/db/person_detail/mod.rs` carga todas las relaciones, eventos, timeline y media de una persona aunque solo se muestre bio.  
**Solución:** lazy loading por sección con cache invalidation.

### Sin connection pooling

Cada operación abre y cierra conexión SQLite nueva (38 archivos GUI + `src/sync/queue.rs`).  
**Solución:** `r2d2` o `deadpool-sqlite` con pool de 4–8 conexiones.

---

## Duplicación en Módulo DNA

### Tablas de relaciones duplicadas

- `src/dna/kinship.rs:30-73` — `RELATIONSHIP_TIERS` const
- `src/dna/relationship_calc.rs:43-299` — `RELATIONSHIPS` const

Mismos datos con rangos parcialmente solapados → inconsistencias posibles.

### Cálculo de score duplicado

- `src/dna/match_scorer.rs` — algoritmo de scoring
- `src/gui/views/dna_matches.rs:18-47` — lógica de color badge que replica reglas de scoring

**Solución:** `src/dna/scoring.rs` como única fuente de verdad para scores y colores.

### Datos de referencia hg38 duplicados

`src/gui/views/dna_chr_browser.rs:13-45` declara:
```rust
const CHROMS: [&str; 23] = [...]
const CEN: [(f32, f32, f32); 23] = [...]  // centrómeros hg38
```

El comentario en línea 13 dice explícitamente _"duplicated from dna_markers for independence"_ — deuda técnica auto-documentada.

Adicionalmente, los umbrales cM para colores de relación están hardcodeados en `dna_chr_browser.rs:50-60`:
```rust
c if c >= 2300 => 0xEF4444,   // debería venir de dna::kinship::RELATIONSHIP_TIERS
c if c >= 1750 => 0xF97316,
```

**Solución:** `src/dna/reference_data.rs` como única fuente:
```rust
pub const CHROMS: [&str; 23] = [...];
pub const CENTROMERES_HG38: [(f32, f32, f32); 23] = [...];  // (start, center, end) Mbp
```
Ambas vistas importan desde aquí. Los umbrales cM se mueven a `src/dna/scoring.rs`.

---

## Internacionalización — Integración Parcial

El módulo `i18n` existe y es usado en la mayoría de vistas con `i18n::t(self.lang)`. Sin embargo, `src/gui/views/info.rs` contiene la función `table_label()` (líneas 44–58) que bypasea completamente el sistema:

```rust
fn table_label(key: &str) -> &'static str {
    match key {
        "persons"       => "Personas",      // hardcodeado en español
        "relationships" => "Relaciones",
        "person_notes"  => "Notas",
        // ...
    }
}
```

Cualquier nueva etiqueta debe agregarse manualmente aquí Y en la estructura de traducciones, rompiendo el principio DRY.

**Problema adicional:** Sin i18n completo, no hay soporte real para inglés u otros idiomas aunque el módulo lo prevé.

**Solución:** Registrar todas las claves en el sistema `i18n` existente. Crear macro `t!(key, lang)` para acceso typesafe:
```rust
// Antes
"Personas"

// Después
t!("label.persons", self.lang)
```

---

## Logging — Prints en Producción

16 archivos usan `println!`/`eprintln!`/`dbg!` en lugar de macros `log::`:

- `src/gui/mod.rs:820` — `eprintln!` en contexto de renderizado de modal
- `src/gui/views/tree_fan.rs` — múltiples debug outputs
- `src/sync/snpedia_download.rs:2` — `println!/dbg!`
- `src/dna/analysis.rs:22` — logging de debug

**Impacto:** Salida no suprimible en producción; sin niveles de log; stderr siempre activo.  
**Solución:** Reemplazar con `log::error!`, `log::debug!`, `log::trace!`; agregar `env_logger` o `tracing`.

---

## Números Mágicos — Sin Módulo de Constantes

Valores hardcodeados sin fuente de verdad única:

| Archivo | Valor | Uso |
|---------|-------|-----|
| `src/main.rs:15-16` | `20`, `6*60*60` | Timing de backups (segundos) |
| `src/gui/mod.rs:27-35` | Varios | `NODE_RADIUS`, `H_SPACING`, `V_SPACING` |
| `src/gui/views/dna_matches.rs:14` | `50` | Tamaño de página |
| `src/gui/book_dna_ops.rs:68,79,86,130` | `100,80,80,40` | Cuatro tamaños de página distintos |
| `src/sync/familysearch.rs:8-9` | `3`, `1s` | Intentos de retry y delay |

El valor `80` aparece 4 veces con significados distintos.

**Solución:** `src/config/constants.rs` con todas las constantes documentadas.

---

## Lint / Clippy — Supresiones Cuestionables

24 instancias de `#[allow(...)]` — algunas ocultan problemas reales:

- `src/gui/mod.rs:2` — `#[allow(clippy::unwrap_used, clippy::expect_used)]` a nivel de módulo entero
- `src/dna/analysis.rs` — `#[allow(clippy::struct_excessive_bools)]` en `DnaSummary` (8 campos bool)
- `src/db/book/builder.rs` — múltiples allows sugieren problemas de diseño

24 archivos adicionales con `#[allow(dead_code)]` o `#[allow(unused)]`.

---

## Cobertura de Tests — Gaps Críticos

Módulos sin tests o con cobertura mínima:

| Módulo | Tests | Riesgo |
|--------|-------|--------|
| `src/gui/` | Casi ninguno (complejidad GPUI) | Alto — lógica de negocio mezclada |
| `src/sync/oauth.rs` | Solo mocks | Alto — flujo crítico de autenticación |
| `src/dna/clustering.rs` | Desconocido | Alto — algoritmo de triangulación complejo |
| `src/dna/mrca.rs` | Desconocido | Alto — `.unwrap()` en línea 290 sin test |
| `src/sync/snpedia_download.rs` | Desconocido | Medio — API externa |

**Problemas en infrastructure de tests:**
- Cada test abre BD en memoria redundantemente — sin fixtures compartidos
- Sin property-based testing (considerar `proptest`) para cálculos de relación DNA
- Sin test para flujo completo de mensaje crítico

---

## Problemas Arquitectónicos

### 1. Violación de Capas — GUI → BD Directa

38 archivos en `src/gui/` llaman `db::open_connection()` o `spawn_blocking` con queries directas.

```
GUI (views / ops) ──✗──► db::open_connection()
                           db::people::*, db::dna::*, etc.
```

**Debe ser:**
```
GUI ──► RepositoryTrait ──► SqliteRepository ──► DB
```

Archivos con mayor violación:
- `src/gui/person_edit_ops.rs` — fetch directo en `begin_person_edit()`
- `src/gui/backup_import_ops.rs` — llama `db::metadata::get/set()` inline
- `src/gui/dna_ops.rs` — abre conexión y hace upsert de segmentos DNA en el handler

### 2. Dominio importa tipos de BD

```rust
// src/domain/repositories.rs — VIOLACIÓN DIP
use crate::db::events::HistoricalEvent;
use crate::db::people::PersonRow;
use crate::db::relationships::RelationshipRow;
```

El dominio debe definir sus propios DTOs; la BD mapea hacia/desde ellos.

### 3. Lógica de Negocio en Capa GUI

- `src/gui/tree_expansion.rs` (897 líneas) ejecuta queries para expandir nodos — debería ser lógica de dominio
- `src/gui/person_edit_ops.rs` valida + persiste sin pasar por servicio de dominio
- Sin separación: **UI state** (scroll, foco) / **App state** (persona activa) / **Business state** (cambios sin guardar)

---

## Violaciones SOLID

### S — Principio de Responsabilidad Única

| Archivo | Violación |
|---------|-----------|
| `update.rs` | Routing + mutación + efectos colaterales + coordinación async |
| `explorer_panels.rs` | Renderiza 12 secciones distintas |
| `dna_state.rs` | Estado de matches + cromosomas + análisis + hipótesis |
| `book_dna_ops.rs` | Generación de libro Y operaciones DNA |

### O — Principio Abierto/Cerrado

Agregar cualquier mensaje nuevo requiere cambios en **4–5 archivos fijos**:
1. Variante en `AppMessage`
2. Rama en `update.rs`
3. Método en `GpuiRoot`
4. Actualización de test utilities

No hay punto de extensión; todo es modificación.

### D — Principio de Inversión de Dependencias

- `GpuiRoot` depende de `db::` directamente (38 archivos)
- GUI depende de `sync::familysearch::FamilySearchClient` concreto
- Vistas importan `messages::*` directamente → acoplamiento vista-mensaje

---

## Controles de Formulario GPUI — Anti-patrones

Basado en cómo Zed implementa sus componentes UI:

### Problemas Encontrados

**1. Input custom de 509 líneas**  
`src/gui/input.rs` reimplementa manejo de foco, clipboard y validación que GPUI ya provee.

**2. Estado de formulario como entidades separadas**  
`explorer_state.rs` almacena 12 `Entity<GpuiTextInput>` independientes:
```rust
pub input_name: Entity<GpuiTextInput>,
pub input_given_name: Entity<GpuiTextInput>,
pub input_surname: Entity<GpuiTextInput>,
pub input_birth_date: Entity<GpuiTextInput>,
// ... 8 más
```
Sin abstracción de formulario; cada campo se actualiza individualmente.

**3. Sin componentes reutilizables**  
`person_form.rs` (387 líneas) construye formulario manualmente con ~200 líneas de layout inline.  
Los 5 archivos `person_form*.rs` suman 1 451 líneas para lo que debería ser ~400.

**4. Sin datepicker / input enmascarado**  
Fechas de nacimiento/muerte son texto libre con validación post-submit.

**5. Checkbox sin componente abstracto**  
Toggle manual en `forms.rs:110`; lógica duplicada para Win95 theme.

### Cómo lo hace Zed (patrón a seguir)

Zed usa:
- `Button` component con variantes (ghost, filled, outlined)
- `Checkbox` con estado controlado y label vinculada
- `TextInput` con tipos de validación declarativos
- Composición por builder chain
- Tokens de estilo centralizados, no inline

**FamilyBook debe crear `src/gui/components/`** con estos patrones.

---

## Estado README Actual

El `README.md` tiene 66 líneas y cubre solo:
- Lista de features (bien)
- Links de descarga por plataforma (bien)
- Verificación SHA256 (bien)

**Falta completamente:**
- Instrucciones de build desde fuente
- Versión mínima de Rust requerida
- Dependencias del sistema (libsqlite, etc.)
- Overview de arquitectura
- Guía de contribución
- Descripción de módulos (`src/gui`, `src/db`, `src/dna`, `src/domain`)
- Variables de entorno / configuración
- Roadmap / estado del proyecto

---

## Plan de Refactorización por Fases

### Fase 0 — Seguridad Inmediata (CRÍTICO — hacer antes que todo)

**F0.1 — Corregir SQL Injection**

```rust
// dna_traits_crud.rs — ANTES (vulnerable)
format!("WHERE rsid LIKE '{pat}' OR trait_name LIKE '{pat}'")

// DESPUÉS (seguro)
let sql = "SELECT * FROM dna_traits WHERE rsid LIKE ?1 OR trait_name LIKE ?1 OR effect LIKE ?1";
conn.prepare(sql)?.query([format!("%{filter}%")])?
```

Archivos a corregir: `src/db/dna_traits_crud.rs`, `src/db/snp_library.rs`, `src/db/events.rs`, `src/db/status.rs`  
Esfuerzo: 1 día — no requiere refactor estructural.

**F0.2 — Transacciones atómicas en sync**

`src/sync/queue.rs` — envolver secuencia de 6 operaciones en `conn.execute("BEGIN")?`:
```rust
conn.execute("BEGIN IMMEDIATE")?;
start_sync_run(...)?;
mark_queue_items(...)?;
persist_bundle(...)?;
finalize_sync_run(...)?;
conn.execute("COMMIT")?;
```

Esfuerzo: 2 días.

### Fase 1 — Cimentación (Alto impacto, esfuerzo medio)

**F1.1 — Capa de repositorios entre GUI y BD**

Crear `src/gui/services/` con implementaciones que envuelvan el acceso a BD:

```
src/
└── application/
    ├── person_service.rs     ← use-cases de persona
    ├── dna_service.rs        ← use-cases DNA
    └── ...
```

- Actualizar los 38 archivos `*_ops.rs` para usar traits
- Impacto: aísla BD, habilita tests sin BD real
- Archivos: todos `src/gui/*_ops.rs`

**F1.2 — DTOs de dominio puros**

```rust
// src/domain/model.rs  — NUEVO
pub struct PersonData { pub id: String, pub name: String, ... }
pub struct RelationshipData { ... }

// src/db/mappers.rs  — NUEVO
impl From<PersonRow> for PersonData { ... }
```

- `src/domain/repositories.rs` retorna `PersonData`, no `PersonRow`
- Archivos: `src/domain/repositories.rs`, nuevo `src/db/mappers.rs`

**F1.3 — Descomponer `update.rs`**

Extraer sub-dispatchers por dominio:

```rust
// update.rs  (queda como router ~200 líneas)
match msg {
    AppMessage::Explorer(m) => self.handle_explorer(m, cx),
    AppMessage::Dna(m)      => self.handle_dna(m, cx),
    AppMessage::Tree(m)     => self.handle_tree(m, cx),
    AppMessage::Sync(m)     => self.handle_sync(m, cx),
    ...
}
```

Nuevos archivos:
- `src/gui/update_explorer.rs`
- `src/gui/update_dna.rs`
- `src/gui/update_tree.rs`
- `src/gui/update_sync.rs`

Cada dispatcher < 400 líneas; estado por getter, no acceso directo.

**F1.4 — Unificar sistema de migraciones**

- Eliminar definiciones duplicadas de tablas: `SCHEMA_SQL` es la única fuente de verdad
- Reemplazar `let _ = tx.execute_batch(...)` por manejo explícito que ignore solo "duplicate column":
  ```rust
  fn add_column_if_missing(tx: &Transaction, sql: &str) -> rusqlite::Result<()> {
      match tx.execute_batch(sql) {
          Ok(_) => Ok(()),
          Err(e) if e.to_string().contains("duplicate column") => Ok(()),
          Err(e) => Err(e),
      }
  }
  ```
- Sincronizar `SCHEMA_VERSION` con el número real de migraciones aplicadas
- Eliminar referencias a "Fase N" en migrations.rs — usar solo números de versión

---

### Fase 2 — Estado (Impacto medio, esfuerzo medio)

**F2.1 — Descomponer `dna_state.rs` (591 líneas → 4 archivos)**

```
src/gui/state/
├── dna_matches_state.rs     (23 campos de MatchesUiState)
├── dna_chromosomes_state.rs (15 campos de ChromosomesUiState)
├── dna_analysis_state.rs    (clustering, kinship, ROH, hipótesis)
└── dna_state.rs             (DnaViewState: solo tab activo + refs)
```

**F2.2 — Separar UI state de business state en `GpuiRoot`**

```rust
// Actual: GpuiRoot.people_list_width (UI) junto a GpuiRoot.root_person_id (negocio)
// Propuesto:
pub struct LayoutState {
    pub people_list_width: f32,
    pub people_list_resizing: bool,
    ...
}
pub struct AppState {
    pub root_person_id: Option<String>,
    pub active_view: View,
    ...
}
```

**F2.3 — Patrón comando para `AppMessage`**

Reducir 307 variantes mediante categorías estrictas:

```rust
pub enum AppMessage {
    Nav(NavCmd),       // cambios de vista / navegación
    Edit(EditCmd),     // mutaciones de datos
    Query(QueryCmd),   // lectura / filtros
    Sync(SyncCmd),     // operaciones de red
    Ui(UiCmd),         // estado puro de UI (scroll, resize)
}
```

---

### Fase 3 — Biblioteca de Componentes UI (Impacto medio, esfuerzo alto)

**F3.1 — `src/gui/components/form/`**

```
src/gui/components/
├── form/
│   ├── mod.rs          Form<T> builder
│   ├── field.rs        FormField<T> genérico con label + error
│   ├── text_input.rs   Reemplaza GpuiTextInput custom (509 líneas → ~150)
│   ├── date_input.rs   Input con máscara YYYY-MM-DD
│   ├── checkbox.rs     Checkbox + label vinculada
│   └── select.rs       Dropdown / combo
├── button.rs           Button con variantes (primary, ghost, danger)
├── badge.rs            Badge de conteo
└── panel.rs            Panel plegable con header
```

`person_form*.rs` (1 451 líneas) → ~400 líneas usando builder:

```rust
Form::new()
    .section("Datos básicos", |s| s
        .field("Nombre", &mut state.name, FormField::text().required())
        .field("Apellido", &mut state.surname, FormField::text())
        .field("Nacimiento", &mut state.birth_date, FormField::date())
    )
    .section("Datos adicionales", |s| s
        .field("Lugar nacimiento", &mut state.birth_place, FormField::text())
    )
    .render(cx)
```

**F3.2 — Dividir `explorer_panels.rs` (1 823 líneas)**

```
src/gui/views/
├── explorer_bio_panel.rs        (~200 líneas)
├── explorer_timeline_panel.rs   (~200 líneas)
├── explorer_notes_panel.rs      (~150 líneas)
├── explorer_sources_panel.rs    (~200 líneas)
├── explorer_media_panel.rs      (~150 líneas)
└── explorer_descendants_panel.rs (~150 líneas)
```

Cada panel: función `render_*_panel()` pura, sin efectos colaterales.

---

### Fase 4 — Vistas Grandes (Impacto medio, esfuerzo alto)

**F4.1 — Dividir `tree_fan.rs` (2 470 líneas)**

```
src/gui/views/tree_fan/
├── mod.rs             Orchestrator (~200 líneas)
├── geometry.rs        Cálculos geométricos puros (~500 líneas) — testeable sin GPUI
├── renderer.rs        Pintura en canvas (~700 líneas)
├── labels.rs          Generación SVG de etiquetas (~400 líneas)
├── interaction.rs     Mouse, zoom, drag (~300 líneas)
└── cache.rs           Caché SVG / sprites (~200 líneas)
```

`geometry.rs` debe tener unit tests sin dependencia de GPUI.

**F4.2 — Dividir `dna_matches.rs` (1 703 líneas)**

```
src/gui/views/
├── dna_matches_table.rs     (~400 líneas) tabla principal
├── dna_matches_filter.rs    (~200 líneas) UI de filtros
├── dna_matches_painter.rs   (~250 líneas) chromosome painter overlay
└── dna_tree_link_panel.rs   (~300 líneas) panel de vinculación al árbol
```

**F4.3 — Separar `book_dna_ops.rs` (1 540 líneas)**

```
src/gui/
├── book_ops.rs     (~800 líneas) generación de libro
└── dna_ops.rs      (~700 líneas) operaciones DNA — ya existe, mover lógica aquí
```

**F4.4 — Dividir `dna_markers.rs` (1 788 líneas)**

```
src/gui/views/dna_markers/
├── mod.rs           (~150 líneas) — orchestrator
├── painter.rs       (~500 líneas) — renderizado de marcadores en canvas
├── filter.rs        (~200 líneas) — UI de filtros y paginación
└── snp_table.rs     (~400 líneas) — tabla SNPs con sorting
```
Los datos hg38 (centrómeros, bandas) se mueven a `src/dna/reference_data.rs` (ver F5.7).

**F4.5 — Dividir `info.rs` (891 líneas)**

```
src/gui/views/
├── info_dashboard.rs    (~200 líneas) — render principal, stat cards
├── info_chart.rs        (~150 líneas) — canvas chart décadas de nacimiento
├── info_extended.rs     (~300 líneas) — geografía, longevidad, apellidos
└── info_analytics.rs    (~150 líneas) — agregación de datos, format_count()
```
`table_label()` se elimina; reemplazada por sistema `i18n` (ver F5.8).

**F4.6 — Dividir `tree_canvas.rs` (1 573 líneas)**

```
src/gui/views/tree_canvas/
├── mod.rs           (~150 líneas) — orchestrator
├── geometry.rs      (~400 líneas) — bracket routing, edge bundling — puras, testeables sin GPUI
├── renderer.rs      (~600 líneas) — paint canvas
└── interaction.rs   (~250 líneas) — mouse, drag, viewport
```
Constantes geométricas (`EDGE_OVERLAP_BUFFER_PX`, `EDGE_LAYER_GAP_PX`, etc.) → `src/config/constants.rs` a nivel de módulo, no dentro de bloques condicionales.

---

### Fase 5 — Calidad y Rendimiento (Impacto medio, esfuerzo medio)

**F5.1 — Connection Pooling**

Reemplazar `db::open_connection()` por pool centralizado:
```rust
// src/db/pool.rs — NUEVO
use deadpool_sqlite::{Config, Pool, Runtime};

pub fn create_pool(db_path: &str) -> Pool {
    Config::new(db_path).create_pool(Runtime::Tokio1).unwrap()
}
```
Reducir overhead de conexión; 38 archivos beneficiados.

**F5.2 — Módulo de Constantes**

```rust
// src/config/constants.rs — NUEVO
pub const BACKUP_INTERVAL_SECS: u64 = 6 * 60 * 60;
pub const BACKUP_WARNING_DAYS: u32 = 7;
pub const DNA_PAGE_SIZE: usize = 50;
pub const SYNC_RETRY_ATTEMPTS: usize = 3;
pub const TREE_NODE_RADIUS: f32 = 24.0;
pub const TREE_H_SPACING: f32 = 160.0;
pub const TREE_V_SPACING: f32 = 100.0;
```

**F5.3 — Logging unificado**

Reemplazar 16 archivos con `println!`/`eprintln!`/`dbg!`:
```rust
// Antes
eprintln!("Error rendering modal: {err}");

// Después
log::error!("Error rendering modal: {err}");
```

Agregar `tracing` o `env_logger` en `main.rs`. Niveles: `ERROR` en prod, `DEBUG` con `RUST_LOG=debug`.

**F5.4 — `Arc<T>` en paths de renderizado**

Reemplazar clones costosos en `tree_fan.rs`:
```rust
// Antes: FanChartGeometry clonado O(n*m) veces
let sector = self.geometry.sectors[i].clone();

// Después: Arc — clone de puntero
let geometry: Arc<FanChartGeometry> = Arc::clone(&self.geometry);
```

**F5.5 — Retry con backoff exponencial**

```rust
// src/sync/retry.rs — NUEVO
pub async fn with_retry<F, T, E>(attempts: usize, f: F) -> Result<T, E>
where F: Fn() -> Future<Output = Result<T, E>>
{
    for attempt in 0..attempts {
        match f().await {
            Ok(v) => return Ok(v),
            Err(e) if attempt + 1 < attempts => {
                let delay = 100 * 2_u64.pow(attempt as u32);
                let jitter = rand::random::<u64>() % 50;
                tokio::time::sleep(Duration::from_millis(delay + jitter)).await;
            }
            Err(e) => return Err(e),
        }
    }
    unreachable!()
}
```

**F5.6 — Deduplicar lógica DNA scoring**

Crear `src/dna/scoring.rs`:
- Mover `RELATIONSHIP_TIERS` de `kinship.rs` aquí
- Fusionar con `RELATIONSHIPS` de `relationship_calc.rs` — única tabla
- `dna_matches.rs` importa colores de scoring desde aquí, no duplica

**F5.7 — Consolidar datos de referencia genómica**

```rust
// src/dna/reference_data.rs — NUEVO
/// Nombres de cromosomas (1-22, X)
pub const CHROMS: [&str; 23] = ["1","2","3",...,"22","X"];

/// Posiciones de centrómeros hg38 en Mbp (start, center, end)
pub const CENTROMERES_HG38: [(f32, f32, f32); 23] = [
    (121.5, 123.0, 125.0),  // chr1
    // ...
];
```

Eliminar duplicado en `dna_chr_browser.rs:13-45` y `dna_markers.rs`. Un solo `use crate::dna::reference_data::*` en ambas vistas.

**F5.8 — Completar integración i18n**

1. Agregar claves faltantes a la estructura de traducciones existente
2. Eliminar `table_label()` de `info.rs`
3. Crear macro de acceso tipado:
   ```rust
   // src/i18n/macros.rs
   macro_rules! t {
       ($key:expr, $lang:expr) => { $lang.get($key).unwrap_or($key) }
   }
   ```
4. Todas las vistas usan `t!("key", self.lang)` — sin strings hardcodeadas en español

**F5.9 — Configurar Tokio runtime y agregar dependencias faltantes**

```toml
# Cargo.toml — agregar
[dependencies]
deadpool-sqlite = "0.9"
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter"] }
mime_guess = "2"

[dev-dependencies]
proptest = "1"
```

```rust
// main.rs — configurar runtime
tokio::runtime::Builder::new_multi_thread()
    .worker_threads(4)
    .thread_name("familybook-worker")
    .enable_all()
    .build()?
    .block_on(run_app())
```

Reemplazar `env_logger` por `tracing_subscriber` para logging estructurado async-aware.

### Fase 6 — Documentación y Tests (Impacto bajo, esfuerzo bajo)

**F6.1 — Mejorar README**

Secciones a agregar:
- **Build desde fuente**: `cargo build --release`, Rust mínimo 1.80+, deps del sistema
- **Arquitectura**: diagrama de capas domain → application → infrastructure → GUI
- **Módulos**: descripción de `src/gui`, `src/db`, `src/dna`, `src/domain`, `src/sync`
- **Contribuir**: convenciones de código, proceso de PR
- **Variables de entorno**: `FAMILYBOOK_DB_PATH`, `FAMILYBOOK_LOG_LEVEL`
- **Seguridad**: cómo reportar vulnerabilidades

**F6.2 — Tests de integración para mensajes críticos**

```
SelectPerson → carga detalle → actualiza UI
SavePersonEdit → valida → persiste → refresca
ImportDna → parsea → almacena → refresca vista DNA
```

**F6.3 — Fixtures de test compartidos**

```rust
// tests/common/mod.rs — NUEVO
pub fn in_memory_db() -> Connection {
    let conn = Connection::open_in_memory().unwrap();
    db::migrations::run(&conn).unwrap();
    conn
}
pub fn sample_person(conn: &Connection) -> String { ... }
```

**F6.4 — Property-based tests para DNA**

```toml
[dev-dependencies]
proptest = "1"
```

```rust
proptest! {
    #[test]
    fn shared_cm_in_valid_range(cm in 0.0f32..3500.0) {
        let result = relationship_calc::infer(cm);
        prop_assert!(result.confidence >= 0.0 && result.confidence <= 1.0);
    }
}
```

**F6.5 — Eliminar `#[allow(clippy::unwrap_used)]` de módulos enteros**

Reemplazar allow de módulo por allow puntuales justificados; corregir los casos restantes.

---

## Orden de Ejecución Recomendado

```
Día 1-2:      F0.1 (SQL injection)                          → SEGURIDAD — no negociable
Día 3-5:      F0.2 (transacciones sync)                     → integridad de datos
Semana 2:     F1.3 (descomponer update.rs)                  → reduce deuda inmediata
Semana 3:     F1.1 (capa de repositorios) + F1.4 (migraciones) → desacopla GUI; limpia schema
Semana 4:     F1.1 continuación (38 archivos)               → completar desacoplamiento BD
Semana 5:     F5.1 + F5.9 (pool + deps Cargo.toml)         → rendimiento base + setup
Semana 6:     F2.1 + F2.2 (estado DNA + GpuiRoot)          → limpia estado global
Semana 7:     F5.2 + F5.3 (constantes + logging)           → hygiene rápida
Semana 8-9:   F3.1 (componentes form)                       → reduce boilerplate formularios
Semana 10:    F3.2 (explorer_panels) + F4.5 (info.rs)      → vistas medianas
Semana 11:    F4.2 (dna_matches) + F4.4 (dna_markers)      → vistas DNA < 500 líneas
Semana 12-13: F4.1 (tree_fan) + F4.6 (tree_canvas)         → árbol modular y testeable
Semana 14:    F5.4 + F5.6 + F5.7 (Arc, DNA dedup, hg38)   → rendimiento + datos ref
Semana 15:    F5.5 + F5.8 (retry + i18n completo)          → calidad sync + localización
Semana 16:    F1.2 (DTOs dominio)                           → desacoplamiento final
Semana 17:    F6.1-F6.5 (README, tests, lint, proptest)    → documentación + cobertura
```

---

## Métricas Objetivo Post-Refactor

| Métrica | Actual | Objetivo |
|---------|--------|----------|
| **SEGURIDAD** | | |
| SQL Injection en código | 4 instancias | 0 |
| **ARQUITECTURA** | | |
| Archivos GUI con acceso directo a BD | 38 | ≤ 2 |
| Dominio importa tipos de BD | Sí | No |
| **COMPLEJIDAD** | | |
| Líneas en `update.rs` | 2 816 | ≤ 300 (router) |
| Variantes en `AppMessage` | 307 | ≤ 80 por sub-enum |
| Campos en `GpuiRoot` | 71 | ≤ 20 top-level |
| Campos en `DnaViewState` | 166 | ≤ 40 (en 4 structs) |
| Archivo de vista más grande | 2 470 | ≤ 600 |
| Archivos `person_form*.rs` combinados | 1 451 | ≤ 450 |
| **CALIDAD** | | |
| `unwrap()`/`expect()` en producción | 355 | ≤ 20 (justificados) |
| `let _ =` silenciando errores | 175 | ≤ 10 |
| `println!`/`eprintln!` en producción | 16 archivos | 0 |
| Números mágicos sin constante | ~10 ubicaciones | 0 |
| **RENDIMIENTO** | | |
| Connection pooling | No | Sí (deadpool-sqlite) |
| Clones en path de renderizado (tree_fan) | 31+ | ≤ 5 (Arc) |
| PersonDetail lazy loading | No | Sí |
| **MANTENIBILIDAD** | | |
| Datos hg38 duplicados | 2 archivos | 1 (reference_data.rs) |
| Schema version sincronizada con migraciones reales | No (21 vs 31) | Sí |
| Tablas definidas dos veces en migrations.rs | Sí | No |
| Strings i18n hardcodeadas en código | ~15 en info.rs | 0 |
| Cargo.toml edition validada con rustc estable | No verificado | Verificado |
| Runtime tokio configurado explícitamente | No | Sí (4 workers) |

---

## Notas de Convenciones GPUI

Al refactorizar controles de formulario, respetar:

- `overflow_scroll()` requiere `.id(...)` previo (solo `Stateful<Div>`)
- Canvas: closure prepare = `|_, _, _| {}`; paint necesita `window: &mut gpui::Window` explícito
- `ElementId` tuple: segundo elemento debe ser `usize`, no `String`
- `gen` es keyword reservada Rust 2024 — usar `depth` o `generations`
- Spawn async canónico:
  ```rust
  cx.spawn(move |this: WeakEntity<GpuiRoot>, cx: &mut AsyncApp| {
      let mut cx = cx.clone();
      async move {
          this.update(&mut cx, |root, cx| { ... })
      }
  }).detach()
  ```
- `this.update(&mut cx, ...)` — NO `this.update(cx, ...)` cuando cx fue clonado como `mut`

---

*Plan vivo — actualizar a medida que se completen fases.*
