use serde::{Deserialize, Serialize};

use crate::gedcom::parser::GedcomLine;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum GedcomPlatform {
    Ancestry,
    FamilySearch,
    Gramps,
    MacFamilyTree,
    Generic,
}

impl GedcomPlatform {
    pub fn display_name(&self) -> &'static str {
        match self {
            GedcomPlatform::Ancestry => "Ancestry.com",
            GedcomPlatform::FamilySearch => "FamilySearch",
            GedcomPlatform::Gramps => "Gramps",
            GedcomPlatform::MacFamilyTree => "MacFamilyTree",
            GedcomPlatform::Generic => "Genérico",
        }
    }

    pub fn icon(&self) -> &'static str {
        match self {
            GedcomPlatform::Ancestry => "🌳",
            GedcomPlatform::FamilySearch => "📚",
            GedcomPlatform::Gramps => "🧬",
            GedcomPlatform::MacFamilyTree => "🍎",
            GedcomPlatform::Generic => "📄",
        }
    }

    /// The source system label used when storing external IDs from this platform.
    pub fn external_id_source(&self) -> Option<&'static str> {
        match self {
            GedcomPlatform::Ancestry => Some("ancestry"),
            GedcomPlatform::FamilySearch => Some("familysearch"),
            GedcomPlatform::Gramps => Some("gramps"),
            GedcomPlatform::MacFamilyTree => Some("macfamilytree"),
            GedcomPlatform::Generic => None,
        }
    }

    /// The GEDCOM custom tag that carries a platform-specific person ID (level 1 on INDI).
    pub fn person_id_tag(&self) -> Option<&'static str> {
        match self {
            GedcomPlatform::Ancestry => Some("_APID"),
            GedcomPlatform::FamilySearch => None, // handled separately via _FSFTID / fsid
            GedcomPlatform::Gramps => Some("_GRAMPSID"),
            GedcomPlatform::MacFamilyTree => Some("_UID"),
            GedcomPlatform::Generic => None,
        }
    }
}

/// Detect the source platform from the GEDCOM HEAD > SOUR tag.
pub fn detect_platform(lines: &[GedcomLine]) -> GedcomPlatform {
    let mut in_head = false;
    for line in lines {
        if line.level == 0 {
            in_head = line.tag == "HEAD";
            if !in_head {
                break;
            }
            continue;
        }
        if in_head && line.level == 1 && line.tag == "SOUR" {
            return classify_source(&line.value.to_ascii_lowercase());
        }
    }
    GedcomPlatform::Generic
}

fn classify_source(sour: &str) -> GedcomPlatform {
    if sour.contains("ancestry")
        || sour == "anc"
        || sour == "ftm"
        || sour.contains("familytreemaker")
        || sour.contains("mytrees")
    {
        GedcomPlatform::Ancestry
    } else if sour.contains("familysearch")
        || sour == "fs"
        || sour.contains("rootsfinder")
        || sour.contains("fsftw")
    {
        GedcomPlatform::FamilySearch
    } else if sour.contains("gramps") {
        GedcomPlatform::Gramps
    } else if sour.contains("macfamilytree") || sour == "mft" || sour.contains("synium") {
        GedcomPlatform::MacFamilyTree
    } else {
        GedcomPlatform::Generic
    }
}
