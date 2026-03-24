# FamilyBook-RS — Guía de Buenas Prácticas

Este documento define las convenciones y principios que deben seguirse al contribuir a este proyecto. El objetivo es mantener el código **simple, legible y predecible**, minimizando la carga cognitiva para cualquier persona que lo lea.

---

## Principio Central

> **Escribe código para el lector, no para el compilador.**

Antes de hacer un cambio, pregúntate: ¿puede alguien que no conozca este archivo entender qué hace esta función en 10 segundos?

---

## 1. Manejo de Errores

### Regla: toda función fallible devuelve `Result<T>`

```rust
// CORRECTO
pub fn list_people(conn: &Connection, query: &str) -> Result<Vec<PersonRow>> { ... }

// INCORRECTO — oculta fallos, no permite recuperación
pub fn list_people(conn: &Connection, query: &str) -> Vec<PersonRow> { ... }
```

### Regla: todo `?` debe tener contexto narrativo

El contexto debe describir **qué se intentaba hacer**, no repetir el tipo de error.

```rust
// CORRECTO — informa qué falló y dónde
conn.prepare(&sql).context("prepare list_people query")?;
stmt.query_map(params![limit, offset], map_row)
    .context("execute list_people query")?;

// INCORRECTO — no aporta información al depurar
conn.prepare(&sql).context("error")?;
stmt.query_map(...).unwrap();  // NUNCA usar unwrap() fuera de tests
```

### Regla: no usar `unwrap()` ni `expect()` fuera de tests

```rust
// Solo en tests:
let result = db::open_connection(&path).unwrap();

// En código de producción, propagar siempre:
let result = db::open_connection(&path).context("open db for sync")?;
```

### Regla: no crear tipos de error personalizados salvo necesidad real

`anyhow::Result` es suficiente para este proyecto. No agregar enums de error custom sin discutirlo primero.

---

## 2. Capa de Base de Datos (`src/db/`)

### Regla: una función = una consulta SQL

Cada función en `src/db/*.rs` ejecuta exactamente una query lógica. Si necesitas combinar resultados, hazlo en el llamador.

```rust
// CORRECTO — responsabilidad única
pub fn count_people(conn: &Connection, query: &str) -> Result<i64> { ... }
pub fn list_people(conn: &Connection, query: &str, limit: u32, offset: u32) -> Result<Vec<PersonRow>> { ... }

// INCORRECTO — mezcla dos responsabilidades
pub fn list_people_with_total(conn: &Connection, ...) -> Result<(Vec<PersonRow>, i64)> { ... }
```

### Regla: extraer SQL complejo como constante

```rust
// CORRECTO
const SELECT_CLAUSE: &str = "
    SELECT p.person_id, p.name, p.birth_date, p.birth_place, p.death_date,
           p.profile_photo_url, p.living, p.gender, p.fs_person_id, p.notes
    FROM persons p
";

pub fn list_people(conn: &Connection, ...) -> Result<Vec<PersonRow>> {
    let sql = format!("{SELECT_CLAUSE} ORDER BY p.name COLLATE NOCASE LIMIT ?1 OFFSET ?2");
    // ...
}
```

### Regla: validar identificadores antes de SQL dinámico

Si construyes SQL con nombres de tabla o columna dinámicos, valida siempre el identificador:

```rust
fn is_safe_identifier(s: &str) -> bool {
    s.chars().all(|c| c.is_alphanumeric() || c == '_')
}

// Antes de usar en formato de SQL:
anyhow::ensure!(is_safe_identifier(table_name), "unsafe table name: {table_name}");
```

### Regla: las migraciones son irreversibles y deben ser idempotentes

Cada nueva migración debe:
1. Respetar la estrategia híbrida actual: `migrations/V1__initial_schema.sql` para bootstrap y `src/db/mod.rs` para migraciones idempotentes posteriores.
2. Usar `CREATE TABLE IF NOT EXISTS` y `CREATE INDEX IF NOT EXISTS`
3. Verificar columnas antes de agregarlas con `table_has_column()` cuando aplique
4. Actualizar `SCHEMA_VERSION` si cambia el esquema efectivo
5. Tener un test en `tests/db_migrations.rs`

