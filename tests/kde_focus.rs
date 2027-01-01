#[test]
fn parses_active_window_from_kdotool_outputs() {
    let ev = ctxpane::adapters::linux_kde_focus::parse_active_window(
        "{abcbd1aa-c746-4383-86f8-20907be79ed6}",
        "google-chrome",
        "OpenCode - Google Chrome",
    )
    .expect("should parse");
    assert_eq!(ev.app_id, "google-chrome");
    assert_eq!(ev.window_title, "OpenCode - Google Chrome");
}

#[test]
fn malformed_id_yields_none() {
    assert!(ctxpane::adapters::linux_kde_focus::parse_window_id("").is_none());
    assert!(
        ctxpane::adapters::linux_kde_focus::parse_active_window("not-a-uuid", "class", "title").is_none()
    );
}

#[test]
fn fallback_prefers_kdotool_then_qdbus() {
    use ctxpane::adapters::FocusEvent;
    let k = FocusEvent {
        app_id: "kde".into(),
        app_name: "kde".into(),
        window_title: "kde-title".into(),
    };
    let q = FocusEvent {
        app_id: "qdbus".into(),
        app_name: "qdbus".into(),
        window_title: "qdbus-title".into(),
    };
    // kdotool wins when present
    let ev = ctxpane::adapters::linux_kde_focus::select_focus(Some(k.clone()), Some(q.clone())).unwrap();
    assert_eq!(ev.app_id, "kde");
    // falls back to qdbus when kdotool yields nothing
    let ev = ctxpane::adapters::linux_kde_focus::select_focus(None, Some(q.clone())).unwrap();
    assert_eq!(ev.app_id, "qdbus");
    // none at all
    assert!(ctxpane::adapters::linux_kde_focus::select_focus(None, None).is_none());
}

#[test]
fn live_kdotool_active_window_if_available() {
    if !ctxpane::adapters::linux_kde_focus::kdotool_available() {
        eprintln!("kdotool not available; skipping");
        return;
    }
    if let Some(ev) = ctxpane::adapters::linux_kde_focus::active_window_kdotool() {
        assert!(!ev.app_id.is_empty());
        assert!(!ev.window_title.is_empty());
    }
}
