use std::collections::{HashMap, HashSet, VecDeque};

use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension};

use crate::db::external_payloads;
use crate::db::person_facts;

struct BookI18n {
    lang: &'static str,
    book_title: &'static str,
    generated_by: &'static str,
    toc: &'static str,
    personal_info: &'static str,
    events_facts: &'static str,
    family: &'static str,
    notes: &'static str,
    sources: &'static str,
    birth_date: &'static str,
    birth_place: &'static str,
    death_date: &'static str,
    death_place: &'static str,
    gender: &'static str,
    father: &'static str,
    mother: &'static str,
    spouses: &'static str,
    children: &'static str,
    unknown: &'static str,
    root_marker: &'static str,
    generation_label: &'static str,
    gen_name_default_anc: &'static str,
    gen_name_default_desc: &'static str,
}

const ES_I18N: BookI18n = BookI18n {
    lang: "es",
    book_title: "Libro Genealógico de {name}",
    generated_by: "Generado con FamilyBook · {date} · {count} personas",
    toc: "Tabla de Contenidos",
    personal_info: "Información personal",
    events_facts: "Eventos y hechos",
    family: "Familia",
    notes: "Notas",
    sources: "Fuentes",
    birth_date: "Nacimiento",
    birth_place: "Lugar de nacimiento",
    death_date: "Fallecimiento",
    death_place: "Lugar de fallecimiento",
    gender: "Género",
    father: "Padre",
    mother: "Madre",
    spouses: "Cónyuge(s)",
    children: "Hijos",
    unknown: "Desconocido",
    root_marker: "Persona raíz",
    generation_label: "Generación {roman} — {name}",
    gen_name_default_anc: "Antecesores (gen. {n})",
    gen_name_default_desc: "Descendientes (gen. {n})",
};

const EN_I18N: BookI18n = BookI18n {
    lang: "en",
    book_title: "Genealogical Book of {name}",
    generated_by: "Generated with FamilyBook · {date} · {count} people",
    toc: "Table of Contents",
    personal_info: "Personal information",
    events_facts: "Events & facts",
    family: "Family",
    notes: "Notes",
    sources: "Sources",
    birth_date: "Birth date",
    birth_place: "Birth place",
    death_date: "Death date",
    death_place: "Death place",
    gender: "Gender",
    father: "Father",
    mother: "Mother",
    spouses: "Spouse(s)",
    children: "Children",
    unknown: "Unknown",
    root_marker: "Root person",
    generation_label: "Generation {roman} — {name}",
    gen_name_default_anc: "Ancestors (gen. {n})",
    gen_name_default_desc: "Descendants (gen. {n})",
};

#[derive(Clone)]
struct PersonRow {
    person_id: String,
    name: Option<String>,
    gender: Option<String>,
    lifespan: Option<String>,
    birth_date: Option<String>,
    birth_place: Option<String>,
    death_date: Option<String>,
    death_place: Option<String>,
}

#[derive(Default)]
struct Relationships {
    father: Vec<String>,
    mother: Vec<String>,
    spouses: Vec<String>,
    children: Vec<String>,
}

struct FactRow {
    fact_type: String,
    date_original: Option<String>,
    place_original: Option<String>,
    fact_value: Option<String>,
}

struct SourceRow {
    title: Option<String>,
    url: Option<String>,
}

#[allow(clippy::literal_string_with_formatting_args)]
pub fn generate_book_markdown(
    conn: &Connection,
    root_person_id: Option<&str>,
    lang: &str,
) -> Result<String> {
    let lx = i18n_for(lang);
    let indexes = load_book_indexes(conn)?;

    let mut root_pid = root_person_id
        .filter(|candidate| !candidate.trim().is_empty())
        .map(str::to_string);
    if root_pid
        .as_ref()
        .is_none_or(|candidate| !indexes.persons.contains_key(candidate))
    {
        root_pid = default_root_person_id(conn).context("query default root person id for book")?;
        if root_pid.is_none() {
            root_pid = indexes.first_person_id.clone();
        }
    }

    let (ordered_pids, generation_map) =
        build_ordered_pids(&root_pid, &indexes.persons, &indexes.rel_index);

    let total_count = indexes.persons.len();
    let root_name = root_pid
        .as_ref()
        .and_then(|pid| indexes.persons.get(pid))
        .and_then(|person| person.name.clone())
        .unwrap_or_else(|| lx.unknown.to_string());

    let today = today_string(conn).context("query current date for book")?;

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

    render_toc_lines(lx, &ordered_pids, &indexes.persons, &generation_map, &root_pid, &mut lines);

    lines.push(String::new());

    for pid in &ordered_pids {
        render_person_entry_lines(
            lx,
            pid,
            &indexes,
            &generation_map,
            &root_pid,
            &mut lines,
        );
    }

    Ok(lines.join("\n"))
}

