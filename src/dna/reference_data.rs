/// Genomic reference data for the hg38 (GRCh38) human genome assembly.
///
/// Single source of truth for chromosome names, centromere positions, and
/// ideogram band data.  GUI views import from here instead of defining their
/// own copies.

/// Human autosome and X chromosome names in karyotypic order (1–22, X).
pub const CHROMS: [&str; 23] = [
    "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16", "17",
    "18", "19", "20", "21", "22", "X",
];

/// Centromere positions in Mbp per chromosome: `(cen_start, cen_end, chr_total)`.
/// Source: UCSC GRCh38/hg38 `cytoBand.txt`, acen bands.
pub const CENTROMERES_HG38: [(f32, f32, f32); 23] = [
    (120.7, 128.2, 248.9), // 1
    (91.8, 96.0, 242.2),   // 2
    (87.9, 93.9, 198.3),   // 3
    (48.1, 51.1, 190.2),   // 4
    (46.5, 49.5, 181.5),   // 5
    (58.5, 61.0, 170.8),   // 6
    (58.0, 61.5, 159.3),   // 7
    (43.1, 46.8, 145.1),   // 8
    (43.0, 50.3, 138.4),   // 9
    (38.0, 41.6, 133.8),   // 10
    (51.0, 56.0, 135.1),   // 11
    (34.0, 37.8, 133.3),   // 12
    (16.0, 17.9, 114.4),   // 13  acrocentric
    (16.0, 18.0, 107.0),   // 14  acrocentric
    (17.0, 20.0, 102.0),   // 15  acrocentric
    (35.3, 46.7, 90.3),    // 16  large pericentromeric heterochromatin
    (22.2, 26.2, 83.3),    // 17
    (15.4, 21.0, 80.4),    // 18
    (24.5, 27.7, 58.6),    // 19
    (26.4, 30.0, 64.4),    // 20
    (10.9, 13.0, 46.7),    // 21  acrocentric
    (13.7, 16.0, 50.8),    // 22  acrocentric
    (60.6, 65.4, 154.3),   // X
];

/// Whether each chromosome is acrocentric (centromere near one end).
pub const ACROCENTRIC: [bool; 23] = [
    false, false, false, false, false, false, false, false, false, false, false, false,
    true,  // 13
    true,  // 14
    true,  // 15
    false, false, false, false, false,
    true,  // 21
    true,  // 22
    false, // X
];

/// Major dark-band (gpos75/gpos100) regions in hg38, approximate Mbp.
/// Each entry: `(chr_idx, band_start_mbp, band_end_mbp)`.
/// Used by ideogram painters to give each chromosome a recognisable fingerprint.
pub const DARK_BANDS: &[(u8, f32, f32)] = &[
    (0, 121.5, 125.1),
    (0, 142.6, 147.0),
    (0, 155.2, 161.3),
    (0, 199.0, 204.5),
    (0, 232.4, 238.2),
    (1, 88.8, 92.8),
    (1, 131.3, 135.0),
    (1, 153.9, 157.0),
    (1, 175.2, 180.0),
    (1, 206.9, 213.0),
    (2, 89.5, 93.5),
    (2, 128.2, 131.9),
    (2, 155.3, 159.5),
    (3, 46.9, 50.0),
    (3, 55.2, 60.0),
    (3, 80.9, 86.9),
    (3, 105.4, 109.0),
    (3, 144.1, 148.5),
    (4, 47.3, 50.0),
    (4, 70.0, 74.4),
    (4, 101.6, 106.3),
    (4, 150.4, 155.6),
    (5, 58.0, 60.5),
    (5, 97.6, 103.4),
    (5, 125.6, 130.0),
    (5, 148.5, 153.2),
    (6, 57.6, 61.2),
    (6, 69.0, 73.5),
    (6, 100.1, 104.8),
    (7, 43.1, 46.5),
    (7, 78.1, 84.8),
    (7, 104.3, 109.0),
    (8, 43.0, 67.0),
    (8, 93.3, 100.0), // 9q11-12 large heterochromatin
    (9, 38.0, 42.3),
    (9, 68.2, 73.5),
    (9, 96.4, 100.6),
    (10, 51.0, 55.8),
    (10, 69.3, 73.8),
    (10, 87.9, 91.6),
    (11, 34.0, 37.5),
    (11, 62.0, 67.2),
    (11, 94.3, 99.7),
    (12, 16.0, 18.0),
    (12, 37.3, 44.2),
    (12, 95.6, 102.1),
    (13, 16.0, 18.0),
    (13, 37.1, 42.5),
    (13, 81.8, 86.5),
    (14, 17.0, 20.0),
    (14, 29.9, 35.4),
    (14, 71.8, 76.4),
    (15, 45.0, 55.0),
    (15, 68.3, 73.1),
    (16, 22.0, 26.4),
    (16, 43.8, 47.3),
    (16, 58.9, 63.0),
    (17, 15.4, 21.2),
    (17, 35.8, 40.0),
    (17, 60.5, 65.1),
    (18, 24.5, 27.5),
    (18, 39.7, 44.5),
    (19, 26.4, 29.8),
    (19, 41.2, 45.8),
    (20, 10.9, 13.0),
    (20, 24.2, 28.4),
    (20, 37.1, 41.5),
    (21, 13.7, 16.0),
    (21, 24.8, 29.7),
    (22, 60.6, 65.4),
    (22, 84.5, 88.8),
    (22, 103.9, 110.5),
];

/// Return the 0-based index of a chromosome name in [`CHROMS`], or `None` if not found.
pub fn chrom_index(chr: &str) -> Option<usize> {
    CHROMS.iter().position(|&c| c == chr)
}
