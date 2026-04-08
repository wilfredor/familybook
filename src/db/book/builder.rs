use std::collections::{HashMap, HashSet, VecDeque};

use anyhow::{Context, Result};
use rusqlite::Connection;

use super::book_i18n::i18n_for;
use super::page_model::{
    BookSelection, BookSelectionConfig, DataQuality, PersonScore, SelectionScope, SelectionType,
    UncertainDataTreatment,
};
use super::queries::{PersonRow, Relationships};
use super::renderer::{
    RenderConfig, render_dna_section_lines, render_person_entry_lines,
    render_person_entry_lines_configured, render_toc_lines,
};

// ---------------------------------------------------------------------------
// Book assembly
// ---------------------------------------------------------------------------

#[allow(clippy::literal_string_with_formatting_args)]
/// Etapas de progreso para el callback F7.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProgressStage {
    Selecting,
    Building { current: usize, total: usize },
    Rendering,
}

/// Resultado resumido de generación (F7).
#[derive(Debug, Clone, Default)]
pub struct GenerationSummary {
    pub persons_included: usize,
    pub persons_appendix: usize,
    pub persons_excluded: usize,
    pub estimated_pages: usize,
    pub warnings: Vec<String>,
}

/// Genera el libro y llama `progress_fn` en cada etapa (F7).
pub fn generate_book_markdown_with_progress(
    conn: &Connection,
    root_person_id: Option<&str>,
    lang: &str,
    config: Option<&BookSelectionConfig>,
    mut progress_fn: impl FnMut(ProgressStage),
) -> Result<(String, GenerationSummary)> {
    progress_fn(ProgressStage::Selecting);
    let (markdown, summary) =
        generate_book_markdown_inner(conn, root_person_id, lang, config, &mut progress_fn)?;
    progress_fn(ProgressStage::Rendering);
    Ok((markdown, summary))
}

pub fn generate_book_markdown(
    conn: &Connection,
    root_person_id: Option<&str>,
    lang: &str,
    config: Option<&BookSelectionConfig>,
) -> Result<String> {
    let (md, _) =
        generate_book_markdown_inner(conn, root_person_id, lang, config, &mut |_| {})?;
    Ok(md)
}

