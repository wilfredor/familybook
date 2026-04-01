use std::collections::HashMap;

use super::book_i18n::BookI18n;
use super::book_labels::{fact_label, gender_label, generation_name, to_roman};
use super::queries::{BookIndexes, PersonRow};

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
    let glabel = gender_label(lx, gender_raw);
    if !glabel.is_empty() {
        lines.push(format!("- **{}:** {}", lx.gender, glabel));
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
