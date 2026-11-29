use std::path::PathBuf;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn launchd_plist_has_required_keys() {
    let path = repo_root().join("contrib/launchd/io.clipwake.daemon.plist");
    let content = std::fs::read_to_string(&path).expect("launchd plist should exist");
    assert!(content.contains("<key>Label</key>"));
    assert!(content.contains("io.clipwake.daemon"));
    assert!(content.contains("<key>ProgramArguments</key>"));
    assert!(content.contains("<string>daemon</string>"));
    assert!(content.contains("cw"));
    assert!(content.contains("<key>RunAtLoad</key>"));
    assert!(content.contains("<key>KeepAlive</key>"));
}
