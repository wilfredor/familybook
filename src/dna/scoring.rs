/// DNA match scoring helpers — shared constants and colour mapping.
///
/// Single source of truth for cM-tier colours used across chromosome browser,
/// matches view, and any future DNA views.

/// Map a shared-cM value to a colour hex code using Shared cM Project v4 tiers.
///
/// Thresholds align with the `RELATIONSHIP_TIERS` table in `kinship.rs`.
pub fn cm_tier_color(cm: f64) -> u32 {
    match cm as u64 {
        c if c >= 2300 => 0xEF4444, // parent/child / full sibling  — deep red
        c if c >= 1750 => 0xF97316, // half sibling / grandparent   — orange
        c if c >= 553 => 0xF59E0B,  // 1C / grandparent half        — amber
        c if c >= 215 => 0x84CC16,  // 1C1R / 2C                    — lime
        c if c >= 90 => 0x22C55E,   // 2C1R / 3C                    — green
        c if c >= 20 => 0x14B8A6,   // 3C / distant                 — teal
        c if c >= 7 => 0x3B82F6,    // very distant                 — blue
        _ => 0x9CA3AF,              // < 7 cM — noise / speculative — grey
    }
}
