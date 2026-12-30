#[test]
fn store_round_trips_clipboard_and_searches() {
    let store = ctxpane::store::sqlite::SqliteStore::open_memory().unwrap();
    let item = ctxpane::model::ClipboardItem::new_text(
        "com.mitchellh.ghostty",
        "zsh",
        "error[E0382]: borrow of moved value",
    );
    let id = item.id.clone();
    store.insert_clipboard(&item).unwrap();
    let got = store.get_clipboard(&id).unwrap().unwrap();
    assert_eq!(
        got.content.as_deref(),
        Some("error[E0382]: borrow of moved value")
    );
    let hits = store
        .search("E0382", ctxpane::model::SourceType::All, 120)
        .unwrap();
    assert_eq!(hits.len(), 1);
}

#[test]
fn retention_caps_clipboard_items() {
    let store = ctxpane::store::sqlite::SqliteStore::open_memory().unwrap();
    for i in 0..3 {
        store
            .insert_clipboard(&ctxpane::model::ClipboardItem::new_text(
                "app",
                "t",
                &format!("item-{i}"),
            ))
            .unwrap();
    }
    store.enforce_clipboard_limit(2).unwrap();
    assert_eq!(store.recent_clipboard(10).unwrap().len(), 2);
}

#[test]
fn dedupe_suppresses_adjacent_identical_content() {
    let mut d = ctxpane::privacy::dedupe::ContentDeduper::new();
    assert!(d.should_store("same"));
    assert!(!d.should_store("same"));
    assert!(d.should_store("different"));
}

#[test]
fn max_item_bytes_rejects_oversized_content() {
    assert!(ctxpane::privacy::dedupe::exceeds_max_item_bytes("hello", 4));
    assert!(!ctxpane::privacy::dedupe::exceeds_max_item_bytes(
        "hello", 5
    ));
}

#[test]
fn search_since_minutes_filters_items_outside_the_window() {
    let store = ctxpane::store::sqlite::SqliteStore::open_memory().unwrap();
    store
        .insert_clipboard(&ctxpane::model::ClipboardItem::new_text(
            "com.mitchellh.ghostty",
            "zsh",
            "old error[E0382]: borrow of moved value",
        ))
        .unwrap();
    // A zero-minute window excludes even just-inserted items because their
    // timestamp is older than the cutoff computed at search time.
    let hits = store
        .search("E0382", ctxpane::model::SourceType::All, 0)
        .unwrap();
    assert!(hits.is_empty(), "expected no hits, got {hits:?}");
}

#[test]
fn search_since_minutes_u64_max_keeps_fresh_items() {
    let store = ctxpane::store::sqlite::SqliteStore::open_memory().unwrap();
    store
        .insert_clipboard(&ctxpane::model::ClipboardItem::new_text(
            "app",
            "t",
            "error[E0382] hello",
        ))
        .unwrap();
    // A u64::MAX window is unbounded: no wrapping may happen in the cutoff.
    let hits = store
        .search("E0382", ctxpane::model::SourceType::All, u64::MAX)
        .unwrap();
    assert_eq!(hits.len(), 1, "expected the fresh item to be kept");
}

#[test]
fn search_since_minutes_excludes_items_outside_a_positive_window() {
    let store = ctxpane::store::sqlite::SqliteStore::open_memory().unwrap();
    let mut old = ctxpane::model::ClipboardItem::new_text(
        "app",
        "t",
        "error[E0382] old",
    );
    old.timestamp = chrono::Utc::now() - chrono::Duration::hours(2);
    store.insert_clipboard(&old).unwrap();
    store
        .insert_clipboard(&ctxpane::model::ClipboardItem::new_text(
            "app",
            "t",
            "error[E0382] fresh",
        ))
        .unwrap();

    // 60-minute window: only the fresh item.
    let hits = store
        .search("E0382", ctxpane::model::SourceType::All, 60)
        .unwrap();
    assert_eq!(hits.len(), 1);
    assert!(hits[0].snippet.contains("fresh"));

    // Large window: both items.
    let hits = store
        .search("E0382", ctxpane::model::SourceType::All, 24 * 60)
        .unwrap();
    assert_eq!(hits.len(), 2);
}
