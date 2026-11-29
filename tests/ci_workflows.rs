use std::path::PathBuf;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn ci_workflow_has_required_checks() {
    let path = repo_root().join(".github/workflows/ci.yml");
    let content = std::fs::read_to_string(&path).expect("ci workflow should exist");
    assert!(content.contains("pull_request"));
    assert!(content.contains("push"));
    assert!(content.contains("branches: [main]") || content.contains("branches:\n      - main"));
    assert!(content.contains("cargo fmt --check"));
    assert!(content.contains("cargo clippy --all-targets -- -D warnings"));
    assert!(content.contains("cargo test -q"));
    assert!(
        content.contains("components: rustfmt, clippy")
            || content.contains("rustfmt") && content.contains("clippy")
    );
}

#[test]
fn release_workflow_packages_expected_artifacts() {
    let path = repo_root().join(".github/workflows/release.yml");
    let content = std::fs::read_to_string(&path).expect("release workflow should exist");
    assert!(content.contains("tags:"));
    assert!(content.contains("v*"));
    assert!(content.contains("cargo build --release"));
    assert!(content.contains("clipwake-${{ github.ref_name }}-linux-x86_64.tar.gz"));
    assert!(content.contains("sha256sum"));
    assert!(content.contains("softprops/action-gh-release"));
    assert!(content.contains("cw"));
    assert!(content.contains("clipwake"));
}
