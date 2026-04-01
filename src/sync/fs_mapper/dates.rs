// Date parsing helpers for FamilySearch date fields.

use crate::domain::person::{DateQualifier, NormalizedDate};

/// Parses FS formal date and original text to obtain
/// `NormalizedDate` and `DateQualifier`.
///
/// Formal date follows GEDCOM X format: `+YYYY`, `+YYYY-MM`, `+YYYY-MM-DD`.
/// Quality modifiers come from original text: "Abt", "Bef", "Aft", "Est", "Cal".
pub(super) fn parse_fs_date_fields(
    formal: Option<&str>,
    original: Option<&str>,
) -> (Option<NormalizedDate>, Option<DateQualifier>) {
    let normalized = formal.and_then(parse_formal_date);

    // Try detecting qualifier from original text first,
    // then from the formal date prefix.
    let qualifier = original
        .and_then(parse_qualifier_from_original)
        .or_else(|| formal.and_then(parse_qualifier_from_formal))
        // If there is a normalized date but no detected qualifier -> Exact
        .or_else(|| normalized.as_ref().map(|_| DateQualifier::Exact));

    (normalized, qualifier)
}

/// Parses `+YYYY[-MM[-DD]]` or `A+YYYY[-MM[-DD]]` (approximate prefix).
pub(super) fn parse_formal_date(formal: &str) -> Option<NormalizedDate> {
    // Remove quality prefixes before the sign
    let s = formal
        .trim()
        .trim_start_matches(|c: char| c.is_alphabetic());
    let s = s.trim_start_matches('+').trim_start_matches('-');

    let parts: Vec<&str> = s.split('-').collect();
    let year = parts.first()?.parse::<i32>().ok()?;
    if !(1000..=2200).contains(&year) {
        return None;
    }
    let month = parts.get(1).and_then(|m| m.parse::<u32>().ok());
    let day = parts.get(2).and_then(|d| d.parse::<u32>().ok());
    Some(NormalizedDate { year, month, day })
}

/// Detecta el calificador desde el texto original de FS.
/// Prefijos comunes: "Abt" (about), "Bef" (before), "Aft" (after),
/// "Est" (estimated), "Cal" (calculated), "Cir" / "Circa" (about).
pub(super) fn parse_qualifier_from_original(original: &str) -> Option<DateQualifier> {
    let lower = original.trim().to_lowercase();
    if lower.starts_with("abt") || lower.starts_with("ca") || lower.starts_with("cir") {
        return Some(DateQualifier::About);
    }
    if lower.starts_with("bef") {
        return Some(DateQualifier::Before);
    }
    if lower.starts_with("aft") {
        return Some(DateQualifier::After);
    }
    if lower.starts_with("est") {
        return Some(DateQualifier::Estimated);
    }
    if lower.starts_with("cal") {
        return Some(DateQualifier::Calculated);
    }
    None
}

/// Detecta calificador desde la fecha formal de FS (prefijos de una letra).
pub(super) fn parse_qualifier_from_formal(formal: &str) -> Option<DateQualifier> {
    let s = formal.trim();
    if s.starts_with('A') {
        return Some(DateQualifier::About);
    }
    if s.starts_with('B') {
        return Some(DateQualifier::Before);
    }
    if s.starts_with('F') {
        return Some(DateQualifier::After);
    } // "F" de "Following"?
    None
}
