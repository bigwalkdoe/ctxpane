//! Eviction for the daemon's in-memory image cache.
//!
//! Entries are `(bytes, inserted_at)` pairs. An entry is reclaimed once it is
//! older than [`TTL`]; when a cap is exceeded, the oldest entries are dropped
//! first so a burst of images cannot grow memory without bound.

use std::collections::HashMap;
use std::time::{Duration, Instant};

/// How long a cached image stays in memory before it is reclaimed.
pub const TTL: Duration = Duration::from_secs(15 * 60);

/// Reclaim expired entries, then evict oldest-first until both caps are respected.
///
/// A `max_entries` or `max_bytes` of `0` disables that cap.
pub fn evict(
    cache: &mut HashMap<String, (Vec<u8>, Instant)>,
    now: Instant,
    max_entries: usize,
    max_bytes: usize,
) {
    cache.retain(|_, (_, at)| now.saturating_duration_since(*at) <= TTL);

    if max_entries == 0 && max_bytes == 0 {
        return;
    }

    let mut total_bytes: usize = cache.values().map(|(bytes, _)| bytes.len()).sum();

    while (max_entries > 0 && cache.len() > max_entries)
        || (max_bytes > 0 && total_bytes > max_bytes)
    {
        let Some(oldest) = cache
            .iter()
            .min_by_key(|(_, (_, at))| *at)
            .map(|(key, _)| key.clone())
        else {
            break;
        };
        if let Some((bytes, _)) = cache.remove(&oldest) {
            total_bytes = total_bytes.saturating_sub(bytes.len());
        }
    }
}
