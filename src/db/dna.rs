// Re-export everything from the focused sub-modules so that existing call
// sites continue to work without changes.

pub use crate::dna::analysis::{
    DnaEthnicityItem, DnaEthnicityResponse, DnaHaplogroupsResponse, DnaMatchItem,
    DnaMatchSegment, DnaMatchesResponse, DnaPainterLegendEntry, DnaPainterResponse,
    DnaPainterSegment, DnaPainterSummary, DnaSummary, DnaTraitCategories, DnaTraitDisclaimers,
    DnaTraitItem, DnaTraitSummary, DnaTraitsResponse, GenerationBreakdown,
    get_dna_ethnicity, get_dna_haplogroups, get_dna_matches, get_dna_painter, get_dna_summary,
    get_dna_traits, get_raw_snps_filtered, get_raw_snps_for_chrom, get_build_fingerprint_snps,
    get_snp_chromosome_counts, get_snps_for_chromosome,
    DnaChromosomeCount, DnaChromosomeSnp, DnaSnpRow,
    SnpGenomeStats, get_snp_genome_stats,
};

pub use crate::dna::roh::{
    RohCategory, RohSegment, RohSummary, detect_roh,
};

pub use crate::db::dna_traits_crud::{
    DnaTraitEntry, TraitImportResult,
    list_dna_traits, upsert_dna_trait, delete_dna_trait, count_dna_traits,
    import_traits_from_csv,
};

pub use crate::db::dna_snp_annotations::{
    SnpAnnotationRow, count_annotations, get_annotation,
};

pub use crate::db::dna_segments::{
    DnaEthnicityInput, DnaMatchInput, DnaMatchSegmentInput, DnaRawSnpInput, DnaSegmentInput,
    replace_dna_ethnicity, replace_dna_matches, replace_dna_raw_snps, upsert_dna_haplogroups,
    upsert_dna_segments,
};