struct BookIndexes {
    persons: HashMap<String, PersonRow>,
    first_person_id: Option<String>,
    rel_index: HashMap<String, Relationships>,
    notes_index: HashMap<String, Vec<String>>,
    sources_index: HashMap<String, Vec<SourceRow>>,
    facts_index: HashMap<String, Vec<FactRow>>,
}

fn load_book_indexes(conn: &Connection) -> Result<BookIndexes> {
    let mut persons_stmt = conn
        .prepare(
            "
            SELECT person_id, name, gender, lifespan, birth_date, birth_place,
                   death_date, death_place
            FROM persons
            ORDER BY name COLLATE NOCASE, person_id
            ",
        )
        .context("prepare book persons")?;

    let persons_rows = persons_stmt
        .query_map([], |row| {
            Ok(PersonRow {
                person_id: row.get(0)?,
                name: row.get(1)?,
                gender: row.get(2)?,
                lifespan: row.get(3)?,
                birth_date: row.get(4)?,
                birth_place: row.get(5)?,
                death_date: row.get(6)?,
                death_place: row.get(7)?,
            })
        })
        .context("query book persons")?
        .collect::<rusqlite::Result<Vec<_>>>()
        .context("collect book persons")?;

    let mut persons = HashMap::new();
    let mut first_person_id = None;
    for person in persons_rows {
        if first_person_id.is_none() {
            first_person_id = Some(person.person_id.clone());
        }
        persons.insert(person.person_id.clone(), person);
    }

    let mut rel_stmt = conn
        .prepare(
            "
            SELECT person_id, relation_type, related_person_id
            FROM relationships
            ",
        )
        .context("prepare book relationships")?;

    let rel_rows = rel_stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Option<String>>(1)?.unwrap_or_default(),
                row.get::<_, String>(2)?,
            ))
        })
        .context("query book relationships")?;

    let mut rel_index: HashMap<String, Relationships> = HashMap::new();
    for row in rel_rows {
        let (pid, relation_type, related_pid) = row.context("decode book relationship row")?;
        let rels = rel_index.entry(pid).or_default();
        match relation_type.as_str() {
            "father" => rels.father.push(related_pid),
            "mother" => rels.mother.push(related_pid),
            "spouses" | "spouse" => rels.spouses.push(related_pid),
            "children" | "child" => rels.children.push(related_pid),
            _ => {}
        }
    }

    let notes_text_column = if table_has_column(conn, "person_notes", "note_text")
        .context("inspect person_notes columns for book")?
    {
        "note_text"
    } else {
        "text_value"
    };
    let notes_sql = format!("SELECT person_id, {notes_text_column} FROM person_notes");
    let mut notes_stmt = conn.prepare(&notes_sql).context("prepare book notes")?;

    let note_rows = notes_stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Option<String>>(1)?.unwrap_or_default(),
            ))
        })
        .context("query book notes")?;

    let mut notes_index: HashMap<String, Vec<String>> = HashMap::new();
    for row in note_rows {
        let (person_id, note_text) = row.context("decode book note row")?;
        notes_index.entry(person_id).or_default().push(note_text);
    }

    let source_has_url_column = table_has_column(conn, "person_sources", "url")
        .context("inspect person_sources columns for book")?;
    let source_sql = if source_has_url_column {
        "SELECT person_id, title, url FROM person_sources".to_string()
    } else {
        "SELECT person_id, title, raw_json FROM person_sources".to_string()
    };
    let mut sources_stmt = conn.prepare(&source_sql).context("prepare book sources")?;

    let source_rows = sources_stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Option<String>>(1)?,
                row.get::<_, Option<String>>(2)?,
            ))
        })
        .context("query book sources")?;

    let mut sources_index: HashMap<String, Vec<SourceRow>> = HashMap::new();
    for row in source_rows {
        let (person_id, title, value) = row.context("decode book source row")?;
        let url = if source_has_url_column {
            value.as_deref().and_then(trim_non_empty)
        } else {
            external_payloads::extract_source_url(value.as_deref())
        };
        sources_index
            .entry(person_id)
            .or_default()
            .push(SourceRow { title, url });
    }

    let mut facts_index: HashMap<String, Vec<FactRow>> = HashMap::new();
    for person_id in persons.keys() {
        let facts = person_facts::list_person_facts_compat(conn, person_id)
            .with_context(|| format!("list book facts for {person_id}"))?;

        if facts.is_empty() {
            continue;
        }

        let mapped = facts
            .into_iter()
            .map(|fact| FactRow {
                fact_type: fact.fact_type,
                date_original: fact.date_original,
                place_original: fact.place_original,
                fact_value: fact.fact_value,
            })
            .collect();

        facts_index.insert(person_id.clone(), mapped);
    }

    Ok(BookIndexes {
        persons,
        first_person_id,
        rel_index,
        notes_index,
        sources_index,
        facts_index,
    })
}