fn generate_book_markdown_inner(
    conn: &Connection,
    root_person_id: Option<&str>,
    lang: &str,
    config: Option<&BookSelectionConfig>,
    progress_fn: &mut impl FnMut(ProgressStage),
) -> Result<(String, GenerationSummary)> {
    let lx = i18n_for(lang);
    let indexes = super::queries::load_book_indexes(conn)?;

    let mut root_pid = root_person_id
        .filter(|candidate| !candidate.trim().is_empty())
        .map(str::to_string);
    if root_pid
        .as_ref()
        .is_none_or(|candidate| !indexes.persons.contains_key(candidate))
    {
        root_pid = super::queries::default_root_person_id(conn)
            .context("query default root person id for book")?;
        if root_pid.is_none() {
            root_pid = indexes.first_person_id.clone();
        }
    }

    // ── F3: selección automática de contenido ────────────────────────────────
    let selection = config.map(|cfg| {
        select_persons_for_book(cfg, &root_pid, &indexes)
    });

    let (ordered_pids, generation_map) =
        build_ordered_pids(&root_pid, &indexes.persons, &indexes.rel_index);

    // Filtrar según selección (si hay config)
    let ordered_pids: Vec<String> = if let Some(ref sel) = selection {
        ordered_pids
            .into_iter()
            .filter(|pid| !sel.excluded_pids.contains(pid))
            .collect()
    } else {
        ordered_pids
    };

    let total_count = indexes.persons.len();
    let root_name = root_pid
        .as_ref()
        .and_then(|pid| indexes.persons.get(pid))
        .and_then(|person| person.name.clone())
        .unwrap_or_else(|| lx.unknown.to_string());

    let today = super::queries::today_string(conn).context("query current date for book")?;

    let mut lines = Vec::new();

    lines.push(format!(
        "# {}",
        lx.book_title.replace("{name}", root_name.as_str())
    ));
    lines.push(String::new());
    lines.push(format!(
        "*{}*",
        lx.generated_by
            .replace("{date}", &today)
            .replace("{count}", &total_count.to_string())
    ));
    lines.push(String::new());

    // Main body
    let main_pids: Vec<&String> = if let Some(ref sel) = selection {
        ordered_pids
            .iter()
            .filter(|pid| !sel.appendix_pids.contains(pid))
            .collect()
    } else {
        ordered_pids.iter().collect()
    };

    let main_pids_owned: Vec<String> = main_pids.into_iter().cloned().collect();

    // F4 + F5: construir RenderConfig según tipo+nivel+tratamiento
    let render_cfg = config.map(|c| {
        RenderConfig::for_book_with_treatment(c.book_type, c.detail, c.uncertain_treatment)
    });

    render_toc_lines(
        lx,
        &main_pids_owned,
        &indexes.persons,
        &generation_map,
        &root_pid,
        &mut lines,
    );

    lines.push(String::new());

    // ── F7: emitir progreso Building ─────────────────────────────────────────
    let total_to_build = main_pids_owned.len();
    for (i, pid) in main_pids_owned.iter().enumerate() {
        // Emitir cada ~10% del total para no saturar la UI
        if total_to_build > 0 && i % (total_to_build / 10).max(1) == 0 {
            progress_fn(ProgressStage::Building { current: i, total: total_to_build });
        }
        if let Some(ref rc) = render_cfg {
            render_person_entry_lines_configured(
                lx, pid, &indexes, &generation_map, &root_pid, &mut lines, rc,
            );
        } else {
            render_person_entry_lines(lx, pid, &indexes, &generation_map, &root_pid, &mut lines);
        }
    }

    // Appendix
    let (appendix_count, excluded_count) = if let Some(ref sel) = selection {
        let appendix_pids: Vec<String> = ordered_pids
            .iter()
            .filter(|pid| sel.appendix_pids.contains(*pid))
            .cloned()
            .collect();
        let appendix_len = appendix_pids.len();
        let excluded_len = sel.excluded_pids.len();
        if !appendix_pids.is_empty() {
            lines.push(String::new());
            lines.push("---".to_string());
            lines.push(String::new());
            lines.push("## Apéndice: ramas adicionales".to_string());
            lines.push(String::new());
            let appendix_cfg = RenderConfig::for_book_with_treatment(
                config.map(|c| c.book_type).unwrap_or(SelectionType::FamilyGeneral),
                super::page_model::SelectionDetail::Summary,
                config.map(|c| c.uncertain_treatment).unwrap_or_default(),
            );
            for pid in &appendix_pids {
                render_person_entry_lines_configured(
                    lx, pid, &indexes, &generation_map, &root_pid, &mut lines, &appendix_cfg,
                );
            }
        }
        (appendix_len, excluded_len)
    } else {
        (0, 0)
    };

    // ── F6: sección genética ──────────────────────────────────────────────────
    if let Some(cfg) = config {
        let root_name_str = root_pid
            .as_ref()
            .and_then(|pid| indexes.persons.get(pid))
            .and_then(|p| p.name.as_deref())
            .unwrap_or("?");
        match super::dna_section::build_dna_section(conn, &root_pid, root_name_str, cfg) {
            Ok(Some(dna_data)) => render_dna_section_lines(&dna_data, &mut lines),
            Ok(None) => {}
            Err(e) => {
                lines.push(format!("\n> *Nota: sección genética no disponible ({e:#})*\n"));
            }
        }
    }

    let markdown = lines.join("\n");

    // ── F7: resumen de resultado ──────────────────────────────────────────────
    let estimated_pages = (markdown.len() / 3000).max(1);
    let summary = GenerationSummary {
        persons_included: total_to_build,
        persons_appendix: appendix_count,
        persons_excluded: excluded_count,
        estimated_pages,
        warnings: Vec::new(),
    };

    Ok((markdown, summary))
}

