#[tokio::test]
async fn status_reports_store_capabilities_and_current_context() {
    let rt = ctxpane::testutil::start_test_daemon().await;
    let resp = ctxpane::ipc::client::status(&rt.socket).await.unwrap();
    let _ = resp.store.clipboard_count;
    assert!(!resp.capabilities.backend.is_empty());
    // response includes memory usage, current focused window, latest clipboard summary (Option A metadata for images)
    let _ = resp.store.memory_bytes;
    let _ = resp.current_window;
    let _ = resp.latest_clipboard;
}

#[tokio::test]
async fn missing_daemon_returns_actionable_error() {
    let err = ctxpane::ipc::client::status(std::path::Path::new("/tmp/nope.sock"))
        .await
        .unwrap_err()
        .to_string();
    assert!(err.contains("ctxpane daemon"));
}

#[tokio::test]
async fn scratchpad_ipc_round_trip() {
    let rt = ctxpane::testutil::start_test_daemon().await;
    ctxpane::ipc::client::write_scratchpad(&rt.socket, "notes", "hello", "replace")
        .await
        .unwrap();
    let pad = ctxpane::ipc::client::get_scratchpad(&rt.socket, "notes")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(pad.name, "notes");
    assert_eq!(pad.content, "hello");
    let pads = ctxpane::ipc::client::list_scratchpads(&rt.socket)
        .await
        .unwrap();
    assert!(pads.iter().any(|p| p.name == "notes"));
}
