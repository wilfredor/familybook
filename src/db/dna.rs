// Re-export everything from the focused sub-modules so that existing call
// sites continue to work without changes.

pub use crate::db::dna_analysis::{
    DnaEthnicityItem, DnaEthnicityResponse, DnaHaplogroupsResponse, DnaMatchItem,
    DnaMatchSegment, DnaMatchesResponse, DnaPainterLegendEntry, DnaPainterResponse,
    DnaPainterSegment, DnaPainterSummary, DnaSummary, DnaTraitCategories, DnaTraitDisclaimers,
    DnaTraitItem, DnaTraitSummary, DnaTraitsResponse, GenerationBreakdown,
    get_dna_ethnicity, get_dna_haplogroups, get_dna_matches, get_dna_painter, get_dna_summary,
    get_dna_traits,
};

pub use crate::db::dna_segments::{
    DnaEthnicityInput, DnaMatchInput, DnaMatchSegmentInput, DnaRawSnpInput, DnaSegmentInput,
    replace_dna_ethnicity, replace_dna_matches, replace_dna_raw_snps, upsert_dna_haplogroups,
    upsert_dna_segments,
};