// ---------------------------------------------------------------------------
// F3: Motor de selección automática
// ---------------------------------------------------------------------------

/// Selecciona y prioriza personas según la configuración del libro.
pub(super) fn select_persons_for_book(
    config: &BookSelectionConfig,
    root_pid: &Option<String>,
    indexes: &super::queries::BookIndexes,
) -> BookSelection {
    let raw_scores = super::queries::score_persons(indexes);
    let total_in_db = indexes.persons.len();

    // ── 1. Calcular línea directa (ancestros + descendientes de root) ─────────
    let direct_ancestors = root_pid
        .as_ref()
        .map(|root| collect_ancestors(root, &indexes.rel_index))
        .unwrap_or_default();

    let direct_descendants = root_pid
        .as_ref()
        .map(|root| collect_descendants(root, &indexes.rel_index))
        .unwrap_or_default();

    // ── 2. Filtrar según BookType ─────────────────────────────────────────────
    let type_allowed: HashSet<&str> = indexes
        .persons
        .keys()
        .filter(|pid| {
            let pid_str = pid.as_str();
            match config.book_type {
                SelectionType::Ancestors => direct_ancestors.contains(pid_str) || root_pid.as_deref() == Some(pid_str),
                SelectionType::Descendants => direct_descendants.contains(pid_str) || root_pid.as_deref() == Some(pid_str),
                SelectionType::FamilyGeneral | SelectionType::Chronological | SelectionType::WithDna => true,
                SelectionType::BySurname => {
                    // Incluir solo personas con mismo apellido que root
                    let root_surname = root_pid
                        .as_ref()
                        .and_then(|r| indexes.persons.get(r))
                        .and_then(|p| p.name.as_deref())
                        .and_then(|n| n.split_whitespace().last())
                        .unwrap_or("");
                    if root_surname.is_empty() { return true; }
                    indexes
                        .persons
                        .get(pid_str)
                        .and_then(|p| p.name.as_deref())
                        .and_then(|n| n.split_whitespace().last())
                        .map(|s| s.eq_ignore_ascii_case(root_surname))
                        .unwrap_or(false)
                }
            }
        })
        .map(|s| s.as_str())
        .collect();

    // ── 3. Umbrales de puntuación según scope ────────────────────────────────
    let min_score: u32 = match config.scope {
        SelectionScope::Short => 6,    // solo personas con datos básicos
        SelectionScope::Medium => 2,   // excluir solo completamente vacías
        SelectionScope::Complete => 0, // incluir todas
    };

    // Límite de personas en cuerpo principal para Short
    let max_main: Option<usize> = match config.scope {
        SelectionScope::Short => Some(50),
        SelectionScope::Medium => Some(200),
        SelectionScope::Complete => None,
    };

    // ── 4. Umbral para relegar a apéndice ────────────────────────────────────
    let appendix_score_threshold: u32 = match config.scope {
        SelectionScope::Short => 10,
        SelectionScope::Medium => 4,
        SelectionScope::Complete => 0, // nada al apéndice en completo
    };

    // ── 5. Construir scores con flags ─────────────────────────────────────────
    let mut scores: HashMap<String, PersonScore> = indexes
        .persons
        .keys()
        .map(|pid| {
            let raw = raw_scores.get(pid).copied().unwrap_or(0);
            let is_direct_line = direct_ancestors.contains(pid.as_str())
                || direct_descendants.contains(pid.as_str())
                || root_pid.as_deref() == Some(pid.as_str());
            (
                pid.clone(),
                PersonScore {
                    score: raw,
                    is_direct_line,
                    is_structural: false, // se calcula luego
                },
            )
        })
        .collect();

    // ── 6. Clasificar personas ────────────────────────────────────────────────
    let mut excluded_pids: HashSet<String> = HashSet::new();
    let mut appendix_pids: Vec<String> = Vec::new();
    let mut main_candidates: Vec<(String, u32)> = Vec::new();

    for (pid, person_score) in &scores {
        if !type_allowed.contains(pid.as_str()) {
            excluded_pids.insert(pid.clone());
            continue;
        }

        let raw = person_score.score;

        // Siempre incluir línea directa en cuerpo principal
        if person_score.is_direct_line {
            main_candidates.push((pid.clone(), raw));
            continue;
        }

        if raw < min_score {
            // Excluir completamente si puntaje muy bajo
            excluded_pids.insert(pid.clone());
        } else if config.scope != SelectionScope::Complete && raw < appendix_score_threshold {
            // Relegar a apéndice si puntaje moderado
            appendix_pids.push(pid.clone());
        } else {
            main_candidates.push((pid.clone(), raw));
        }
    }

    // ── 7. Ordenar cuerpo principal por score desc y aplicar límite ──────────
    main_candidates.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let main_pids: Vec<String> = if let Some(limit) = max_main {
        main_candidates.into_iter().take(limit).map(|(pid, _)| pid).collect()
    } else {
        main_candidates.into_iter().map(|(pid, _)| pid).collect()
    };

    // Marcar como estructurales los que conectan ramas incluidas
    let included: HashSet<&str> = main_pids.iter().map(|s| s.as_str()).collect();
    for pid in &main_pids {
        if let Some(ps) = scores.get_mut(pid) {
            ps.is_structural = is_structurally_required(pid, &included, &indexes.rel_index);
        }
    }

    // ── 8. F5: aplicar tratamiento de datos inciertos ─────────────────────────
    let quality_map = super::queries::classify_person_data_quality(indexes);

    let (main_pids, appendix_pids) = match config.uncertain_treatment {
        UncertainDataTreatment::Hide => {
            // Excluir personas con calidad muy baja (Inferred sin relaciones)
            let filtered: Vec<String> = main_pids
                .into_iter()
                .filter(|pid| {
                    // Siempre conservar línea directa
                    scores.get(pid).is_some_and(|s| s.is_direct_line)
                        || quality_map
                            .get(pid)
                            .is_none_or(|q| !matches!(q, DataQuality::Inferred))
                })
                .collect();
            (filtered, appendix_pids)
        }
        UncertainDataTreatment::MoveToAppendix => {
            // Mover personas Uncertain/Inferred (no línea directa) al apéndice
            let mut new_main = Vec::new();
            let mut new_appendix = appendix_pids;
            for pid in main_pids {
                let is_direct = scores.get(&pid).is_some_and(|s| s.is_direct_line);
                let quality = quality_map.get(&pid).copied().unwrap_or_default();
                if !is_direct && quality.is_uncertain() {
                    new_appendix.push(pid);
                } else {
                    new_main.push(pid);
                }
            }
            (new_main, new_appendix)
        }
        UncertainDataTreatment::ShowWithMark => {
            // Sin cambios en selección — el renderer añade marcadores (ver F5 renderer)
            (main_pids, appendix_pids)
        }
    };

    BookSelection {
        main_pids,
        appendix_pids,
        excluded_pids,
        scores,
        total_in_db,
    }
}