```rust
fn apply_migration_v10(tx: &Transaction<'_>) -> Result<()> {
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS new_table (
            id TEXT PRIMARY KEY,
            created_at TEXT NOT NULL
        );"
    ).context("failed migration v10")?;
    Ok(())
}
```

### Regla: formato de contexto en queries

```
"verb noun_of_operation"

Ejemplos:
  "prepare list_people query"
  "execute count_events query"
  "collect person_detail rows"
  "open sqlite connection"
```

---

## 3. Estructura de Módulos

### Convención de nombres de funciones

| Prefijo   | Significado                          | Ejemplo                      |
|-----------|--------------------------------------|------------------------------|
| `list_*`  | Consulta paginada → `Vec<T>`        | `list_people()`              |
| `count_*` | Conteo agregado → `i64`             | `count_people()`             |
| `get_*`   | Elemento único → `Option<T>`        | `get_person_detail()`        |
| `insert_*`| Inserción → `()`                    | `insert_event()`             |
| `update_*`| Actualización → `()`               | `update_person_name()`       |
| `delete_*`| Eliminación → `()`                  | `delete_media_item()`        |
| `ensure_*`| Crea si no existe → `()`           | `ensure_schema()`            |

### Convención de nombres de tipos

| Sufijo      | Significado                                     |
|-------------|--------------------------------------------------|
| `*Row`      | Resultado directo de una query SQL               |
| `*Detail`   | Query con múltiples JOINs, vista completa        |
| `*Response` | Tipo agregado devuelto a la GUI (puede contener listas) |
| `*State`    | Estado de un proceso (sync, import, etc.)        |
| `*Request`  | Parámetros de entrada para una operación         |
| `*Report`   | Resultado de una operación con contadores        |

### Derives estándar por tipo de struct

```rust
// Resultados de DB → serializables y debuggeables
#[derive(Debug, Serialize)]
pub struct PersonRow { ... }

// Datos cacheados en GUI → clonables
#[derive(Debug, Clone)]
pub struct FamilyTree { ... }

// Parámetros de entrada → sin derive extra
pub struct ImportRequest { ... }
```

---

## 4. Código Asíncrono

### Regla: DB = sync dentro de spawn_blocking

SQLite es bloqueante. Nunca llames funciones de DB directamente en contexto async:

```rust
// CORRECTO
let result = tokio::task::spawn_blocking(move || {
    let conn = db::open_connection(&db_path)?;
    db::people::list_people(&conn, &query, 30, 0)
})
.await
.context("join list_people task")?;

// INCORRECTO — bloquea el runtime async
let conn = db::open_connection(&db_path)?;
let result = db::people::list_people(&conn, &query, 30, 0)?;
```

### Regla: tareas largas aceptan CancellationToken

Toda función async que pueda ejecutarse por más de 1 segundo debe aceptar un `CancellationToken`:

```rust
pub async fn run_import_worker(
    db_path: PathBuf,
    request: ImportRequest,
    progress_tx: mpsc::UnboundedSender<ProgressEvent>,
    cancellation: CancellationToken,   // <-- siempre presente
) -> Result<ImportReport> {
    loop {
        if cancellation.is_cancelled() {
            return Ok(ImportReport::cancelled());
        }
        // trabajo...
    }
}
```

### Regla: progreso via canales, no estado compartido

```rust
// CORRECTO — desacoplado
progress_tx.send(ProgressEvent::PersonSynced { person_id: id.clone() })?;

// INCORRECTO — requiere locks y complica tests
shared_state.lock().unwrap().synced_count += 1;
```

---

## 5. GUI (`src/gui/`)

### Regla: agrupar estado relacionado en sub-structs

`GpuiRoot` tiene muchos campos. Al agregar nuevos campos, agrúpalos semánticamente:

```rust
// INCORRECTO — campos sueltos en GpuiRoot
pub struct GpuiRoot {
    zoom: f32,
    pan_x: f32,
    pan_y: f32,
    tree_focused_id: Option<String>,
    // ...
}

// CORRECTO — estado agrupado por dominio
pub struct TreeViewState {
    pub zoom: f32,
    pub pan_x: f32,
    pub pan_y: f32,
    pub focused_person_id: Option<String>,
}

pub struct GpuiRoot {
    tree: TreeViewState,
    // ...
}
```

### Regla: un método render por vista

Cada pestaña o sección principal tiene su propio método:

```rust
fn render_explorer_view(&self, cx: &mut ViewContext<Self>) -> impl IntoElement { ... }
fn render_tree_view(&self, cx: &mut ViewContext<Self>) -> impl IntoElement { ... }
fn render_sync_view(&self, cx: &mut ViewContext<Self>) -> impl IntoElement { ... }
```

### Regla: lógica de negocio fuera de closures de UI

```rust
// INCORRECTO — lógica de negocio dentro del listener
.on_click(cx.listener(|this, _, _, cx| {
    let conn = db::open_connection(&this.db_path).unwrap();
    let people = db::people::list_people(&conn, "", 30, 0).unwrap();
    this.person_lookup = people;
    cx.notify();
}))

// CORRECTO — el listener llama a un método
.on_click(cx.listener(|this, _, _, cx| {
    this.reload_person_lookup();
    cx.notify();
}))

// El método puede ser testeado y reutilizado
fn reload_person_lookup(&mut self) {
    let conn = match db::open_connection(&self.db_path) {
        Ok(c) => c,
        Err(e) => { self.set_error(e); return; }
    };
    match db::people::list_people(&conn, &self.search_query, 30, 0) {
        Ok(rows) => self.person_lookup = rows,
        Err(e) => self.set_error(e),
    }
}
```

---

## 6. Tests

### Regla: cada test crea su propio DB temporal

```rust
#[test]
fn test_insert_and_list_events() -> Result<()> {
    let temp = tempdir()?;
    let db_path = temp.path().join("test.sqlite");
    let mut conn = db::open_connection(&db_path)?;
    db::ensure_schema(&mut conn)?;

    // seed
    db::events::insert_event(&conn, "EVT001", "Birth", "1900-01-01")?;

    // assert
    let events = db::events::list_events(&conn)?;
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].event_type, "Birth");

    Ok(())
}
```

### Regla: los tests de migración deben probar idempotencia

```rust
#[test]
fn schema_upgrade_is_idempotent() -> Result<()> {
    let temp = tempdir()?;
    let db_path = temp.path().join("idempotent.sqlite");

    // Primera vez
    let mut conn = db::open_connection(&db_path)?;
    db::ensure_schema(&mut conn)?;
    let v1 = db::read_schema_version(&conn)?;

    // Segunda vez — no debe cambiar nada ni fallar
    db::ensure_schema(&mut conn)?;
    let v2 = db::read_schema_version(&conn)?;

    assert_eq!(v1, v2);
    Ok(())
}
```

### Regla: nombre de test = `verb_subject_condition`

```
fresh_database_reaches_schema_v10
search_people_by_partial_name_returns_matches
import_gedcom_skips_duplicate_person
bfs_finds_path_between_distant_relatives
```

---

## 7. Complejidad y Tamaño de Funciones

### Límites orientativos

| Unidad            | Máximo recomendado | Acción si se supera                    |
|-------------------|--------------------|----------------------------------------|
| Función           | 80 líneas          | Extraer subfunciones con nombres descriptivos |
| Módulo (`*.rs`)   | 600 líneas         | Dividir por subdominios                |
| Struct de estado  | 20 campos          | Agrupar en sub-structs                 |
| Función async     | 200 líneas         | Extraer etapas como funciones separadas |

