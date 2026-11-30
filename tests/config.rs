#[test]
fn defaults_match_spec() {
    let cfg = ctxpane::config::Config::default();
    assert_eq!(
        cfg.storage.mode,
        ctxpane::config::StorageMode::EphemeralSqlite
    );
    assert_eq!(cfg.storage.ttl_minutes, 240);
    assert_eq!(cfg.storage.max_clipboard_items, 100);
    assert_eq!(cfg.storage.max_item_bytes, 524_288);
    assert!(cfg.privacy.redact_secrets);
    assert_eq!(
        cfg.privacy.redaction_action,
        ctxpane::config::RedactionAction::Mask
    );
    assert_eq!(cfg.window_tracker.min_focus_duration_ms, 1500);
    assert_eq!(cfg.window_tracker.max_trail_length, 25);
    assert_eq!(cfg.scratchpad.auto_expire_hours, 24);
    assert!(!cfg.scratchpad.delete_files_on_expiry);
}

#[test]
fn invalid_config_fails_clearly() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("config.toml");
    std::fs::write(&p, "[storage]\nmode='nope'\n").unwrap();
    let err = ctxpane::config::Config::load(Some(p))
        .unwrap_err()
        .to_string();
    assert!(err.to_lowercase().contains("config"));
}