/// Recoge todos los ancestros (BFS ascendente) desde una raíz.
fn collect_ancestors(
    root: &str,
    rel_index: &HashMap<String, Relationships>,
) -> HashSet<String> {
    let mut visited = HashSet::new();
    let mut queue = VecDeque::from([root.to_string()]);
    while let Some(pid) = queue.pop_front() {
        if visited.contains(&pid) { continue; }
        visited.insert(pid.clone());
        if let Some(rels) = rel_index.get(&pid) {
            for parent in rels.father.iter().chain(rels.mother.iter()) {
                if !visited.contains(parent) {
                    queue.push_back(parent.clone());
                }
            }
        }
    }
    visited
}

/// Recoge todos los descendientes (BFS descendente) desde una raíz.
fn collect_descendants(
    root: &str,
    rel_index: &HashMap<String, Relationships>,
) -> HashSet<String> {
    let mut visited = HashSet::new();
    let mut queue = VecDeque::from([root.to_string()]);
    while let Some(pid) = queue.pop_front() {
        if visited.contains(&pid) { continue; }
        visited.insert(pid.clone());
        if let Some(rels) = rel_index.get(&pid) {
            for child in &rels.children {
                if !visited.contains(child) {
                    queue.push_back(child.clone());
                }
            }
        }
    }
    visited
}

