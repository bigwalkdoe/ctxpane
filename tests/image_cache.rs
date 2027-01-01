use ctxpane::image_cache::{TTL, evict};
use std::collections::HashMap;
use std::time::{Duration, Instant};

fn entry(age: Duration) -> (Vec<u8>, Instant) {
    (vec![0u8; 4], Instant::now() - age)
}

#[test]
fn test_evicts_expired() {
    let mut c: HashMap<String, (Vec<u8>, Instant)> = HashMap::new();
    c.insert("fresh".into(), entry(Duration::from_secs(60)));
    c.insert("stale".into(), entry(TTL + Duration::from_secs(1)));
    evict(&mut c, Instant::now(), 0, 0);
    assert!(!c.contains_key("stale"));
    assert!(c.contains_key("fresh"));
}

#[test]
fn test_cap_evicts_oldest_keeps_newest() {
    let mut c: HashMap<String, (Vec<u8>, Instant)> = HashMap::new();
    c.insert("a".into(), entry(Duration::from_secs(600)));
    c.insert("b".into(), entry(Duration::from_secs(500)));
    c.insert("c".into(), entry(Duration::from_secs(400)));
    evict(&mut c, Instant::now(), 2, 0);
    assert_eq!(c.len(), 2);
    assert!(!c.contains_key("a")); // oldest evicted
    assert!(c.contains_key("b") && c.contains_key("c")); // newest kept
}

#[test]
fn test_zero_limits_unlimited() {
    let mut c: HashMap<String, (Vec<u8>, Instant)> = HashMap::new();
    for i in 0..5 {
        c.insert(format!("e{i}"), entry(Duration::from_secs(60)));
    }
    evict(&mut c, Instant::now(), 0, 0); // 0 = disabled, not evict-all
    assert_eq!(c.len(), 5);
}

#[test]
fn test_zero_entries_limit_disables_entry_cap_only() {
    let mut c: HashMap<String, (Vec<u8>, Instant)> = HashMap::new();
    for i in 0..5 {
        c.insert(format!("e{i}"), entry(Duration::from_secs(60)));
    }
    evict(&mut c, Instant::now(), 0, 1_000_000); // entries cap disabled; bytes cap huge
    assert_eq!(c.len(), 5);
}

#[test]
fn test_cap_bytes_evicts_oldest() {
    let mut c: HashMap<String, (Vec<u8>, Instant)> = HashMap::new();
    c.insert(
        "a".into(),
        (vec![0u8; 100], Instant::now() - Duration::from_secs(600)),
    );
    c.insert(
        "b".into(),
        (vec![0u8; 100], Instant::now() - Duration::from_secs(500)),
    );
    c.insert(
        "c".into(),
        (vec![0u8; 100], Instant::now() - Duration::from_secs(400)),
    );
    evict(&mut c, Instant::now(), 0, 250); // 300 bytes > 250
    assert_eq!(c.len(), 2);
    assert!(!c.contains_key("a"));
}

#[test]
fn test_empty_noop() {
    let mut c: HashMap<String, (Vec<u8>, Instant)> = HashMap::new();
    evict(&mut c, Instant::now(), 10, 1000); // must not panic
    assert!(c.is_empty());
}
