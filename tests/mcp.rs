#[tokio::test]
async fn mcp_module_exposes_run_stdio() {
    let socket = std::path::PathBuf::from("/tmp/does-not-exist-clipwake.sock");
    let err = clipwake::mcp::run_stdio(socket)
        .await
        .unwrap_err()
        .to_string();
    assert!(err.contains("cw daemon") || err.to_lowercase().contains("socket"));
}

#[tokio::test]
async fn mcp_tools_map_to_ipc() {
    let rt = clipwake::testutil::start_test_daemon().await;
    clipwake::ipc::client::inject_test_clipboard(&rt.socket, "app", "win", "hello mcp")
        .await
        .unwrap();
    let result = clipwake::mcp::server::call_search_context(&rt.socket, "hello", "all", 60)
        .await
        .unwrap();
    assert!(result.to_string().contains("hello"));
}

#[tokio::test]
async fn mcp_resources_expose_context() {
    let rt = clipwake::testutil::start_test_daemon().await;
    clipwake::ipc::client::inject_test_clipboard(&rt.socket, "app", "win", "resource text")
        .await
        .unwrap();
    let now = clipwake::mcp::server::read_resource_text(&rt.socket, "clipwake://now")
        .await
        .unwrap();
    assert!(now.contains("clipboard_count") || now.contains("now"));
    let recent =
        clipwake::mcp::server::read_resource_text(&rt.socket, "clipwake://clipboard/recent")
            .await
            .unwrap();
    assert!(recent.contains("resource text"));
}

#[tokio::test]
async fn mcp_m2_smoke() {
    let rt = clipwake::testutil::start_test_daemon().await;
    clipwake::ipc::client::inject_test_clipboard(&rt.socket, "app", "win", "smoke clip")
        .await
        .unwrap();

    // tools
    let search = clipwake::mcp::server::call_search_context(&rt.socket, "smoke", "all", 60)
        .await
        .unwrap();
    assert!(search.to_string().contains("smoke"));

    let pad =
        clipwake::mcp::server::call_write_scratchpad(&rt.socket, "m2-smoke", "scratch content")
            .await
            .unwrap();
    assert!(pad.to_string().contains("m2-smoke") || pad.to_string().contains("ok"));

    let got_pad =
        clipwake::mcp::server::read_resource_text(&rt.socket, "clipwake://scratchpad/m2-smoke")
            .await
            .unwrap();
    assert!(got_pad.contains("scratch content"));

    // resources
    let trail = clipwake::mcp::server::read_resource_text(&rt.socket, "clipwake://windows/trail")
        .await
        .unwrap();
    assert!(trail.starts_with('[') || trail.contains("window"));

    // clear
    let cleared = clipwake::mcp::server::call_clear_context(&rt.socket, "all")
        .await
        .unwrap();
    assert!(cleared.to_string().contains("ok") || cleared.to_string().contains("true"));
}