/// True si la persona conecta a otras personas incluidas (es nodo de paso).
fn is_structurally_required(
    pid: &str,
    included: &HashSet<&str>,
    rel_index: &HashMap<String, Relationships>,
) -> bool {
    let Some(rels) = rel_index.get(pid) else { return false; };
    let connected: usize = rels.children.iter()
        .filter(|c| included.contains(c.as_str()))
        .count()
        + rels.father.iter().filter(|f| included.contains(f.as_str())).count()
        + rels.mother.iter().filter(|m| included.contains(m.as_str())).count();
    connected >= 2
}

// ---------------------------------------------------------------------------
// Ordering / pagination
// ---------------------------------------------------------------------------

pub(super) fn build_ordered_pids(
    root_pid: &Option<String>,
    persons: &HashMap<String, PersonRow>,
    rel_index: &HashMap<String, Relationships>,
) -> (Vec<String>, HashMap<String, i32>) {
    let mut generation_map: HashMap<String, i32> = HashMap::new();

    if let Some(root) = root_pid {
        let mut queue_up: VecDeque<(String, i32)> = VecDeque::from([(root.clone(), 0)]);
        let mut visited = HashSet::new();

        while let Some((pid, generation)) = queue_up.pop_front() {
            if visited.contains(&pid) {
                continue;
            }
            visited.insert(pid.clone());
            generation_map.insert(pid.clone(), generation);

            if let Some(rels) = rel_index.get(&pid) {
                for parent_id in rels.father.iter().chain(rels.mother.iter()) {
                    if !visited.contains(parent_id) {
                        queue_up.push_back((parent_id.clone(), generation - 1));
                    }
                }
            }
        }

        let mut queue_down: VecDeque<(String, i32)> = VecDeque::from([(root.clone(), 0)]);
        let mut visited_down = HashSet::from([root.clone()]);

        while let Some((pid, generation)) = queue_down.pop_front() {
            if let Some(rels) = rel_index.get(&pid) {
                for child_id in &rels.children {
                    if !visited_down.contains(child_id) {
                        visited_down.insert(child_id.clone());
                        generation_map
                            .entry(child_id.clone())
                            .or_insert(generation + 1);
                        queue_down.push_back((child_id.clone(), generation + 1));
                    }
                }
            }
        }

        for pid in visited.union(&visited_down) {
            generation_map.entry(pid.clone()).or_insert(0);
        }

        for pid in persons.keys() {
            generation_map.entry(pid.clone()).or_insert(0);
        }

        let mut ids: Vec<String> = persons.keys().cloned().collect();
        ids.sort_by(|left, right| {
            let left_gen = generation_map.get(left).copied().unwrap_or(0);
            let right_gen = generation_map.get(right).copied().unwrap_or(0);
            let left_name = persons
                .get(left)
                .and_then(|person| person.name.as_deref())
                .unwrap_or("");
            let right_name = persons
                .get(right)
                .and_then(|person| person.name.as_deref())
                .unwrap_or("");
            left_gen
                .cmp(&right_gen)
                .then_with(|| left_name.cmp(right_name))
                .then_with(|| left.cmp(right))
        });
        (ids, generation_map)
    } else {
        let mut ids: Vec<String> = persons.keys().cloned().collect();
        ids.sort_by(|left, right| {
            let left_name = persons
                .get(left)
                .and_then(|person| person.name.as_deref())
                .unwrap_or("");
            let right_name = persons
                .get(right)
                .and_then(|person| person.name.as_deref())
                .unwrap_or("");
            left_name.cmp(right_name).then_with(|| left.cmp(right))
        });

        for pid in &ids {
            generation_map.insert(pid.clone(), 0);
        }
        (ids, generation_map)
    }
}
