use std::path::PathBuf;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn systemd_user_unit_exists() {
    let path = repo_root().join("contrib/systemd/user/ctxpane.service");
    let content = std::fs::read_to_string(&path).expect("service unit should exist");
    assert!(content.contains("ExecStart="));
    assert!(content.contains("ctxpane daemon"));
    assert!(content.contains("WantedBy=default.target"));
}

#[test]
fn systemd_user_unit_has_hardening() {
    let path = repo_root().join("contrib/systemd/user/ctxpane.service");
    let content = std::fs::read_to_string(&path).expect("service unit should exist");
    assert!(content.contains("NoNewPrivileges=yes"));
    assert!(content.contains("PrivateTmp=yes"));
}

#[test]
fn systemd_user_unit_has_private_umask() {
    let path = repo_root().join("contrib/systemd/user/ctxpane.service");
    let content = std::fs::read_to_string(&path).expect("service unit should exist");
    assert!(content.contains("UMask=0077"));
}