fn build_ordered_pids(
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
                        generation_map.entry(child_id.clone()).or_insert(generation + 1);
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

fn render_toc_lines(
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

#[allow(clippy::literal_string_with_formatting_args)]
fn render_person_entry_lines(
    lx: &BookI18n,
    pid: &str,
    indexes: &BookIndexes,
    generation_map: &HashMap<String, i32>,
    root_pid: &Option<String>,
    lines: &mut Vec<String>,
) {
    let Some(person) = indexes.persons.get(pid) else {
        return;
    };
    let name = person.name.as_deref().unwrap_or(lx.unknown);
    let generation = generation_map.get(pid).copied().unwrap_or(0);
    let gen_label = generation_name(lx, generation);

    lines.push("---".to_string());
    lines.push(String::new());
    lines.push(format!(
        "## {name} {{#{anchor}}}",
        anchor = pid.to_lowercase()
    ));
    lines.push(String::new());

    if root_pid.as_deref() == Some(pid) {
        lines.push(format!("⭐ *{}*", lx.root_marker));
        lines.push(String::new());
    }

    lines.push(format!(
        "**{}**",
        lx.generation_label
            .replace("{roman}", &to_roman(generation.abs()))
            .replace("{name}", &gen_label)
    ));
    lines.push(String::new());

    if let Some(lifespan) = person.lifespan.as_deref() {
        lines.push(format!("*{lifespan}*"));
        lines.push(String::new());
    }

    lines.push(format!("### {}", lx.personal_info));
    lines.push(String::new());

    let gender_raw = person.gender.as_deref().unwrap_or("");
    let gender_label = gender_label(lx, gender_raw);
    if !gender_label.is_empty() {
        lines.push(format!("- **{}:** {}", lx.gender, gender_label));
    }
    if let Some(birth_date) = person.birth_date.as_deref() {
        lines.push(format!("- **{}:** {birth_date}", lx.birth_date));
    }
    if let Some(birth_place) = person.birth_place.as_deref() {
        lines.push(format!("- **{}:** {birth_place}", lx.birth_place));
    }
    if let Some(death_date) = person.death_date.as_deref() {
        lines.push(format!("- **{}:** {death_date}", lx.death_date));
    }
    if let Some(death_place) = person.death_place.as_deref() {
        lines.push(format!("- **{}:** {death_place}", lx.death_place));
    }
    lines.push(String::new());

    if let Some(person_facts) = indexes.facts_index.get(pid)
        && !person_facts.is_empty()
    {
        lines.push(format!("### {}", lx.events_facts));
        lines.push(String::new());

        for fact in person_facts {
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

        lines.push(String::new());
    }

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
            for parent_pid in &rel.father {
                let parent_name = indexes
                    .persons
                    .get(parent_pid)
                    .and_then(|person| person.name.as_deref())
                    .unwrap_or(lx.unknown);
                lines.push(format!(
                    "- **{}:** [{parent_name}](#{anchor})",
                    lx.father,
                    anchor = parent_pid.to_lowercase()
                ));
            }

            for parent_pid in &rel.mother {
                let parent_name = indexes
                    .persons
                    .get(parent_pid)
                    .and_then(|person| person.name.as_deref())
                    .unwrap_or(lx.unknown);
                lines.push(format!(
                    "- **{}:** [{parent_name}](#{anchor})",
                    lx.mother,
                    anchor = parent_pid.to_lowercase()
                ));
            }

            if !rel.spouses.is_empty() {
                let spouse_names = rel
                    .spouses
                    .iter()
                    .map(|spouse_pid| {
                        let spouse_name = indexes
                            .persons
                            .get(spouse_pid)
                            .and_then(|person| person.name.as_deref())
                            .unwrap_or(lx.unknown);
                        format!(
                            "[{spouse_name}](#{anchor})",
                            anchor = spouse_pid.to_lowercase()
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                lines.push(format!("- **{}:** {spouse_names}", lx.spouses));
            }

            if !rel.children.is_empty() {
                let child_names = rel
                    .children
                    .iter()
                    .map(|child_pid| {
                        let child_name = indexes
                            .persons
                            .get(child_pid)
                            .and_then(|person| person.name.as_deref())
                            .unwrap_or(lx.unknown);
                        format!(
                            "[{child_name}](#{anchor})",
                            anchor = child_pid.to_lowercase()
                        )
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                lines.push(format!("- **{}:** {child_names}", lx.children));
            }
        }

        lines.push(String::new());
    }

    if let Some(person_notes) = indexes.notes_index.get(pid)
        && !person_notes.is_empty()
    {
        lines.push(format!("### {}", lx.notes));
        lines.push(String::new());

        for note in person_notes {
            let trimmed = note.trim();
            if trimmed.is_empty() {
                continue;
            }
            lines.push(format!("> {trimmed}"));
            lines.push(String::new());
        }
    }

    if let Some(person_sources) = indexes.sources_index.get(pid)
        && !person_sources.is_empty()
    {
        lines.push(format!("### {}", lx.sources));
        lines.push(String::new());

        for src in person_sources {
            let title = src.title.as_deref().unwrap_or("").trim();
            let title = if title.is_empty() { "Source" } else { title };
            let url = src.url.as_deref().unwrap_or("").trim();
            if url.is_empty() {
                lines.push(format!("- {title}"));
            } else {
                lines.push(format!("- [{title}]({url})"));
            }
        }

        lines.push(String::new());
    }

    lines.push(String::new());
}

fn i18n_for(lang: &str) -> &'static BookI18n {
    if lang == "en" { &EN_I18N } else { &ES_I18N }
}

#[allow(clippy::literal_string_with_formatting_args)]
fn generation_name(lx: &BookI18n, generation: i32) -> String {
    match lx.lang {
        "es" => match generation {
            -7 => "Seventh great-grandparents".to_string(),
            -6 => "Sextos abuelos".to_string(),
            -5 => "Quintos abuelos".to_string(),
            -4 => "Tatarabuelos".to_string(),
            -3 => "Bisabuelos".to_string(),
            -2 => "Abuelos".to_string(),
            -1 => "Padres".to_string(),
            0 => "Root person".to_string(),
            1 => "Hijos".to_string(),
            2 => "Nietos".to_string(),
            3 => "Bisnietos".to_string(),
            4 => "Tataranietos".to_string(),
            5 => "Quintos nietos".to_string(),
            n if n < 0 => lx.gen_name_default_anc.replace("{n}", &n.abs().to_string()),
            n => lx.gen_name_default_desc.replace("{n}", &n.to_string()),
        },
        _ => match generation {
            -7 => "7th great-grandparents".to_string(),
            -6 => "6th great-grandparents".to_string(),
            -5 => "5th great-grandparents".to_string(),
            -4 => "4th great-grandparents".to_string(),
            -3 => "Great-great-grandparents".to_string(),
            -2 => "Grandparents".to_string(),
            -1 => "Parents".to_string(),
            0 => "Root person".to_string(),
            1 => "Children".to_string(),
            2 => "Grandchildren".to_string(),
            3 => "Great-grandchildren".to_string(),
            4 => "2nd great-grandchildren".to_string(),
            5 => "3rd great-grandchildren".to_string(),
            n if n < 0 => lx.gen_name_default_anc.replace("{n}", &n.abs().to_string()),
            n => lx.gen_name_default_desc.replace("{n}", &n.to_string()),
        },
    }
}

fn fact_label(lx: &BookI18n, raw: &str) -> String {
    match lx.lang {
        "es" => match raw {
            "birth" => "Nacimiento".to_string(),
            "Birth" => "Nacimiento".to_string(),
            "death" => "Fallecimiento".to_string(),
            "Death" => "Fallecimiento".to_string(),
            "burial" => "Entierro".to_string(),
            "Burial" => "Entierro".to_string(),
            "christening" => "Bautismo".to_string(),
            "Christening" => "Bautismo".to_string(),
            "occupation" => "Ocupación".to_string(),
            "Occupation" => "Ocupación".to_string(),
            "residence" => "Residencia".to_string(),
            "Residence" => "Residencia".to_string(),
            "immigration" => "Inmigración".to_string(),
            "Immigration" => "Inmigración".to_string(),
            "emigration" => "Emigración".to_string(),
            "Emigration" => "Emigración".to_string(),
            "religion" => "Religión".to_string(),
            "Ethnicity" => "Etnia".to_string(),
            "Religion" => "Religión".to_string(),
            "NationalId" => "ID nacional".to_string(),
            "LifeSketch" => "Boceto de vida".to_string(),
            "Affiliation" => "Afiliación".to_string(),
            "marriage" => "Matrimonio".to_string(),
            "Marriage" => "Matrimonio".to_string(),
            "divorce" => "Divorcio".to_string(),
            "Divorce" => "Divorcio".to_string(),
            "military" => "Servicio militar".to_string(),
            "Military" => "Servicio militar".to_string(),
            "education" => "Educación".to_string(),
            "Education" => "Educación".to_string(),
            "Graduation" => "Graduación".to_string(),
            "Event" => "Evento".to_string(),
            _ => raw.to_string(),
        },
        _ => match raw {
            "birth" => "Birth".to_string(),
            "Birth" => "Birth".to_string(),
            "death" => "Death".to_string(),
            "Death" => "Death".to_string(),
            "burial" => "Burial".to_string(),
            "Burial" => "Burial".to_string(),
            "christening" => "Christening".to_string(),
            "Christening" => "Christening".to_string(),
            "occupation" => "Occupation".to_string(),
            "Occupation" => "Occupation".to_string(),
            "residence" => "Residence".to_string(),
            "Residence" => "Residence".to_string(),
            "immigration" => "Immigration".to_string(),
            "Immigration" => "Immigration".to_string(),
            "emigration" => "Emigration".to_string(),
            "Emigration" => "Emigration".to_string(),
            "Ethnicity" => "Ethnicity".to_string(),
            "religion" => "Religion".to_string(),
            "Religion" => "Religion".to_string(),
            "NationalId" => "National ID".to_string(),
            "LifeSketch" => "Life sketch".to_string(),
            "Affiliation" => "Affiliation".to_string(),
            "marriage" => "Marriage".to_string(),
            "Marriage" => "Marriage".to_string(),
            "divorce" => "Divorce".to_string(),
            "Divorce" => "Divorce".to_string(),
            "military" => "Military service".to_string(),
            "Military" => "Military service".to_string(),
            "education" => "Education".to_string(),
            "Education" => "Education".to_string(),
            "Graduation" => "Graduation".to_string(),
            "Event" => "Event".to_string(),
            _ => raw.to_string(),
        },
    }
}

fn gender_label(lx: &BookI18n, raw: &str) -> String {
    match lx.lang {
        "es" => match raw {
            "Male" | "male" => "Male".to_string(),
            "Female" | "female" => "Female".to_string(),
            _ => raw.to_string(),
        },
        _ => match raw {
            "Male" | "male" => "Male".to_string(),
            "Female" | "female" => "Female".to_string(),
            _ => raw.to_string(),
        },
    }
}

fn trim_non_empty(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn to_roman(mut n: i32) -> String {
    if n <= 0 {
        return n.to_string();
    }

    let values = [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];

    let mut out = String::new();
    for (value, symbol) in values {
        while n >= value {
            out.push_str(symbol);
            n -= value;
        }
    }
    out
}

fn today_string(conn: &Connection) -> Result<String> {
    let today = conn
        .query_row(
            "SELECT strftime('%Y-%m-%d', 'now', 'localtime')",
            [],
            |row| row.get::<_, Option<String>>(0),
        )
        .context("query current date")?
        .unwrap_or_else(|| "1970-01-01".to_string());
    Ok(today)
}

fn default_root_person_id(conn: &Connection) -> Result<Option<String>> {
    conn.query_row(
        "SELECT value FROM metadata WHERE key = 'default_root_person_id'",
        [],
        |row| row.get(0),
    )
    .optional()
    .context("query metadata default_root_person_id")
}

fn table_has_column(conn: &Connection, table: &str, column: &str) -> Result<bool> {
    anyhow::ensure!(
        is_safe_identifier(table),
        "invalid table identifier for PRAGMA table_info: {table}"
    );
    anyhow::ensure!(
        is_safe_identifier(column),
        "invalid column identifier for PRAGMA table_info: {column}"
    );
    let sql = format!("PRAGMA table_info({table})");
    let mut stmt = conn
        .prepare(&sql)
        .with_context(|| format!("prepare table_info for {table}"))?;

    let rows = stmt
        .query_map([], |row| row.get::<_, String>(1))
        .with_context(|| format!("query table_info for {table}"))?;

    for row in rows {
        if row.context("decode table_info row")? == column {
            return Ok(true);
        }
    }

    Ok(false)
}

fn is_safe_identifier(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}
