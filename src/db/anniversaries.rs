use anyhow::{Context, Result};
use rusqlite::Connection;

#[derive(Debug, Clone)]
pub struct AnniversaryEntry {
    pub person_id: String,
    pub name: Option<String>,
    /// "birth", "death", "marriage"
    pub event_type: String,
    pub month: u32,
    pub day: u32,
    /// Calendar year the event occurred (for computing age/elapsed years).
    pub original_year: Option<i32>,
    /// Days until the next occurrence of this anniversary (0 = today).
    pub days_until: u32,
    /// For marriages: the spouse person_id.
    pub related_person_id: Option<String>,
    /// For marriages: the spouse name.
    pub related_name: Option<String>,
}

// ── Date helpers ──────────────────────────────────────────────────────────────

fn is_leap(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(month: u32, year: i32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap(year) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

/// Advance (month, day) by one calendar day (wrapping year with arbitrary non-leap ref).
fn next_day(month: u32, day: u32) -> (u32, u32) {
    // Use a fixed non-leap reference year for month-length calculation.
    let dim = days_in_month(month, 2001);
    if day >= dim {
        let next_month = if month == 12 { 1 } else { month + 1 };
        (next_month, 1)
    } else {
        (month, day + 1)
    }
}

/// Compute how many days until the next occurrence of (ann_month, ann_day)
/// relative to today (today_month, today_day), within a window of `window` days.
/// Returns None if the next occurrence is beyond the window.
fn days_until(
    today_month: u32,
    today_day: u32,
    ann_month: u32,
    ann_day: u32,
    window: u32,
) -> Option<u32> {
    // Handle Feb 29 anniversaries: shift to Mar 1 on non-leap years.
    let (eff_month, eff_day) = if ann_month == 2 && ann_day == 29 {
        (3, 1)
    } else {
        (ann_month, ann_day)
    };

    let mut cur_month = today_month;
    let mut cur_day = today_day;
    for offset in 0..=window {
        if cur_month == eff_month && cur_day == eff_day {
            return Some(offset);
        }
        let (nm, nd) = next_day(cur_month, cur_day);
        cur_month = nm;
        cur_day = nd;
    }
    None
}

// ── Query ─────────────────────────────────────────────────────────────────────

/// Fetch persons with ISO-format birth or death dates (YYYY-MM-DD) that fall
/// within the next `window_days` days (inclusive of today) relative to the
/// given `today_month`/`today_day`. Also includes marriage facts.
pub fn get_upcoming_anniversaries(
    conn: &Connection,
    today_month: u32,
    today_day: u32,
    window_days: u32,
) -> Result<Vec<AnniversaryEntry>> {
    let mut entries: Vec<AnniversaryEntry> = Vec::new();

    // ── Births ────────────────────────────────────────────────────────────────
    {
        let mut stmt = conn
            .prepare(
                "SELECT person_id, name, birth_date
                 FROM persons
                 WHERE birth_date GLOB '????-??-??'",
            )
            .context("prepare anniversaries births")?;

        let rows = stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, Option<String>>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })
            .context("query anniversaries births")?
            .collect::<rusqlite::Result<Vec<_>>>()
            .context("collect anniversaries births")?;

        for (pid, name, date_str) in rows {
            let Some((month, day, year)) = parse_iso_date(&date_str) else {
                continue;
            };
            let Some(du) = days_until(today_month, today_day, month, day, window_days) else {
                continue;
            };
            entries.push(AnniversaryEntry {
                person_id: pid,
                name,
                event_type: "birth".to_string(),
                month,
                day,
                original_year: Some(year),
                days_until: du,
                related_person_id: None,
                related_name: None,
            });
        }
    }

    // ── Deaths ────────────────────────────────────────────────────────────────
    {
        let mut stmt = conn
            .prepare(
                "SELECT person_id, name, death_date
                 FROM persons
                 WHERE death_date GLOB '????-??-??'",
            )
            .context("prepare anniversaries deaths")?;

        let rows = stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, Option<String>>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })
            .context("query anniversaries deaths")?
            .collect::<rusqlite::Result<Vec<_>>>()
            .context("collect anniversaries deaths")?;

        for (pid, name, date_str) in rows {
            let Some((month, day, year)) = parse_iso_date(&date_str) else {
                continue;
            };
            let Some(du) = days_until(today_month, today_day, month, day, window_days) else {
                continue;
            };
            entries.push(AnniversaryEntry {
                person_id: pid,
                name,
                event_type: "death".to_string(),
                month,
                day,
                original_year: Some(year),
                days_until: du,
                related_person_id: None,
                related_name: None,
            });
        }
    }

    // ── Marriages ────────────────────────────────────────────────────────────
    {
        let mut stmt = conn
            .prepare(
                "SELECT rf.person_id, p1.name, rf.related_person_id, p2.name, rf.date_original
                 FROM relationship_facts rf
                 JOIN persons p1 ON p1.person_id = rf.person_id
                 JOIN persons p2 ON p2.person_id = rf.related_person_id
                 WHERE rf.fact_type = 'Marriage'
                   AND rf.date_original GLOB '????-??-??'",
            )
            .context("prepare anniversaries marriages")?;

        let rows = stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, Option<String>>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, Option<String>>(3)?,
                    row.get::<_, String>(4)?,
                ))
            })
            .context("query anniversaries marriages")?
            .collect::<rusqlite::Result<Vec<_>>>()
            .context("collect anniversaries marriages")?;

        // Deduplicate: marriage appears for both spouses; keep only one per pair.
        let mut seen_pairs: std::collections::HashSet<String> = std::collections::HashSet::new();
        for (pid, name, related_pid, related_name, date_str) in rows {
            let mut pair = [pid.clone(), related_pid.clone()];
            pair.sort();
            let pair_key = format!("{}:{}", pair[0], pair[1]);
            if !seen_pairs.insert(pair_key) {
                continue;
            }
            let Some((month, day, year)) = parse_iso_date(&date_str) else {
                continue;
            };
            let Some(du) = days_until(today_month, today_day, month, day, window_days) else {
                continue;
            };
            entries.push(AnniversaryEntry {
                person_id: pid,
                name,
                event_type: "marriage".to_string(),
                month,
                day,
                original_year: Some(year),
                days_until: du,
                related_person_id: Some(related_pid),
                related_name,
            });
        }
    }

    // Sort by days_until, then month/day.
    entries.sort_by_key(|e| (e.days_until, e.month, e.day));
    Ok(entries)
}

fn parse_iso_date(s: &str) -> Option<(u32, u32, i32)> {
    let parts: Vec<&str> = s.splitn(3, '-').collect();
    if parts.len() != 3 {
        return None;
    }
    let year = parts[0].parse::<i32>().ok()?;
    let month = parts[1].parse::<u32>().ok()?;
    let day = parts[2].parse::<u32>().ok()?;
    if month < 1 || month > 12 || day < 1 || day > 31 {
        return None;
    }
    Some((month, day, year))
}
