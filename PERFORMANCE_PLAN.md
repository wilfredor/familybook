# Plan de Optimización: FamilyBook para Hardware Antiguo

Objetivo: reducir tamaño del binario, uso de RAM y tiempo de inicio para que la app
corra bien en ordenadores con 4-8 GB de RAM, GPU integrada y CPU de 2010-2016.

Estado inicial (medido): binario debug ~90 MB, sin perfil release configurado.

---

## Fase 1 — Perfil release (5 min, mayor impacto)

**Archivos:** `Cargo.toml`

Añadir sección `[profile.release]`:

```toml
[profile.release]
opt-level = "z"      # optimizar para tamaño (no velocidad)
lto = true           # eliminar código muerto entre crates
codegen-units = 1    # mejor análisis LTO
strip = true         # quitar símbolos debug del binario
panic = "abort"      # eliminar código de unwinding (~200 KB)
```

**Resultado esperado:** binario release de ~15–25 MB (vs ~90 MB debug actual).

Verificar con:
```
cargo build --release
ls -lh target/release/familybook
```

Estado: [x] completado

---

## Fase 2 — Reducir features de tokio (15 min, impacto medio)

**Archivos:** `Cargo.toml`, verificar con `cargo build`

Cambiar:
```toml
# antes
tokio = { version = "1", features = ["full"] }

# después
tokio = { version = "1", features = ["rt-multi-thread", "macros", "io-util", "time", "sync", "fs"] }
```

`"full"` activa ~15 sub-crates incluyendo `net`, `process`, `signal` y otros que
la app probablemente no usa directamente. Si el build falla, añadir el feature
que falta según el error del compilador.

Estado: [x] completado

---

## Fase 3 — Eliminar tracing, dejar solo log (20 min, impacto bajo-medio)

**Archivos:** `Cargo.toml`, todos los archivos que importen `tracing`

La app tiene ambos `log` y `tracing` activos simultáneamente. Para una app desktop
sin observabilidad distribuida, `log` es suficiente.

Pasos:
1. Buscar todos los usos: `grep -r "use tracing" src/ --include="*.rs"`
2. Reemplazar `tracing::info!` → `log::info!`, etc.
3. Eliminar de Cargo.toml:
   ```toml
   # eliminar estas líneas:
   tracing = "0.1"
   tracing-subscriber = { version = "0.3", features = ["env-filter"] }
   ```
4. Verificar que `env_logger` siga inicializándose en `main.rs`

Estado: [x] completado

---

## Fase 4 — Reemplazar reqwest por ureq (1-2 h, impacto medio en compilación)

**Archivos:** `Cargo.toml`, `src/sync/snp_download.rs`, `src/sync/snpedia_download.rs`

`reqwest` es un cliente HTTP asíncrono completo con TLS nativo (~8 dependencias
transitivas pesadas). Los únicos usos son GET requests simples en los dos archivos
de sync. `ureq` es síncrono, minimalista y compila 10x más rápido.

Cambio en Cargo.toml:
```toml
# eliminar:
reqwest = { version = "0.12", features = ["json", "stream", "native-tls"] }

# añadir:
ureq = { version = "2", features = ["json", "tls"] }
```

Patrón de migración en los archivos sync:
```rust
// antes (reqwest async)
let resp = client.get(url).send().await?.json::<T>().await?;

// después (ureq síncrono, llamar desde tokio::task::spawn_blocking)
let resp: T = ureq::get(url).call()?.into_json()?;
```

Envolver en `spawn_blocking` para no bloquear el runtime de GPUI:
```rust
let result = tokio::task::spawn_blocking(move || {
    ureq::get(&url).call()?.into_json::<T>()
}).await??;
```

Estado: [ ] pendiente

---

## Fase 5 — Lazy-load del estado DNA (2-4 h, impacto en RAM)

**Archivos:** `src/gui/state/dna_state.rs`, `src/gui/views/dna_tabs.rs`

`DnaViewState` tiene 65+ campos y 9 sub-structs instanciados siempre, incluso si
el usuario nunca abre la suite DNA. Migrar sub-structs costosos a `Option<Box<...>>`:

```rust
// antes
pub struct DnaViewState {
    pub matches_ui: MatchesUiState,       // siempre en memoria
    pub clustering_ui: ClusteringUiState, // siempre en memoria
    // ...
}

// después
pub struct DnaViewState {
    pub matches_ui: Option<Box<MatchesUiState>>,       // solo al abrir tab
    pub clustering_ui: Option<Box<ClusteringUiState>>, // solo al abrir tab
    // ...
}
```

