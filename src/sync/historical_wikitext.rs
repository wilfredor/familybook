use std::cmp::Ordering;

pub(super) fn sanitize_year_range(year_from: i64, year_to: i64) -> (i64, i64) {
    let mut safe_from = year_from.min(year_to).clamp(1500, 2100);
    let mut safe_to = year_from.max(year_to).clamp(1500, 2100);
    if safe_to < safe_from {
        std::mem::swap(&mut safe_from, &mut safe_to);
    }
    if safe_to - safe_from > 80 {
        safe_to = safe_from + 80;
    }
    (safe_from, safe_to)
}

pub(super) fn extract_events_from_year_wikitext(wikitext: &str) -> Vec<String> {
    let mut in_events = false;
    let mut out: Vec<String> = Vec::new();

    for raw in wikitext.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }

        let lower = line.to_ascii_lowercase();
        if lower.starts_with("==") {
            // Count leading '=' to determine heading level.
            let level = lower.chars().take_while(|ch| *ch == '=').count();

            // Recognize "Events" section in multiple Wikipedia languages:
            // en: events | es: acontecimentos, eventos, sucesos | fr: événements, evenements
            // pt: acontecimentos, eventos | de: ereignisse
            let is_events_heading = lower.contains("events")
                || lower.contains("acontecimentos")
                || lower.contains("eventos")
                || lower.contains("sucesos")
                || lower.contains("événements")
                || lower.contains("evenements")
                || lower.contains("ereignisse");

            if is_events_heading {
                in_events = true;
                continue;
            }
            // Sub-sections (=== Month ===, level 3+) inside Events are fine;
            // only a level-2 (== OtherSection ==) closes the events block.
            if in_events && level >= 3 {
                continue; // still inside events
            }
            if in_events {
                break; // new top-level section → done
            }
            continue;
        }

        if !in_events || !line.starts_with('*') {
            continue;
        }

        // Skip sub-bullet points (**) — they are usually extra detail, not the main event.
        let trimmed = line.trim_start_matches('*').trim();
        if trimmed.is_empty() {
            continue;
        }

        let cleaned = clean_wiki_markup(trimmed);
        if cleaned.len() >= 18 {
            out.push(cleaned);
        }
    }

    out
}

