use std::collections::HashMap;

use super::book_i18n::BookI18n;
use super::book_labels::{fact_label, gender_label, generation_name, to_roman};
use super::page_model::{
    BookDnaData, DataQuality, DnaBookLevel, SelectionDetail, SelectionType, UncertainDataTreatment,
};
use super::queries::{BookIndexes, PersonRow};

// ---------------------------------------------------------------------------
// RenderConfig — F4: controla qué se muestra según tipo+nivel
// ---------------------------------------------------------------------------

/// Modo narrativo del encabezado de persona.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NarrativeType {
    /// Solo nombre y fechas en línea compacta.
    Compact,
    /// Secciones estándar (comportamiento anterior).
    Standard,
    /// Párrafo narrativo + contexto histórico.
    Narrative,
    /// Foco en evidencia y fuentes.
    Documentary,
}

/// Modo de contexto de linaje.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum LineageMode {
    Standard,
    /// "Ancestro de <raíz>" — enfatiza padres.
    Ascending,
    /// "Descendiente de <raíz>" — enfatiza hijos.
    Descending,
    /// Año de nacimiento prominente.
    Chronological,
    /// Apellido prominente en encabezado.
    BySurname,
}

/// Configuración de renderizado por persona (F4 + F5).
#[derive(Debug, Clone)]
pub(super) struct RenderConfig {
    pub show_lifespan: bool,
    pub show_generation: bool,
    pub show_personal_info: bool,
    pub show_events: bool,
    pub max_events: Option<usize>,
    pub show_family: bool,
    pub show_notes: bool,
    pub max_notes: Option<usize>,
    pub show_sources: bool,
    pub narrative: NarrativeType,
    pub lineage: LineageMode,
    /// F5: tratamiento de datos inciertos en el renderer.
    pub uncertain_treatment: UncertainDataTreatment,
}

impl RenderConfig {
    /// Construye la config apropiada según tipo de libro y nivel de detalle.
    pub(super) fn for_book(book_type: SelectionType, detail: SelectionDetail) -> Self {
        Self::for_book_with_treatment(book_type, detail, UncertainDataTreatment::ShowWithMark)
    }

    /// Versión con tratamiento de datos inciertos explícito (F5).
    pub(super) fn for_book_with_treatment(
        book_type: SelectionType,
        detail: SelectionDetail,
        uncertain_treatment: UncertainDataTreatment,
    ) -> Self {
        match detail {
            SelectionDetail::Summary => Self {
                show_lifespan: true,
                show_generation: false,
                show_personal_info: true,
                show_events: false,
                max_events: Some(0),
                show_family: true,
                show_notes: false,
                max_notes: Some(0),
                show_sources: false,
                narrative: NarrativeType::Compact,
                lineage: lineage_for(book_type),
                uncertain_treatment,
            },
            SelectionDetail::Standard => Self {
                show_lifespan: true,
                show_generation: true,
                show_personal_info: true,
                show_events: true,
                max_events: Some(5),
                show_family: true,
                show_notes: true,
                max_notes: Some(2),
                show_sources: true,
                narrative: NarrativeType::Standard,
                lineage: lineage_for(book_type),
                uncertain_treatment,
            },
            SelectionDetail::Detailed => Self {
                show_lifespan: true,
                show_generation: true,
                show_personal_info: true,
                show_events: true,
                max_events: None,
                show_family: true,
                show_notes: true,
                max_notes: None,
                show_sources: true,
                narrative: NarrativeType::Narrative,
                lineage: lineage_for(book_type),
                uncertain_treatment,
            },
            SelectionDetail::Documentary => Self {
                show_lifespan: true,
                show_generation: true,
                show_personal_info: true,
                show_events: true,
                max_events: None,
                show_family: true,
                show_notes: true,
                max_notes: None,
                show_sources: true,
                narrative: NarrativeType::Documentary,
                lineage: lineage_for(book_type),
                uncertain_treatment,
            },
        }
    }
}

fn lineage_for(book_type: SelectionType) -> LineageMode {
    match book_type {
        SelectionType::Ancestors => LineageMode::Ascending,
        SelectionType::Descendants => LineageMode::Descending,
        SelectionType::Chronological => LineageMode::Chronological,
        SelectionType::BySurname => LineageMode::BySurname,
        SelectionType::FamilyGeneral | SelectionType::WithDna => LineageMode::Standard,
    }
}