Inicializar con `get_or_insert_with(|| Box::new(MatchesUiState::default()))` al
renderizar cada tab por primera vez.

**Candidatos prioritarios** (sub-structs más grandes):
- `clustering_ui` — algoritmos BFS/UPGMA
- `hypotheses_ui` — scoring MRCA
- `snp_lib_ui` — tabla enciclopedia SNPs
- `haplo_ui` — visualización haplogrupos

Estado: [ ] pendiente

---

## Fase 6 — Feature flags para módulos opcionales (3-5 h, impacto en binario)

**Archivos:** `Cargo.toml`, `src/lib.rs` o `src/main.rs`, `src/gui/mod.rs`

Compilaciones sin DNA ni sync para usuarios con árboles simples:

```toml
[features]
default = ["dna", "sync"]
dna = []
sync = ["dep:ureq"]  # (o reqwest si no se migró en Fase 4)
```

Condicionar compilación:
```rust
#[cfg(feature = "dna")]
mod dna;

#[cfg(feature = "dna")]
pub use dna::*;
```

En la GUI, el tab DNA y el botón Sync se ocultan si el feature no está activo:
```rust
#[cfg(feature = "dna")]
{ /* render tab DNA */ }
```

Compilar versión mínima:
```
cargo build --release --no-default-features
```

Estado: [ ] pendiente

---

## Fase 7 — Paginación en listas grandes (2-3 h, impacto en RAM/fluidez)

**Archivos:** `src/gui/views/dna_matches/mod.rs`, `src/gui/views/explorer/mod.rs`

Si hay miles de matches DNA o personas, renderizar toda la lista de golpe consume
RAM y genera lag en GPUs integradas. Añadir paginación simple:

```rust
const PAGE_SIZE: usize = 100;

// en el estado
pub current_page: usize,

// en el render
let start = state.current_page * PAGE_SIZE;
let items = all_items.iter().skip(start).take(PAGE_SIZE);
```

Con botones Anterior / Siguiente o scroll virtual si se quiere más sofisticado.

Estado: [ ] pendiente

---

## Fase 8 — Modo "Efectos reducidos" (gráfico) (2-3 h, mayor impacto en fluidez)

**Archivos:** `src/gui/theme/tokens.rs`, `src/gui/theme/appearance.rs`,
`src/gui/theme/elevation.rs`, `src/gui/views/tree_node_cards.rs`,
`src/gui/ui/buttons.rs`, `src/gui/ui/indicators.rs`, `src/gui/views/settings_appearance_panel.rs`

### Por qué importa

Análisis del código revela ~45 usos de `shadow_sm/md/lg/xl` y ~35 usos de
`.opacity(0.14..0.55)` para capas translúcidas. En el árbol genealógico con 50+
nodos visibles, cada frame pinta 50 sombras con blur simultáneas — el cuello de
botella más directo en GPUs integradas de 2010-2016.

### Efectos encontrados en el código

| Tipo | Cantidad | Archivos principales |
|------|----------|---------------------|
| `shadow_sm/md/lg/xl` | ~45 usos | tree_node_cards, dna.rs, render.rs, explorer, settings, modals |
| `.opacity(0.xx)` en fondos | ~35 usos | buttons, indicators, tree_symbols, tree_landscape |
| `rounded_full` (círculos) | ~15 usos | avatars, badges — barato, mantener |
| `.hover(\|h\| h.opacity(...))` | ~8 usos | hover feedback con alpha |

### Implementación: flag `reduce_effects` en AppTheme

**Paso 1 — Añadir el flag al tema:**

```rust
// src/gui/theme/appearance.rs
#[derive(Debug, Clone)]
pub struct AppTheme {
    pub mode: ThemeMode,
    pub tokens: DesignTokens,
    pub reduce_effects: bool,   // nuevo campo
}

impl AppTheme {
    pub fn new(mode: ThemeMode) -> Self {
        Self { mode, tokens: DesignTokens::new(mode), reduce_effects: false }
    }

    /// Helper: devuelve shadow_sm si reduce_effects=false, no-op si true.
    /// Usar en lugar de llamar shadow_sm() directamente.
    pub fn shadow_sm<T: Styled>(&self, el: T) -> T {
        if self.reduce_effects { el } else { el.shadow_sm() }
    }
    pub fn shadow_md<T: Styled>(&self, el: T) -> T {
        if self.reduce_effects { el } else { el.shadow_md() }
    }
    pub fn shadow_lg<T: Styled>(&self, el: T) -> T {
        if self.reduce_effects { el } else { el.shadow_lg() }
    }
}
```