pub(super) fn clean_wiki_markup(value: &str) -> String {
    let mut cleaned = value.replace("&nbsp;", " ");
    cleaned = strip_tag_blocks(cleaned, "<ref", "</ref>");
    cleaned = strip_ref_self_closing(cleaned);
    cleaned = strip_templates(cleaned);
    cleaned = replace_wiki_links(&cleaned);
    cleaned = strip_html_tags(&cleaned);
    cleaned = cleaned.replace("'''", "").replace("''", "");
    cleaned.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(super) fn strip_tag_blocks(mut text: String, start_tag: &str, end_tag: &str) -> String {
    while let Some(start) = text.find(start_tag) {
        let Some(rel_end) = text[start..].find(end_tag) else {
            text.truncate(start);
            break;
        };
        let end = start + rel_end + end_tag.len();
        text.replace_range(start..end, " ");
    }
    text
}

pub(super) fn strip_ref_self_closing(mut text: String) -> String {
    while let Some(start) = text.find("<ref") {
        let Some(rel_end) = text[start..].find("/>") else {
            break;
        };
        let end = start + rel_end + 2;
        text.replace_range(start..end, " ");
    }
    text
}

pub(super) fn strip_templates(mut text: String) -> String {
    while let Some(start) = text.find("{{") {
        let Some(rel_end) = text[start + 2..].find("}}") else {
            break;
        };
        let end = start + 2 + rel_end + 2;
        text.replace_range(start..end, " ");
    }
    text
}

pub(super) fn replace_wiki_links(value: &str) -> String {
    let mut out = String::new();
    let mut rest = value;

    loop {
        let Some(start) = rest.find("[[") else {
            out.push_str(rest);
            break;
        };

        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let Some(end) = after.find("]]") else {
            out.push_str(&rest[start..]);
            break;
        };

        let link = &after[..end];
        let label = if let Some((_, right)) = link.split_once('|') {
            right
        } else {
            link.split('#').next().unwrap_or(link)
        };
        out.push_str(label);

        rest = &after[end + 2..];
    }

    out
}

pub(super) fn strip_html_tags(value: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;

    for ch in value.chars() {
        if ch == '<' {
            in_tag = true;
            continue;
        }
        if ch == '>' {
            in_tag = false;
            continue;
        }
        if !in_tag {
            out.push(ch);
        }
    }

    out
}

pub(super) fn event_title_from_line(line: &str, fallback: &str) -> String {
    let mut candidate = line.trim().to_string();

    if let Some((_, right)) = candidate.split_once(" – ") {
        candidate = right.trim().to_string();
    } else if let Some((_, right)) = candidate.split_once(" - ") {
        candidate = right.trim().to_string();
    }

    if let Some((head, _)) = candidate.split_once(". ") {
        candidate = head.trim().to_string();
    }

    candidate = candidate
        .trim_matches(|ch: char| ch == ' ' || ch == '.')
        .to_string();
    let title = truncate_chars(&candidate, 140);
    if title.is_empty() {
        fallback.to_string()
    } else {
        title
    }
}

pub(super) fn pick_best_event_line(
    events: &[String],
    country: Option<&str>,
    require_country: bool,
) -> Option<String> {
    if events.is_empty() {
        return None;
    }

    let country_token = country
        .map(str::trim)
        .unwrap_or_default()
        .to_ascii_lowercase();

    let filtered: Vec<&String> = if require_country && !country_token.is_empty() {
        events
            .iter()
            .filter(|line| line.to_ascii_lowercase().contains(&country_token))
            .collect()
    } else {
        events.iter().collect()
    };

    if filtered.is_empty() {
        return None;
    }

    filtered
        .into_iter()
        .max_by(|left, right| {
            let left_score = event_relevance_score(left, country);
            let right_score = event_relevance_score(right, country);
            left_score
                .partial_cmp(&right_score)
                .unwrap_or(Ordering::Equal)
        })
        .cloned()
}

pub(super) fn event_relevance_score(line: &str, country: Option<&str>) -> f64 {
    let lowered = line.to_ascii_lowercase();
    let mut score = 0.0_f64;

    let major_tokens = [
        "war",
        "revolution",
        "independence",
        "constitution",
        "treaty",
        "founded",
        "foundation",
        "independencia",
        "constitution",
        "tratado",
        "pandemic",
        "epidemic",
        "earthquake",
        "hurricane",
        "election",
        "coup",
        "peace",
        "united nations",
        "un ",
    ];

    for token in major_tokens {
        if lowered.contains(token) {
            score += 2.4;
        }
    }

    if let Some(country) = country {
        let country_lower = country.trim().to_ascii_lowercase();
        if !country_lower.is_empty() && lowered.contains(&country_lower) {
            score += 4.0;
        }
    }

    let soft_tokens = [
        "wins", "win ", "chart", "album", "film", "movie", "series", "sports", "football",
        "baseball",
    ];

    for token in soft_tokens {
        if lowered.contains(token) {
            score -= 1.1;
        }
    }

    let length = line.chars().count();
    if length < 40 {
        score -= 1.5;
    } else if length > 85 {
        score += 0.6;
    }

    if line.chars().any(|ch| ch.is_ascii_digit()) {
        score += 0.25;
    }

    if line.contains(" - ") || line.contains(" – ") {
        score += 0.2;
    }

    score
}

pub(super) fn truncate_chars(value: &str, max_chars: usize) -> String {
    value.chars().take(max_chars).collect()
}

pub(super) fn slugify(value: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;

    for ch in value.to_ascii_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
            last_dash = false;
        } else if !last_dash {
            out.push('-');
            last_dash = true;
        }
    }

    out.trim_matches('-').to_string()
}
