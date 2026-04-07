# Plan por fases: Mejora de la sección "Generar libro"

## Contexto y objetivo

La sección *Generar libro* existe actualmente pero solo produce un Markdown plano.
El objetivo es convertirla en una herramienta editorial inteligente con interfaz simple,
generación estructurada por tipo de libro, selección automática de contenido y soporte genético por niveles.

---

## Fase 1 — Rediseño de la interfaz principal (vista simple)

**Meta:** Reemplazar la pantalla actual por una vista limpia con solo las decisiones esenciales.

### Campos visibles en vista simple

| Campo | Opciones |
|---|---|
| Tipo de libro | Familiar general · Antepasados · Descendientes · Por apellido · Cronológico · Con ADN |
| Persona o rama base | Persona principal · Pareja · Familia · Rama · Apellido |
| Alcance | Corto · Medio · Completo |
| Nivel de detalle | Resumen · Estándar · Detallado · Documental |
| Incluir fotos | checkbox |
| Incluir documentos | checkbox |
| Incluir árbol gráfico | checkbox |
| Incluir ADN | (solo si hay datos) Sin ADN · Resumen · Análisis ampliado |
| Formato de salida | PDF · Word · ePub |

### Acciones

- Botón primario: **Generar libro**
- Botón secundario: **Opciones avanzadas** (despliega panel colapsable)

### Archivos a crear/modificar

- `src/gui/views/book.rs` — rediseño completo de `render_book()`
- `src/gui/state/` — nuevo `BookConfig` con todos los campos del formulario
- `src/gui/messages.rs` — nuevos mensajes: `BookConfigChanged`, `GenerateBook`
- `src/gui/i18n/` — nuevas claves de traducción

---

## Fase 2 — Panel de opciones avanzadas

**Meta:** Agrupar las opciones avanzadas en bloques plegables, sin saturar la interfaz.

### Grupos del panel avanzado

1. **Organización** — por generaciones / familias / linajes / cronológico / apellido
2. **Cobertura** — solo línea directa / colaterales cercanos / todas las ramas
3. **Datos inciertos** — ocultar / mostrar con indicador / mover a apéndice
4. **Evidencia documental** — sin notas / referencias simples / referencias completas / anexar documentos
5. **Material visual** — pocas imágenes / balanceado / priorizar gráfico / mapas / galería documental
6. **ADN** — desactivado / resumen / detallado / técnico
7. **Exportación ampliada** — lectura / editable / ePub / imprenta / técnico con anexos / resumido para compartir

### Archivos a crear/modificar

- `src/gui/views/book.rs` — sección `render_book_advanced_panel()`
- `src/gui/state/` — campos avanzados en `BookConfig`

---

## Fase 3 — Motor de selección automática de contenido

**Meta:** El sistema decide qué entra al libro sin requerir filtros manuales del usuario.

### Reglas automáticas internas

- Priorizar personas con más información registrada
- Priorizar eventos vitales principales (nacimiento, matrimonio, defunción)
- Agrupar documentos repetidos o similares
- Omitir personas casi vacías salvo que sean estructuralmente necesarias
- Resumir ramas muy grandes → convertirlas en apéndices
- Expandir ramas directas completas
- Convertir ramas débiles en secciones de apéndice

### Inputs del motor

- Tipo de libro seleccionado
- Alcance (corto / medio / completo)
- Nivel de detalle
- Persona o rama base
- Flags de contenido (fotos, documentos, árbol, ADN)

### Archivos a crear/modificar

- `src/db/book/builder.rs` — lógica de selección y priorización
- `src/db/book/queries.rs` — nuevas consultas para ranquear personas y eventos
- `src/db/book/structured.rs` — nuevo modelo `BookSelection` con contenido priorizado

---

## Fase 4 — Nuevos tipos de libro y modelos editoriales

**Meta:** Soportar distintos modelos editoriales derivados del tipo y nivel elegidos.

### Tipos de libro

| Tipo (visible) | Modelo interno |
|---|---|
| Familiar general | narrativo |
| Antepasados | linajes ascendentes |
| Descendientes | linajes descendentes |
| Por apellido | centrado en apellido |
| Cronológico | cronológico |
| Con ADN | comparativo documental-genético |
| *(avanzado)* Documental | técnico-documental |
| *(avanzado)* Visual | visual |
| *(avanzado)* Académico | académico con anexos |

### Niveles de detalle reales

