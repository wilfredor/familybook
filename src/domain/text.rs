//! Shared text-processing utilities used across the codebase.
//!
//! Centralises functions that were previously duplicated in `db::dedupe`,
//! `db::people`, `db::timeline`, `gedcom::importer`, `gui::views::tree`,
//! `gui::mod`, and `use_cases::matcher`.

use unicode_normalization::UnicodeNormalization;

// ---------------------------------------------------------------------------
// Year extraction
// ---------------------------------------------------------------------------

/// Extract the first 4-digit number in range 1000..=2100 from a free-text
/// date string (e.g. "15 MAR 1935", "ABT 1920", "1935-03-15").
///
/// Returns `None` if no valid year is found.  This is the **canonical**
/// implementation -- callers that previously had their own version should
/// delegate here.
#[must_use]
pub fn extract_year(value: &str) -> Option<i32> {
    let bytes = value.as_bytes();
    let mut i = 0;
    while i + 3 < bytes.len() {
        if bytes[i..i + 4].iter().all(u8::is_ascii_digit) {
            if let Ok(num) = value[i..i + 4].parse::<i32>() {
                if (1000..=2100).contains(&num) {
                    let before_ok = i == 0 || !bytes[i - 1].is_ascii_digit();
                    let after_ok = i + 4 >= bytes.len() || !bytes[i + 4].is_ascii_digit();
                    if before_ok && after_ok {
                        return Some(num);
                    }
                }
            }
        }
        i += 1;
    }
    None
}

/// Convenience wrapper that accepts `Option<&str>`.
#[must_use]
pub fn extract_year_opt(value: Option<&str>) -> Option<i32> {
    value.and_then(|v| extract_year(v.trim()))
}

// ---------------------------------------------------------------------------
// Text normalisation
// ---------------------------------------------------------------------------

/// NFD-decompose, strip combining marks, lowercase, and collapse whitespace.
///
/// Suitable for identity comparison (deduplication, matching) where accents
/// and case should not affect equality.
#[must_use]
pub fn normalize_for_identity(name: &str) -> String {
    let decomposed: String = name
        .nfd()
        .filter(|c| !unicode_normalization::char::is_combining_mark(*c))
        .collect();
    let lower = decomposed.to_lowercase();
    lower.split_whitespace().collect::<Vec<_>>().join(" ")
}

// ---------------------------------------------------------------------------
// Option helpers
// ---------------------------------------------------------------------------

/// Returns `None` if value is `None`, empty, or all-whitespace;
/// otherwise `Some(trimmed)`.
#[must_use]
pub fn trim_to_option(value: Option<&str>) -> Option<String> {
    let s = value?.trim();
    if s.is_empty() {
        None
    } else {
        Some(s.to_string())
    }
}

/// Returns `Some(value.to_string())` if value starts with `http://` or
/// `https://`, otherwise `None`.
#[must_use]
pub fn as_http_url(value: &str) -> Option<String> {
    if value.starts_with("http://") || value.starts_with("https://") {
        Some(value.to_string())
    } else {
        None
    }
}

// ---------------------------------------------------------------------------
// Lifespan
// ---------------------------------------------------------------------------

/// Build a "YYYY-YYYY" lifespan string from optional birth/death date strings.
#[must_use]
pub fn build_lifespan(birth_date: Option<&str>, death_date: Option<&str>) -> Option<String> {
    let birth_year = extract_year_opt(birth_date);
    let death_year = extract_year_opt(death_date);
    match (birth_year, death_year) {
        (Some(b), Some(d)) => Some(format!("{b}-{d}")),
        (Some(b), None) => Some(format!("{b}-")),
        (None, Some(d)) => Some(format!("-{d}")),
        (None, None) => None,
    }
}
