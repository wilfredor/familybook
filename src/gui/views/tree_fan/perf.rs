use std::cell::RefCell;
use std::sync::OnceLock;

const FAN_PERF_LOG_EVERY_FRAMES: u64 = 30;

#[derive(Debug, Default)]
pub(super) struct FanPerfStats {
    pub(super) frame_count: u64,
    pub(super) frame_render_total_ns: u128,
    pub(super) frame_render_max_ns: u128,
    pub(super) geometry_build_count: u64,
    pub(super) geometry_build_total_ns: u128,
    pub(super) geometry_build_max_ns: u128,
    pub(super) geometry_cache_hits: u64,
    pub(super) geometry_cache_misses: u64,
    pub(super) max_sector_count: usize,
}

thread_local! {
    static FAN_PERF_STATS: RefCell<FanPerfStats> = RefCell::new(FanPerfStats::default());
}

pub(super) fn fan_perf_enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| match std::env::var("FAMILYBOOK_FAN_BENCH") {
        Ok(value) => {
            let value = value.trim().to_ascii_lowercase();
            matches!(value.as_str(), "1" | "true" | "yes" | "on")
        }
        Err(_) => false,
    })
}

pub(super) fn fan_perf_with_stats(mut update: impl FnMut(&mut FanPerfStats)) {
    if !fan_perf_enabled() {
        return;
    }
    FAN_PERF_STATS.with(|stats| update(&mut stats.borrow_mut()));
}

pub(super) fn fan_perf_log_if_needed() {
    if !fan_perf_enabled() {
        return;
    }

    FAN_PERF_STATS.with(|stats_cell| {
        let stats = stats_cell.borrow();
        if stats.frame_count == 0 || stats.frame_count % FAN_PERF_LOG_EVERY_FRAMES != 0 {
            return;
        }

        let frame_avg = stats.frame_render_total_ns as f64 / stats.frame_count as f64 / 1_000_000.0;
        let geom_avg = if stats.geometry_build_count == 0 {
            0.0
        } else {
            stats.geometry_build_total_ns as f64 / stats.geometry_build_count as f64 / 1_000_000.0
        };
        let frame_max = stats.frame_render_max_ns as f64 / 1_000_000.0;
        let geom_max = stats.geometry_build_max_ns as f64 / 1_000_000.0;
        eprintln!(
            "[fan-bench] frames={} frame_avg/max={:.2}/{:.2}ms geom(avg/max/miss)={:.2}/{:.2}/{} hit={} max_sectors={}",
            stats.frame_count,
            frame_avg,
            frame_max,
            geom_avg,
            geom_max,
            stats.geometry_cache_misses,
            stats.geometry_cache_hits,
            stats.max_sector_count,
        );
    });
}
