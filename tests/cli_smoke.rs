#[test]
fn cli_help_lists_core_commands() {
    let out = std::process::Command::new(assert_cmd::cargo::cargo_bin!("ctxpane"))
        .arg("--help")
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success());
    for cmd in ["daemon", "mcp", "status", "pad", "clear"] {
        assert!(stdout.contains(cmd), "missing {cmd}");
    }
}

#[test]
fn pad_push_writes_markdown_file() {
    let dir = tempfile::tempdir().unwrap();
    let mut cmd = assert_cmd::Command::cargo_bin("ctxpane").unwrap();
    cmd.env("CTXPANE_SCRATCHPAD_DIR", dir.path())
        .args(["pad", "push", "build-log"])
        .write_stdin("cargo test failed")
        .assert()
        .success();
    let body = std::fs::read_to_string(dir.path().join("build-log.md")).unwrap();
    assert_eq!(body, "cargo test failed");
}

#[tokio::test]
async fn smoke_daemon_status_and_clear() {
    let rt = ctxpane::testutil::start_test_daemon().await;
    ctxpane::ipc::client::inject_test_clipboard(&rt.socket, "com.test.app", "win", "hello smoke")
        .await
        .unwrap();
    let status = ctxpane::ipc::client::status(&rt.socket).await.unwrap();
    assert!(status.store.clipboard_count >= 1);
    ctxpane::ipc::client::clear(&rt.socket, ctxpane::model::ClearScope::Clipboard)
        .await
        .unwrap();
    let status2 = ctxpane::ipc::client::status(&rt.socket).await.unwrap();
    assert_eq!(status2.store.clipboard_count, 0);
}

#[test]
fn mcp_command_reports_missing_daemon() {
    let dir = tempfile::tempdir().unwrap();
    let mut cmd = assert_cmd::Command::cargo_bin("ctxpane").unwrap();
    cmd.env("CTXPANE_SOCKET", dir.path().join("missing.sock"))
        .arg("mcp")
        .assert()
        .failure()
        .stderr(predicates::str::contains("ctxpane daemon"));
}
