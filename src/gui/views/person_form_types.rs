use familybook::domain::dto::{AddPersonContext as DomainContext, DuplicateCandidate};

// ---------------------------------------------------------------------------
// State types
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(dead_code)]
pub(crate) enum FormContext {
    Standalone,
    AsSpouseOf(String),
    AsChildOf(String),
    AsSonOf(String),
    AsDaughterOf(String),
    AsParentOf(String),
    AsFatherOf(String),
    AsMotherOf(String),
}

impl FormContext {
    pub(crate) fn header_label(&self) -> &'static str {
        match self {
            FormContext::Standalone => "New person",
            FormContext::AsSpouseOf(_) => "Add spouse",
            FormContext::AsChildOf(_) => "Add child",
            FormContext::AsSonOf(_) => "Add son",
            FormContext::AsDaughterOf(_) => "Add daughter",
            FormContext::AsParentOf(_) => "Add parent",
            FormContext::AsFatherOf(_) => "Add father",
            FormContext::AsMotherOf(_) => "Add mother",
        }
    }

    pub(crate) fn into_domain(self) -> DomainContext {
        match self {
            FormContext::Standalone => DomainContext::Standalone,
            FormContext::AsSpouseOf(pid) => DomainContext::AsSpouseOf {
                person_id: pid,
                person_name: String::new(),
            },
            FormContext::AsChildOf(pid)
            | FormContext::AsSonOf(pid)
            | FormContext::AsDaughterOf(pid) => DomainContext::AsChildOf {
                parent_id: pid,
                parent_name: String::new(),
            },
            FormContext::AsParentOf(pid)
            | FormContext::AsFatherOf(pid)
            | FormContext::AsMotherOf(pid) => DomainContext::AsParentOf {
                child_id: pid,
                child_name: String::new(),
            },
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) enum DupSearchState {
    Idle,
    Done(Vec<DuplicateCandidate>),
    Error(String),
}

#[derive(Debug, Clone)]
pub(crate) enum FormSaveState {
    Idle,
    Saving,
    Success { person_id: String },
    Error(String),
}

#[derive(Debug, Clone)]
pub(crate) struct PersonFormState {
    pub context: FormContext,
    pub living: bool,
    pub gender: String,
    pub dup_state: DupSearchState,
    pub save_state: FormSaveState,
    pub override_dup_ids: Vec<String>,
    pub birth_open: bool,
    pub death_open: bool,
}

impl PersonFormState {
    pub(crate) fn new(context: FormContext) -> Self {
        Self {
            context,
            living: true,
            gender: "U".to_string(),
            dup_state: DupSearchState::Idle,
            save_state: FormSaveState::Idle,
            override_dup_ids: Vec::new(),
            birth_open: true,
            death_open: false,
        }
    }
}

// ---------------------------------------------------------------------------
// Date validation
// ---------------------------------------------------------------------------

/// Validates a GEDCOM-style date string.
/// Returns `DateValidity::Valid`, `DateValidity::Partial`, or `DateValidity::Invalid`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DateValidity {
    Empty,
    Valid,
    Partial, // looks like a date in progress but incomplete
    Invalid,
}

const GEDCOM_MONTHS: &[&str] = &[
    "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
];

const GEDCOM_QUALIFIERS: &[&str] = &["ABT", "BEF", "AFT", "CAL", "EST"];

pub(crate) fn validate_date(s: &str) -> DateValidity {
    let s = s.trim();
    if s.is_empty() {
        return DateValidity::Empty;
    }

    // Strip optional qualifier prefix: ABT, BEF, AFT, CAL, EST
    let rest = {
        let up = s.to_uppercase();
        let mut r = s;
        for q in GEDCOM_QUALIFIERS {
            if up.starts_with(q) {
                r = s[q.len()..].trim_start();
                break;
            }
        }
        r
    };

    // BET YYYY AND YYYY
    if rest.to_uppercase().starts_with("BET") {
        let inner = rest[3..].trim();
        // just check that there are two year-like numbers separated by AND
        if inner.to_uppercase().contains(" AND ") {
            return DateValidity::Valid;
        }
        return DateValidity::Partial;
    }

    let tokens: Vec<&str> = rest.split_whitespace().collect();

    match tokens.as_slice() {
        // YYYY only
        [yr] => {
            if yr.len() == 4 && yr.chars().all(|c| c.is_ascii_digit()) {
                DateValidity::Valid
            } else if yr.chars().all(|c| c.is_ascii_digit()) && yr.len() < 4 {
                DateValidity::Partial
            } else {
                DateValidity::Invalid
            }
        }
        // MMM YYYY  or  DD MMM
        [a, b] => {
            let a_up = a.to_uppercase();
            let b_up = b.to_uppercase();
            let a_is_month = GEDCOM_MONTHS.contains(&a_up.as_str());
            let b_is_month = GEDCOM_MONTHS.contains(&b_up.as_str());
            let a_is_num = a.chars().all(|c| c.is_ascii_digit());
            let b_is_yr = b.len() == 4 && b.chars().all(|c| c.is_ascii_digit());

            if a_is_month && b_is_yr {
                DateValidity::Valid // MMM YYYY
            } else if a_is_num && a.len() <= 2 && b_is_month {
                DateValidity::Partial // DD MMM (missing year)
            } else if a_is_month {
                DateValidity::Partial // MMM + partial year
            } else {
                DateValidity::Invalid
            }
        }
        // DD MMM YYYY
        [day, mon, yr] => {
            let mon_up = mon.to_uppercase();
            let day_num = day.parse::<u32>().ok();
            let yr_num = yr.parse::<u32>().ok();

            if GEDCOM_MONTHS.contains(&mon_up.as_str())
                && day_num.is_some_and(|d| d >= 1 && d <= 31)
                && yr.len() == 4
                && yr_num.is_some()
            {
                DateValidity::Valid
            } else {
                DateValidity::Invalid
            }
        }
        _ => DateValidity::Invalid,
    }
}