// ---------------------------------------------------------------------------
// TOC renderer
// ---------------------------------------------------------------------------

pub(super) fn render_toc_lines(
    lx: &BookI18n,
    ordered_pids: &[String],
    persons: &HashMap<String, PersonRow>,
    generation_map: &HashMap<String, i32>,
    root_pid: &Option<String>,
    lines: &mut Vec<String>,
) {
    lines.push(format!("## {}", lx.toc));
    lines.push(String::new());

    for pid in ordered_pids {
        let Some(person) = persons.get(pid) else {
            continue;
        };
        let name = person.name.as_deref().unwrap_or(lx.unknown);
        let generation = generation_map.get(pid).copied().unwrap_or(0);
        let gen_label = generation_name(lx, generation);
        let root_marker = if root_pid.as_deref() == Some(pid.as_str()) {
            format!(" ⭐ {}", lx.root_marker)
        } else {
            String::new()
        };

        lines.push(format!(
            "- [{name}](#{anchor}) — {gen_label}{root_marker}",
            anchor = pid.to_lowercase()
        ));
    }
}

// ---------------------------------------------------------------------------
// Person entry renderer
// ---------------------------------------------------------------------------

#[allow(clippy::literal_string_with_formatting_args)]
pub(super) fn render_person_entry_lines(
    lx: &BookI18n,
    pid: &str,
    indexes: &BookIndexes,
    generation_map: &HashMap<String, i32>,
    root_pid: &Option<String>,
    lines: &mut Vec<String>,
) {
    // Usa configuración estándar por defecto (compatibilidad)
    let cfg = RenderConfig::for_book(SelectionType::FamilyGeneral, SelectionDetail::Standard);
    render_person_entry_with_config(lx, pid, indexes, generation_map, root_pid, lines, &cfg);
}

/// Variante con config explícita (F4).
pub(super) fn render_person_entry_lines_configured(
    lx: &BookI18n,
    pid: &str,
    indexes: &BookIndexes,
    generation_map: &HashMap<String, i32>,
    root_pid: &Option<String>,
    lines: &mut Vec<String>,
    cfg: &RenderConfig,
) {
    render_person_entry_with_config(lx, pid, indexes, generation_map, root_pid, lines, cfg);
}