Excepción documentada: `run_tree_import_worker` supera estos límites por ser un orquestador de protocolo de red. Cualquier nueva función de ese tamaño requiere justificación explícita.

---

## 8. Comentarios y Documentación

### Regla: los nombres deben ser autoexplicativos

Si necesitas un comentario para explicar **qué** hace el código, renombra la función o variable.

```rust
// INCORRECTO — el nombre no describe nada
fn process(conn: &Connection, x: &str) -> Result<Vec<Row>> { ... }

// CORRECTO — el nombre documenta la intención
fn list_people_matching_query(conn: &Connection, query: &str) -> Result<Vec<PersonRow>> { ... }
```

### Regla: comenta el **por qué**, no el **qué**

```rust
// INCORRECTO — describe lo obvio
// Suma 1 al contador
count += 1;

// CORRECTO — explica una decisión no obvia
// FamilySearch impone límite de 100 personas por request;
// procesamos en lotes para no exceder la cuota de la API.
let batch_size = 100;
```

### Regla: OAuth desktop sin listener local

Para FamilySearch en la app de escritorio:

- No abrir servidores HTTP locales (`localhost`, `127.0.0.1`) para capturar callbacks.
- Mantener el flujo en GPUI: iniciar auth en navegador y completar pegando la URL final o query en la app.
- Si se cambia `redirect_uri`, asegurar compatibilidad en `parse_oauth_callback_input` y sus tests.

### Regla: usa `// ---` para dividir secciones lógicas en funciones largas

```rust
fn apply_migration_v9(tx: &Transaction<'_>) -> Result<()> {
    // --- Tabla principal ---
    tx.execute_batch("CREATE TABLE IF NOT EXISTS person_aliases ...")?;

    // --- Índices ---
    tx.execute_batch("CREATE INDEX IF NOT EXISTS idx_aliases_canonical ...")?;

    Ok(())
}
```

---

## 9. Seguridad

### Regla: nunca concatenar valores de usuario en SQL

```rust
// INCORRECTO — SQL injection
let sql = format!("SELECT * FROM persons WHERE name = '{name}'");

// CORRECTO — parámetros con params![]
let sql = "SELECT * FROM persons WHERE name = ?1";
conn.prepare(sql)?.query_map(params![name], map_row)?;
```

### Regla: sanitizar nombres de archivo antes de usarlos como rutas

```rust
// INCORRECTO
let path = assets_path.join(user_provided_filename);

// CORRECTO — verificar que no hay path traversal
let filename = Path::new(user_provided_filename)
    .file_name()
    .context("invalid filename")?;
let path = assets_path.join(filename);
```

---

## 10. Checklist para Pull Requests

Antes de hacer merge, verifica:

- [ ] Todas las funciones fallibles retornan `Result<T>`
- [ ] Cada `?` tiene `.context("descripción")`
- [ ] No hay `unwrap()` ni `expect()` fuera de tests
- [ ] Las nuevas queries SQL están en `src/db/{dominio}.rs`
- [ ] Si se agrega tabla → hay migración `vN+1` en `src/db/mod.rs`
- [ ] La migración es idempotente (usa `IF NOT EXISTS`)
- [ ] Hay tests para la nueva funcionalidad en `tests/`
- [ ] `cargo fmt` no produce cambios
- [ ] `cargo clippy` no produce advertencias nuevas
- [ ] `cargo test` pasa completamente

---

## Referencia Rápida

Entrada recomendada por plataforma para build/test/run:

- macOS / Linux: `./compile_and_run.sh`
- Windows CMD / PowerShell con políticas restrictivas: `compile_and_run.cmd`
- Windows PowerShell sin bloqueo de ejecución: `powershell -ExecutionPolicy Bypass -File .\compile_and_run.ps1`

```bash
# Formatear
cargo fmt

# Linter
cargo clippy -- -D warnings

# Todos los tests
cargo test

# Un módulo específico
cargo test db_people

# Build de release
cargo build --release
```

---

*Última actualización: 2026-03-24*