| Nivel | Qué genera |
|---|---|
| Resumen | Fichas cortas, pocos eventos, mínimo documental |
| Estándar | Biografía breve, eventos principales, fuentes básicas, árbol |
| Detallado | Contexto histórico, cronologías, citas, familiares secundarios, anexos |
| Documental | Foco en evidencia, notas, transcripciones, conflictos, anexos amplios |

### Archivos a crear/modificar

- `src/db/book/mod.rs` — enum `BookType`, `BookDetailLevel`, `BookScope`
- `src/db/book/renderer.rs` — renderizador por tipo de libro
- `src/db/book/builder.rs` — construcción según tipo + nivel

---

## Fase 5 — Tratamiento de calidad de datos

**Meta:** La generación distingue internamente la calidad de cada dato sin requerir configuración compleja.

### Clasificación interna de datos

- `Confirmado` — fuente documental directa
- `Estimado` — calculado o inferido con alta confianza
- `Dudoso` — fuente débil o conflictiva
- `Contradictorio` — múltiples fuentes en conflicto
- `Inferido` — derivado de otros datos sin fuente propia

### Control de usuario (una sola opción avanzada)

**"Tratamiento de datos dudosos":**
- Ocultar
- Mostrar con marca
- Incluir en apéndice

### Archivos a crear/modificar

- `src/db/book/page_model.rs` — campo `data_quality` en cada entrada
- `src/db/book/renderer.rs` — filtrado y marcado según configuración

---

## Fase 6 — Sección genética por niveles

**Meta:** Integrar el ADN al libro de forma progresiva según el nivel elegido.

### Niveles genéticos

| Nivel | Contenido |
|---|---|
| Sin ADN | Nada |
| Resumen genético | Pruebas disponibles, tipo de ADN, hallazgos principales, coincidencias con el árbol |
| Análisis ampliado | Haplogrupos, coincidencias relevantes, relación entre ramas y evidencia genética, confirmaciones/alertas |
| *(avanzado)* Técnico | cM compartidos, segmentos, triangulación, clusters, hipótesis de parentesco |

### Archivos a crear/modificar

- `src/db/book/builder.rs` — módulo `dna_section_builder`
- `src/db/book/queries.rs` — consultas ADN por nivel
- `src/db/book/renderer.rs` — sección genética renderizada

---

## Fase 7 — Generación asíncrona con progreso

**Meta:** La generación muestra progreso real en lugar de un spinner genérico.

### Comportamiento

- Barra de progreso por etapa: selección → construcción → renderizado → exportación
- Cancelable
- Resultado resumido al terminar: N personas · N eventos · N documentos · N páginas estimadas
- Errores y advertencias por categoría (datos faltantes, fotos no encontradas, etc.)

### Archivos a crear/modificar

- `src/gui/book_dna_ops.rs` — generación por etapas con progreso
- `src/gui/state/` — `BookGenerationProgress`
- `src/gui/messages.rs` — `BookProgress(BookProgressEvent)`, `BookGenerated(BookResult)`
- `src/gui/views/book.rs` — render de progreso y resultado

---

## Fase 8 — Exportación multipformato

**Meta:** Exportar a PDF, Word y ePub desde la misma configuración.

### Formatos

| Formato | Motor |
|---|---|
| PDF | pandoc (ya existe) |
| Word (.docx) | pandoc |
| ePub | pandoc |
| PDF para imprenta | pandoc + opciones de márgenes/fuentes |
| Resumido para compartir | pandoc con perfil reducido |

### Archivos a crear/modificar

- `src/gui/views/book.rs` — selector de formato de salida
- `src/gui/book_dna_ops.rs` — función `export_book(format, markdown, path)`

---

## Resumen de dependencias entre fases

```
Fase 1 (UI simple)
  └── Fase 2 (Panel avanzado)
        └── Fase 3 (Motor de selección)
              ├── Fase 4 (Tipos de libro)
              ├── Fase 5 (Calidad de datos)
              └── Fase 6 (Sección genética)
                    └── Fase 7 (Progreso)
                          └── Fase 8 (Exportación)
```

---

## Lo que NO se expone al usuario

Para mantener la interfaz limpia, lo siguiente queda interno:

- Reglas finas de normalización de texto
- Sistemas de numeración genealógica (Ahnentafel, GEDCOM, etc.)
- Elección exhaustiva de cada tipo de evento incluido
- Exclusión manual por decenas de criterios
- Configuración detallada de conflictos campo a campo
- Microajustes de estilo editorial
- Opciones técnicas de ADN por proveedor específico