#[allow(clippy::literal_string_with_formatting_args)]
fn render_person_entry_with_config(
    lx: &BookI18n,
    pid: &str,
    indexes: &BookIndexes,
    generation_map: &HashMap<String, i32>,
    root_pid: &Option<String>,
    lines: &mut Vec<String>,
    cfg: &RenderConfig,
) {
    let Some(person) = indexes.persons.get(pid) else {
        return;
    };
    let name = person.name.as_deref().unwrap_or(lx.unknown);
    let generation = generation_map.get(pid).copied().unwrap_or(0);
    let gen_label = generation_name(lx, generation);
    let is_root = root_pid.as_deref() == Some(pid);

    // ── Encabezado ────────────────────────────────────────────────────────────
    lines.push("---".to_string());
    lines.push(String::new());

    // Modo compacto: encabezado con lifespan inline
    if cfg.narrative == NarrativeType::Compact {
        let lifespan = person.lifespan.as_deref().unwrap_or("");
        let lifespan_part = if lifespan.is_empty() {
            String::new()
        } else {
            format!(" *({lifespan})*")
        };
        lines.push(format!(
            "## {name}{lifespan_part} {{#{anchor}}}",
            anchor = pid.to_lowercase()
        ));
        lines.push(String::new());

        // En modo compacto: solo datos vitales + familia inmediata
        render_compact_entry(lx, pid, person, indexes, root_pid, lines);
        lines.push(String::new());
        return;
    }

    // Modo estándar / narrativo / documental
    lines.push(format!(
        "## {name} {{#{anchor}}}",
        anchor = pid.to_lowercase()
    ));
    lines.push(String::new());

    if is_root {
        lines.push(format!("⭐ *{}*", lx.root_marker));
        lines.push(String::new());
    }

    // Contexto de linaje según tipo de libro
    if cfg.show_generation {
        let lineage_prefix = match cfg.lineage {
            LineageMode::Ascending => "↑ ",
            LineageMode::Descending => "↓ ",
            LineageMode::Chronological => {
                // Mostrar año en lugar de generación
                let year = person.birth_date.as_deref()
                    .and_then(|d| d.split('-').next().or(Some(d)))
                    .unwrap_or("");
                if !year.is_empty() {
                    lines.push(format!("**{year}** · **{}** {gen_label}",
                        lx.generation_label
                            .replace("{roman}", &to_roman(generation.abs()))
                            .replace("{name}", ""),
                    ));
                    lines.push(String::new());
                    ""
                } else { "" }
            }
            LineageMode::BySurname => {
                let surname = name.split_whitespace().last().unwrap_or("");
                if !surname.is_empty() {
                    lines.push(format!("*{surname}*"));
                    lines.push(String::new());
                }
                ""
            }
            LineageMode::Standard => "",
        };
        if !matches!(cfg.lineage, LineageMode::Chronological | LineageMode::BySurname) {
            lines.push(format!(
                "{lineage_prefix}**{}**",
                lx.generation_label
                    .replace("{roman}", &to_roman(generation.abs()))
                    .replace("{name}", &gen_label)
            ));
            lines.push(String::new());
        }
    }

    if cfg.show_lifespan {
        if let Some(lifespan) = person.lifespan.as_deref() {
            lines.push(format!("*{lifespan}*"));
            lines.push(String::new());
        }
    }

    // ── Párrafo narrativo (Detailed/Documentary) ──────────────────────────────
    if cfg.narrative == NarrativeType::Narrative || cfg.narrative == NarrativeType::Documentary {
        if let Some(para) = build_narrative_paragraph(lx, pid, person, indexes, generation_map) {
            lines.push(para);
            lines.push(String::new());
        }
    }

    // ── F5: calcular calidad de datos de esta persona ─────────────────────────
    let has_source = indexes.sources_index.get(pid)
        .is_some_and(|srcs| srcs.iter().any(|s| s.title.is_some()));
    let person_quality = {
        let has_birth = person.birth_date.is_some() || person.birth_place.is_some();
        let has_death = person.death_date.is_some() || person.death_place.is_some();
        if has_source {
            DataQuality::Confirmed
        } else if has_birth && has_death {
            DataQuality::Estimated
        } else if has_birth || person.name.is_some() {
            DataQuality::Uncertain
        } else {
            DataQuality::Inferred
        }
    };

    // Determinar si mostrar marcador de calidad
    let quality_mark = if person_quality.is_uncertain()
        && cfg.uncertain_treatment == UncertainDataTreatment::ShowWithMark
    {
        person_quality.marker()
    } else {
        ""
    };

    // ── Info personal ─────────────────────────────────────────────────────────
    if cfg.show_personal_info {
        // En modo Hide: ocultar fechas sin fuente
        let hide_uncertain = cfg.uncertain_treatment == UncertainDataTreatment::Hide
            && !has_source;

        lines.push(format!("### {}", lx.personal_info));
        lines.push(String::new());

        let gender_raw = person.gender.as_deref().unwrap_or("");
        let glabel = gender_label(lx, gender_raw);
        if !glabel.is_empty() {
            lines.push(format!("- **{}:** {}", lx.gender, glabel));
        }
        if !hide_uncertain {
            if let Some(birth_date) = person.birth_date.as_deref() {
                lines.push(format!("- **{}:** {birth_date}{quality_mark}", lx.birth_date));
            }
            if let Some(birth_place) = person.birth_place.as_deref() {
                lines.push(format!("- **{}:** {birth_place}", lx.birth_place));
            }
            if let Some(death_date) = person.death_date.as_deref() {
                lines.push(format!("- **{}:** {death_date}{quality_mark}", lx.death_date));
            }
            if let Some(death_place) = person.death_place.as_deref() {
                lines.push(format!("- **{}:** {death_place}", lx.death_place));
            }
        }
        lines.push(String::new());
    }

    // ── Hechos / eventos ──────────────────────────────────────────────────────
    if cfg.show_events {
        if let Some(person_facts) = indexes.facts_index.get(pid)
            && !person_facts.is_empty()
        {
            let facts_to_show: Vec<_> = if let Some(max) = cfg.max_events {
                person_facts.iter().take(max).collect()
            } else {
                person_facts.iter().collect()
            };

            if !facts_to_show.is_empty() {
                lines.push(format!("### {}", lx.events_facts));
                lines.push(String::new());

                for fact in &facts_to_show {
                    let label = fact_label(lx, &fact.fact_type);
                    let mut parts = Vec::new();

                    if let Some(date_original) = fact.date_original.as_deref()
                        && !date_original.is_empty()
                    {
                        parts.push(date_original.to_string());
                    }
                    if let Some(place_original) = fact.place_original.as_deref()
                        && !place_original.is_empty()
                    {
                        parts.push(place_original.to_string());
                    }
                    if let Some(fact_value) = fact.fact_value.as_deref() {
                        let trimmed = fact_value.trim();
                        if !trimmed.is_empty() {
                            parts.push(trimmed.to_string());
                        }
                    }

                    if parts.is_empty() {
                        lines.push(format!("- **{label}**"));
                    } else {
                        lines.push(format!("- **{label}:** {}", parts.join(" · ")));
                    }
                }

                let hidden = person_facts.len().saturating_sub(facts_to_show.len());
                if hidden > 0 {
                    lines.push(format!("- *…{hidden} eventos adicionales*"));
                }

                lines.push(String::new());
            }
        }
    }

    // ── Familia ───────────────────────────────────────────────────────────────
    if cfg.show_family {
        let rels = indexes.rel_index.get(pid);
        let has_family = rels.is_some_and(|rel| {
            !rel.father.is_empty()
                || !rel.mother.is_empty()
                || !rel.spouses.is_empty()
                || !rel.children.is_empty()
        });

        if has_family {
            lines.push(format!("### {}", lx.family));
            lines.push(String::new());

            if let Some(rel) = rels {
                // En modo Descending: enfatizar hijos primero
                let show_children_first = cfg.lineage == LineageMode::Descending;

                if show_children_first && !rel.children.is_empty() {
                    render_children(lx, &rel.children, indexes, lines);
                }

                for parent_pid in &rel.father {
                    let parent_name = indexes.persons.get(parent_pid)
                        .and_then(|p| p.name.as_deref()).unwrap_or(lx.unknown);
                    lines.push(format!(
                        "- **{}:** [{parent_name}](#{anchor})",
                        lx.father, anchor = parent_pid.to_lowercase()
                    ));
                }
                for parent_pid in &rel.mother {
                    let parent_name = indexes.persons.get(parent_pid)
                        .and_then(|p| p.name.as_deref()).unwrap_or(lx.unknown);
                    lines.push(format!(
                        "- **{}:** [{parent_name}](#{anchor})",
                        lx.mother, anchor = parent_pid.to_lowercase()
                    ));
                }
                if !rel.spouses.is_empty() {
                    let spouse_names = rel.spouses.iter()
                        .map(|sp| {
                            let n = indexes.persons.get(sp)
                                .and_then(|p| p.name.as_deref()).unwrap_or(lx.unknown);
                            format!("[{n}](#{anchor})", anchor = sp.to_lowercase())
                        })
                        .collect::<Vec<_>>()
                        .join(", ");
                    lines.push(format!("- **{}:** {spouse_names}", lx.spouses));
                }
                if !show_children_first && !rel.children.is_empty() {
                    render_children(lx, &rel.children, indexes, lines);
                }
            }

            lines.push(String::new());
        }
    }

    // ── Notas ─────────────────────────────────────────────────────────────────
    if cfg.show_notes {
        if let Some(person_notes) = indexes.notes_index.get(pid)
            && !person_notes.is_empty()
        {
            let notes_to_show: Vec<_> = if let Some(max) = cfg.max_notes {
                person_notes.iter().take(max).collect()
            } else {
                person_notes.iter().collect()
            };

            if !notes_to_show.is_empty() {
                lines.push(format!("### {}", lx.notes));
                lines.push(String::new());

                for note in &notes_to_show {
                    let trimmed = note.trim();
                    if !trimmed.is_empty() {
                        lines.push(format!("> {trimmed}"));
                        lines.push(String::new());
                    }
                }

                let hidden = person_notes.iter()
                    .filter(|n| !n.trim().is_empty())
                    .count()
                    .saturating_sub(notes_to_show.len());
                if hidden > 0 {
                    lines.push(format!("*…{hidden} notas adicionales*"));
                    lines.push(String::new());
                }
            }
        }
    }

    // ── Fuentes ───────────────────────────────────────────────────────────────
    if cfg.show_sources {
        if let Some(person_sources) = indexes.sources_index.get(pid)
            && !person_sources.is_empty()
        {
            lines.push(format!("### {}", lx.sources));
            lines.push(String::new());

            for src in person_sources {
                let title = src.title.as_deref().unwrap_or("").trim();
                let title = if title.is_empty() { "Source" } else { title };
                let url = src.url.as_deref().unwrap_or("").trim();

                if cfg.narrative == NarrativeType::Documentary && !url.is_empty() {
                    // En modo documental: URL completa visible
                    lines.push(format!("- **{title}**"));
                    lines.push(format!("  - URL: {url}"));
                } else if url.is_empty() {
                    lines.push(format!("- {title}"));
                } else {
                    lines.push(format!("- [{title}]({url})"));
                }
            }

            lines.push(String::new());
        }
    }

    lines.push(String::new());
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Renderiza entrada compacta (solo datos clave en pocas líneas).
fn render_compact_entry(
    lx: &BookI18n,
    pid: &str,
    person: &PersonRow,
    indexes: &BookIndexes,
    root_pid: &Option<String>,
    lines: &mut Vec<String>,
) {
    if root_pid.as_deref() == Some(pid) {
        lines.push(format!("⭐ *{}*", lx.root_marker));
    }

    let mut info = Vec::new();
    if let Some(d) = person.birth_date.as_deref() { info.push(format!("{}: {d}", lx.birth_date)); }
    if let Some(p) = person.birth_place.as_deref() { info.push(format!("{}: {p}", lx.birth_place)); }
    if let Some(d) = person.death_date.as_deref() { info.push(format!("{}: {d}", lx.death_date)); }
    if !info.is_empty() {
        lines.push(info.join(" · "));
    }

    if let Some(rels) = indexes.rel_index.get(pid) {
        let parents: Vec<String> = rels.father.iter().chain(rels.mother.iter())
            .filter_map(|ppid| indexes.persons.get(ppid).and_then(|p| p.name.as_deref()).map(str::to_string))
            .collect();
        if !parents.is_empty() {
            lines.push(format!("{}: {}", lx.father, parents.join(", ")));
        }
    }
}

/// Renderiza lista de hijos.
fn render_children(
    lx: &BookI18n,
    children: &[String],
    indexes: &BookIndexes,
    lines: &mut Vec<String>,
) {
    let child_names = children.iter()
        .map(|child_pid| {
            let child_name = indexes.persons.get(child_pid)
                .and_then(|p| p.name.as_deref()).unwrap_or(lx.unknown);
            format!("[{child_name}](#{anchor})", anchor = child_pid.to_lowercase())
        })
        .collect::<Vec<_>>()
        .join(", ");
    lines.push(format!("- **{}:** {child_names}", lx.children));
}

/// Genera párrafo narrativo biográfico para nivel Detailed/Documentary.
fn build_narrative_paragraph(
    lx: &BookI18n,
    pid: &str,
    person: &PersonRow,
    indexes: &BookIndexes,
    _generation_map: &HashMap<String, i32>,
) -> Option<String> {
    let name = person.name.as_deref().unwrap_or(lx.unknown);
    let mut parts = Vec::new();

    // Contexto de nacimiento
    match (person.birth_date.as_deref(), person.birth_place.as_deref()) {
        (Some(date), Some(place)) => parts.push(format!("Nació el {date} en {place}.")),
        (Some(date), None) => parts.push(format!("Nació el {date}.")),
        (None, Some(place)) => parts.push(format!("Oriundo de {place}.")),
        _ => {}
    }

    // Cónyuge(s)
    if let Some(rels) = indexes.rel_index.get(pid) {
        let spouse_names: Vec<String> = rels.spouses.iter()
            .filter_map(|sp| indexes.persons.get(sp).and_then(|p| p.name.as_deref()).map(str::to_string))
            .collect();
        if !spouse_names.is_empty() {
            parts.push(format!("Casado/a con {}.", spouse_names.join(" y ")));
        }
        if !rels.children.is_empty() {
            parts.push(format!("Tuvo {} hijo(s) registrado(s).", rels.children.len()));
        }
    }

    // Muerte
    match (person.death_date.as_deref(), person.death_place.as_deref()) {
        (Some(date), Some(place)) => parts.push(format!("Falleció el {date} en {place}.")),
        (Some(date), None) => parts.push(format!("Falleció el {date}.")),
        _ => {}
    }

    if parts.is_empty() {
        None
    } else {
        Some(format!("*{name}* — {}", parts.join(" ")))
    }
}

// ---------------------------------------------------------------------------
// F6: sección genética
// ---------------------------------------------------------------------------

/// Renderiza la sección genética completa del libro según el nivel configurado.
pub(super) fn render_dna_section_lines(dna: &BookDnaData, lines: &mut Vec<String>) {
    if dna.level == DnaBookLevel::None || dna.total_matches == 0 && dna.y_haplogroup.is_none() && dna.mt_haplogroup.is_none() {
        return;
    }

    lines.push(String::new());
    lines.push("---".to_string());
    lines.push(String::new());
    lines.push("## Análisis genético".to_string());
    lines.push(String::new());

    // ── Haplogrupos ───────────────────────────────────────────────────────────
    let has_haplo = dna.y_haplogroup.is_some() || dna.mt_haplogroup.is_some();
    if has_haplo {
        lines.push("### Haplogrupos".to_string());
        lines.push(String::new());
        if let Some(y) = &dna.y_haplogroup {
            lines.push(format!("- **Y-ADN (línea paterna):** {y}"));
        }
        if let Some(mt) = &dna.mt_haplogroup {
            lines.push(format!("- **ADN mitocondrial (línea materna):** {mt}"));
        }
        lines.push(String::new());
    }

    // ── Resumen de coincidencias ──────────────────────────────────────────────
    if dna.total_matches > 0 {
        lines.push("### Coincidencias genéticas".to_string());
        lines.push(String::new());
        lines.push(format!("- **Total de coincidencias registradas:** {}", dna.total_matches));

        if let (Some(min), Some(max)) = (dna.min_cm, dna.max_cm) {
            lines.push(format!("- **Rango de ADN compartido:** {min:.1}–{max:.1} cM"));
        }

        if dna.tree_confirmed_count > 0 {
            lines.push(format!(
                "- **Vinculadas al árbol genealógico:** {} coincidencia(s) confirmada(s)",
                dna.tree_confirmed_count
            ));
        }

        if dna.conflict_count > 0 {
            lines.push(format!(
                "- ⚠️ **Conflictos árbol-ADN detectados:** {}",
                dna.conflict_count
            ));
        }

        lines.push(String::new());
    }

    // ── Top matches (Summary+) ────────────────────────────────────────────────
    if !dna.top_matches.is_empty() && dna.level != DnaBookLevel::None {
        let header = match dna.level {
            DnaBookLevel::Summary => "### Principales coincidencias",
            _ => "### Coincidencias detalladas",
        };
        lines.push(header.to_string());
        lines.push(String::new());

        for m in &dna.top_matches {
            let cm_str = m.total_cm.map(|c| format!("{c:.1} cM")).unwrap_or_default();
            let rel_str = m.relationship.as_deref().unwrap_or("").to_string();
            let side_str = m.side.as_deref()
                .map(|s| format!(" · {s}"))
                .unwrap_or_default();
            let tree_str = m.tree_person.as_deref()
                .map(|p| format!(" → *árbol: {p}*"))
                .unwrap_or_default();

            let mut parts = Vec::new();
            if !cm_str.is_empty() { parts.push(cm_str); }
            if !rel_str.is_empty() { parts.push(rel_str); }

            if parts.is_empty() {
                lines.push(format!("- **{}**{side_str}{tree_str}", m.name));
            } else {
                lines.push(format!(
                    "- **{}** — {}{side_str}{tree_str}",
                    m.name,
                    parts.join(" · ")
                ));
            }
        }

        let shown = dna.top_matches.len();
        let hidden = dna.total_matches.saturating_sub(shown);
        if hidden > 0 {
            lines.push(format!("- *…{hidden} coincidencias adicionales no mostradas*"));
        }

        lines.push(String::new());
    }

    // ── Hipótesis MRCA (Technical) ────────────────────────────────────────────
    if dna.level == DnaBookLevel::Technical && !dna.mrca_hypotheses.is_empty() {
        lines.push("### Hipótesis de antepasado común (MRCA)".to_string());
        lines.push(String::new());

        for h in &dna.mrca_hypotheses {
            lines.push(format!(
                "- **{}** — puntuación: {:.1} · coincidencias convergentes: {}",
                h.candidate_name, h.rank_score, h.converging_matches
            ));
        }

        lines.push(String::new());
    }
}
