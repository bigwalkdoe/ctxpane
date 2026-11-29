#[test]
fn store_round_trips_clipboard_and_searches() {
    let store = clipwake::store::sqlite::SqliteStore::open_memory().unwrap();
    let item = clipwake::model::ClipboardItem::new_text(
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
        .search("E0382", clipwake::model::SourceType::All, 120)
        .unwrap();
    assert_eq!(hits.len(), 1);
}

#[test]
fn retention_caps_clipboard_items() {
    let store = clipwake::store::sqlite::SqliteStore::open_memory().unwrap();
    for i in 0..3 {
        store
            .insert_clipboard(&clipwake::model::ClipboardItem::new_text(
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
    let mut d = clipwake::privacy::dedupe::ContentDeduper::new();
    assert!(d.should_store("same"));
    assert!(!d.should_store("same"));
    assert!(d.should_store("different"));
}

#[test]
fn max_item_bytes_rejects_oversized_content() {
    assert!(clipwake::privacy::dedupe::exceeds_max_item_bytes(
        "hello", 4
    ));
    assert!(!clipwake::privacy::dedupe::exceeds_max_item_bytes(
        "hello", 5
    ));
}
