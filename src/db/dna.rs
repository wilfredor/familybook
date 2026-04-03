// Re-export everything from the focused sub-modules so that existing call
// sites continue to work without changes.

pub use crate::dna::analysis::{
    DnaChromosomeCount, DnaChromosomeSnp, DnaEthnicityItem, DnaEthnicityResponse,
    DnaHaplogroupsResponse, DnaMatchItem, DnaMatchSegment, DnaMatchesResponse,
    DnaPainterLegendEntry, DnaPainterResponse, DnaPainterSegment, DnaPainterSummary, DnaSnpRow,
    DnaSummary, DnaTraitCategories, DnaTraitDisclaimers, DnaTraitItem, DnaTraitSummary,
    DnaTraitsResponse, GenerationBreakdown, SnpGenomeStats, get_build_fingerprint_snps,
    get_dna_ethnicity, get_dna_haplogroups, get_dna_matches, get_dna_painter, get_dna_summary,
    get_dna_traits, get_raw_snps_filtered, get_raw_snps_for_chrom, get_snp_chromosome_counts,
    get_snp_genome_stats, get_snps_for_chromosome,
};

pub use crate::dna::roh::{RohCategory, RohSegment, RohSummary, detect_roh};

pub use crate::db::dna_traits_crud::{
    DnaTraitEntry, TraitImportResult, count_dna_traits, delete_dna_trait, import_traits_from_csv,
    list_dna_traits, upsert_dna_trait,
};

pub use crate::db::dna_snp_annotations::{SnpAnnotationRow, count_annotations, get_annotation};

pub use crate::db::dna_segments::{
    DnaEthnicityInput, DnaMatchInput, DnaMatchSegmentInput, DnaRawSnpInput, DnaSegmentInput,
    replace_dna_ethnicity, replace_dna_matches, replace_dna_raw_snps, upsert_dna_haplogroups,
    upsert_dna_segments,
};
