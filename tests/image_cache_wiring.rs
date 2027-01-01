use ctxpane::config::Config;
use ctxpane::daemon::DaemonState;
use ctxpane::image_cache::TTL;
use ctxpane::store::sqlite::SqliteStore;
use std::time::{Duration, Instant};

#[test]
fn eviction_reclaims_stale_and_overcap() {
    let mut cfg = Config::default();
    cfg.image_cache.max_entries = 2;
    cfg.image_cache.max_bytes = 0; // disable byte cap for this test
    let state = DaemonState::new(cfg, SqliteStore::open_memory().unwrap());
    {
        let mut c = state.image_cache.lock().unwrap();
        c.insert(
            "fresh".into(),
            (vec![0u8; 4], Instant::now() - Duration::from_secs(10)),
        );
        c.insert(
            "stale".into(),
            (vec![0u8; 4], Instant::now() - TTL - Duration::from_secs(1)),
        );
        c.insert(
            "old1".into(),
            (vec![0u8; 4], Instant::now() - Duration::from_secs(600)),
        );
        c.insert(
            "old2".into(),
            (vec![0u8; 4], Instant::now() - Duration::from_secs(500)),
        );
    }
    state.evict_image_cache();
    let c = state.image_cache.lock().unwrap();
    assert!(!c.contains_key("stale")); // expired reclaimed
    assert_eq!(c.len(), 2); // capped to max_entries
    assert!(!c.contains_key("old1")); // cap evicted the oldest non-expired
    assert!(c.contains_key("fresh") && c.contains_key("old2")); // fresh kept
}
