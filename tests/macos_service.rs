use std::path::PathBuf;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn launchd_plist_has_required_keys() {
    let path = repo_root().join("contrib/launchd/io.ctxpane.daemon.plist");
    let content = std::fs::read_to_string(&path).expect("launchd plist should exist");
    assert!(content.contains("<key>Label</key>"));
    assert!(content.contains("io.ctxpane.daemon"));
    assert!(content.contains("<key>ProgramArguments</key>"));
    assert!(content.contains("<string>daemon</string>"));
    assert!(content.contains("ctxpane"));
    assert!(content.contains("<key>RunAtLoad</key>"));
    assert!(content.contains("<key>KeepAlive</key>"));
}

#[test]
fn macos_service_docs_exist() {
    let path = repo_root().join("docs/macos-service.md");
    let content = std::fs::read_to_string(&path).expect("macos service docs should exist");
    assert!(content.contains("LaunchAgent"));
    assert!(content.contains("~/Library/LaunchAgents/io.ctxpane.daemon.plist"));
    assert!(content.contains("launchctl"));
    assert!(content.contains("ctxpane status"));
    assert!(content.contains("0600"));
    assert!(!content.to_lowercase().contains("launchdaemon"));
}

#[test]
fn readme_links_macos_service() {
    let path = repo_root().join("README.md");
    let content = std::fs::read_to_string(&path).expect("README should exist");
    assert!(content.contains("docs/macos-service.md"));
    assert!(content.contains("contrib/launchd/io.ctxpane.daemon.plist"));
}
