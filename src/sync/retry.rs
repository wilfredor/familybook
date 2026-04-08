/// Compute the delay for a retry attempt using exponential backoff with jitter.
///
/// Formula: `base_ms * 2^attempt + jitter_ms` where jitter is random in `[0, 50)`.
///
/// | attempt | base delay | range (with jitter)  |
/// |---------|------------|----------------------|
/// | 0       | 100 ms     | 100–149 ms           |
/// | 1       | 200 ms     | 200–249 ms           |
/// | 2       | 400 ms     | 400–449 ms           |
/// | 3       | 800 ms     | 800–849 ms           |
pub fn backoff_delay(attempt: u32) -> tokio::time::Duration {
    let base_ms: u64 = 100 * 2_u64.saturating_pow(attempt);
    let jitter_ms: u64 = (rand::random::<u64>()) % 50;
    tokio::time::Duration::from_millis(base_ms + jitter_ms)
}