**Paso 2 — ElevationIndex sin sombra en modo lite:**

```rust
// src/gui/theme/elevation.rs
pub fn apply<T: Styled>(self, element: T, cx: &gpui::App) -> T {
    let theme = cx.theme();
    let bg = self.bg(cx);
    let themed = element.bg(bg);
    if theme.reduce_effects {
        return themed; // sin shadow
    }
    match self {
        ElevationIndex::ElevatedSurface => themed.shadow_sm(),
        ElevationIndex::ModalSurface => themed.shadow_lg(),
        _ => themed,
    }
}
```

**Paso 3 — Nodos del árbol sin shadow (el mayor impacto):**

```rust
// src/gui/views/tree_node_cards.rs líneas ~228-234
// antes:
card.border_2().shadow_lg()   // selected
card.border_1().shadow_md()   // hover
card.border_1().shadow_sm()   // normal

// después:
let card = if theme.reduce_effects {
    match state {
        Selected => card.border_2(),
        Hover    => card.border_2(),
        Normal   => card.border_1(),
    }
} else {
    match state {
        Selected => card.border_2().shadow_lg(),
        Hover    => card.border_1().shadow_md(),
        Normal   => card.border_1().shadow_sm(),
    }
};
```

**Paso 4 — Fondos opacos en indicadores de estado:**

```rust
// src/gui/ui/indicators.rs
// antes:
.bg(theme.tokens.colors.status.info.opacity(0.18))

// después:
let bg = if theme.reduce_effects {
    theme.tokens.colors.status.info  // color sólido
} else {
    theme.tokens.colors.status.info.opacity(0.18)
};
.bg(bg)
```

**Paso 5 — Toggle en Settings > Apariencia:**

Añadir al panel de apariencia un toggle "Efectos visuales reducidos" que llame
a un mensaje `AppMessage::ToggleReduceEffects` y persista en la base de datos
junto al tema.

### Resultado esperado

- Árbol genealógico: de ~40ms/frame → ~8ms/frame en GPU Intel HD 4000 (2012)
- La eliminación de sombras en nodos es el mayor win: 50 nodos × shadow_md_blur = 50 draw calls de composición → 0
- Los colores flat de estado son visualmente casi idénticos
- Los usuarios con hardware moderno no se ven afectados (off por defecto)

Estado: [x] completado

---

## Resumen de fases

| Fase | Esfuerzo | Impacto binario | Impacto RAM | Impacto fluidez GPU |
|------|----------|-----------------|-------------|---------------------|
| 1 - Perfil release     | 5 min   | **Alto** (-70%) | Medio       | Alto                |
| 2 - Tokio features     | 15 min  | Bajo            | Bajo        | Ninguno             |
| 3 - Eliminar tracing   | 20 min  | Bajo            | Bajo        | Ninguno             |
| 4 - reqwest → ureq     | 1-2 h   | Medio (-5 MB)   | Medio       | Ninguno             |
| 5 - Lazy DNA state     | 2-4 h   | Ninguno         | **Alto**    | Medio               |
| 6 - Feature flags      | 3-5 h   | **Alto**        | **Alto**    | Ninguno             |
| 7 - Paginación listas  | 2-3 h   | Ninguno         | Medio       | Medio               |
| 8 - Efectos reducidos  | 2-3 h   | Ninguno         | Bajo        | **Alto**            |

**Orden recomendado:** 1 → 2 → 3 → 8 → 5 → 4 → 7 → 6

La Fase 8 se mueve al frente porque es el cambio con mayor impacto
perceptible para usuarios con hardware antiguo.

Las fases 1-3 son cambios de configuración con riesgo mínimo.
Las fases 4-7 requieren refactor de código y deben ir acompañadas de `cargo build`
limpio antes de continuar.

---

## Métricas a medir antes y después

```bash
# Tamaño binario release
cargo build --release && ls -lh target/release/familybook

# Tiempo de compilación
time cargo build --release

# RAM en uso (macOS)
/usr/bin/time -l ./target/release/familybook 2>&1 | grep "maximum resident"

# Dependencias transitivas
cargo tree | wc -l
```
