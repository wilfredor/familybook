/// Mappers for Event entity.
use crate::db::events::HistoricalEvent;

/// Mapper for Event-related types.
pub struct EventMapper;

impl EventMapper {
    /// Convert a HistoricalEvent to a display model (currently pass-through).
    pub fn event_to_display(event: &HistoricalEvent) -> EventDisplay {
        EventDisplay {
            event_key: event.event_key.clone(),
            scope: event.scope.clone(),
            title: event.title.clone(),
            description: event.description.clone(),
            year_range: format!("{}-{}", event.start_year, event.end_year),
            source_url: event.source_url.clone(),
        }
    }

    /// Get a display label for the event scope.
    pub fn scope_label(scope: &str) -> &'static str {
        match scope {
            "global" => "Evento Global",
            "local" => "Evento Local",
            _ => "Evento",
        }
    }

    /// Filter events by year range overlap.
    pub fn overlaps_range(
        event_start: i64,
        event_end: i64,
        query_start: Option<i64>,
        query_end: Option<i64>,
    ) -> bool {
        if let Some(qs) = query_start {
            if event_end < qs {
                return false;
            }
        }
        if let Some(qe) = query_end {
            if event_start > qe {
                return false;
            }
        }
        true
    }
}

/// Display model for a historical event.
#[derive(Debug, Clone)]
pub struct EventDisplay {
    pub event_key: String,
    pub scope: String,
    pub title: String,
    pub description: Option<String>,
    pub year_range: String,
    pub source_url: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlaps_range_no_filter() {
        assert!(EventMapper::overlaps_range(1900, 1950, None, None));
    }

    #[test]
    fn overlaps_range_with_start_filter() {
        assert!(EventMapper::overlaps_range(1900, 1950, Some(1925), None));
        assert!(!EventMapper::overlaps_range(1900, 1950, Some(1960), None));
    }

    #[test]
    fn overlaps_range_with_end_filter() {
        assert!(EventMapper::overlaps_range(1900, 1950, None, Some(1925)));
        assert!(!EventMapper::overlaps_range(1900, 1950, None, Some(1880)));
    }

    #[test]
    fn overlaps_range_with_both_filters() {
        assert!(EventMapper::overlaps_range(
            1900,
            1950,
            Some(1920),
            Some(1930)
        ));
        assert!(!EventMapper::overlaps_range(
            1900,
            1950,
            Some(1960),
            Some(1970)
        ));
    }

    #[test]
    fn scope_label_global() {
        assert_eq!(EventMapper::scope_label("global"), "Evento Global");
        assert_eq!(EventMapper::scope_label("local"), "Evento Local");
        assert_eq!(EventMapper::scope_label("unknown"), "Evento");
    }
}
