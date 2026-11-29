# ClipWake M3 CI, Release, and Hardening Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add Linux-verifiable M3 polish: GitHub Actions CI, a simple tag-based release workflow, and compatible hardening/docs improvements.

**Architecture:** Keep the existing single-binary Rust daemon/CLI and local-only runtime model. Add repository automation under `.github/workflows/`, lightweight smoke tests under `tests/`, and small compatible systemd/doc hardening updates. Do not change MCP/IPC/runtime behavior beyond safe hardening and documentation.

**Tech Stack:** Rust/Cargo, GitHub Actions YAML, systemd user unit, Markdown docs.

**Spec:** `docs/superpowers/specs/2026-11-29-clipwake-m3-ci-hardening-design.md`

## Global Constraints

- Local-only: no telemetry, no cloud sync, no remote endpoints.
- UDS IPC is user-owned `0600`, located under `$XDG_RUNTIME_DIR/clipwake.sock` (or `CLIPWAKE_SOCKET` override).
- No daemon auto-start by implicit CLI behavior; service management is explicit.
- Systemd hardening must not break access to `$XDG_RUNTIME_DIR`, `~/.config/clipwake`, or `~/.local/share/clipwake`.
- KDE Plasma-first Linux behavior remains; no macOS/Windows adapters or `launchd` in this slice.
- Verification in this environment: `cargo test -q` must pass; `cargo fmt`/`cargo clippy` may be unavailable locally but CI must run them.

## Review Focus

- **CI workflow missing Rust components** - a push/PR run should install `rustfmt` and `clippy` before running checks; otherwise CI fails with "no such command".
- **Release artifact contents drift** - tagged release should include `cw`, `clipwake`, `README.md`, `LICENSE`, and key docs, with a `.sha256` checksum; missing files make releases unusable.
- **Systemd hardening breaks user paths** - added directives must not prevent access to `$XDG_RUNTIME_DIR`, `~/.config/clipwake`, or `~/.local/share/clipwake`.
- **Workflow smoke tests give false confidence** - tests should assert key workflow strings (triggers, commands, artifact names) so accidental deletions/renames are caught by `cargo test -q`.
- **Socket permission/security claim drift** - docs/tests must continue to state/enforce user-owned `0600` socket behavior; no permission relaxation.

---

### Task 1: Add CI workflow with smoke test

**Files:**
- Create: `.github/workflows/ci.yml`
- Create: `tests/ci_workflows.rs`
- Test: `tests/ci_workflows.rs`

**Interfaces:**
- Produces: CI workflow file that runs fmt/clippy/test on GitHub Actions; local smoke test `ci_workflow_has_required_checks`.

- [ ] **Step 1: Write the failing test**

Create `tests/ci_workflows.rs`:

```rust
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
    assert!(content.contains("components: rustfmt, clippy") || content.contains("rustfmt") && content.contains("clippy"));
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --test ci_workflows ci_workflow_has_required_checks -v`
Expected: FAIL with "ci workflow should exist" / NotFound.

- [ ] **Step 3: Write minimal implementation**

Create `.github/workflows/ci.yml`:

```yaml
name: CI

on:
  push:
    branches: [main]
  pull_request:

permissions:
  contents: read

jobs:
  test:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
        with:
          components: rustfmt, clippy
      - uses: Swatinem/rust-cache@v2
      - name: Format
        run: cargo fmt --check
      - name: Clippy
        run: cargo clippy --all-targets -- -D warnings
      - name: Test
        run: cargo test -q
```

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test --test ci_workflows ci_workflow_has_required_checks -v`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add .github/workflows/ci.yml tests/ci_workflows.rs
git commit -m "ci: add GitHub Actions test workflow"
```

### Task 2: Add tag release workflow and release docs

**Files:**
- Create: `.github/workflows/release.yml`
- Modify: `tests/ci_workflows.rs`
- Modify: `docs/releasing.md`
- Modify: `README.md`
- Modify: `.gitignore`
- Test: `tests/ci_workflows.rs`

**Interfaces:**
- Consumes: existing release build expectations in `docs/releasing.md`.
- Produces: tag-triggered release workflow, updated release docs, smoke test `release_workflow_packages_expected_artifacts`.

- [ ] **Step 1: Write the failing test**

Append to `tests/ci_workflows.rs`:

```rust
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
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --test ci_workflows release_workflow_packages_expected_artifacts -v`
Expected: FAIL with "release workflow should exist" / NotFound.

- [ ] **Step 3: Write minimal implementation**

Create `.github/workflows/release.yml`:

```yaml
name: Release

on:
  push:
    tags:
      - "v*"

permissions:
  contents: write

jobs:
  release:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
      - uses: Swatinem/rust-cache@v2
      - name: Build release
        run: cargo build --release
      - name: Package artifacts
        shell: bash
        run: |
          set -euo pipefail
          tag="${{ github.ref_name }}"
          out="dist/clipwake-${tag}-linux-x86_64"
          mkdir -p "$out" dist
          cp target/release/cw target/release/clipwake "$out/"
          cp README.md LICENSE "$out/"
          cp docs/linux-service.md docs/mcp-host-config.md "$out/"
          tar -C dist -czf "dist/clipwake-${tag}-linux-x86_64.tar.gz" "$(basename "$out")"
          (cd dist && sha256sum "clipwake-${tag}-linux-x86_64.tar.gz" > "clipwake-${tag}-linux-x86_64.tar.gz.sha256")
      - name: Publish GitHub Release
        uses: softprops/action-gh-release@v2
        with:
          files: |
            dist/clipwake-${{ github.ref_name }}-linux-x86_64.tar.gz
            dist/clipwake-${{ github.ref_name }}-linux-x86_64.tar.gz.sha256
```

Update `docs/releasing.md` to mention the automated tag workflow and local pre-tag checks. Add `dist/` to `.gitignore`. Add a short CI/release note to `README.md` (Development/Docs section as appropriate) without claiming unsupported platforms.

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test --test ci_workflows release_workflow_packages_expected_artifacts -v`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add .github/workflows/release.yml tests/ci_workflows.rs docs/releasing.md README.md .gitignore
git commit -m "ci: add tag release workflow"
```

### Task 3: Compatible hardening and security docs

**Files:**
- Modify: `contrib/systemd/user/clipwake.service`
- Modify: `tests/service_unit.rs`
- Modify: `docs/linux-service.md`
- Test: `tests/service_unit.rs`

**Interfaces:**
- Consumes: existing systemd user unit and Linux service docs.
- Produces: compatible hardening directive (`UMask=0077`) and clearer security documentation; smoke test coverage.

- [ ] **Step 1: Write the failing test**

Extend `tests/service_unit.rs`:

```rust
#[test]
fn systemd_user_unit_has_private_umask() {
    let path = repo_root().join("contrib/systemd/user/clipwake.service");
    let content = std::fs::read_to_string(&path).expect("service unit should exist");
    assert!(content.contains("UMask=0077"));
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --test service_unit systemd_user_unit_has_private_umask -v`
Expected: FAIL with assertion `content.contains("UMask=0077")`.

- [ ] **Step 3: Write minimal implementation**

Add `UMask=0077` to `[Service]` in `contrib/systemd/user/clipwake.service`. Update `docs/linux-service.md` security notes to explain: service runs as user, socket is user-owned `0600` under `$XDG_RUNTIME_DIR`, UMask hardens created files, and avoid overly strict sandbox directives that block `~/.config/clipwake` or `~/.local/share/clipwake`.

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test --test service_unit -v`
Expected: PASS.

- [ ] **Step 5: Run full verification**

Run: `cargo test -q`
Expected: PASS (all existing and new tests).

- [ ] **Step 6: Commit**

```bash
git add contrib/systemd/user/clipwake.service tests/service_unit.rs docs/linux-service.md
git commit -m "chore: harden linux service defaults"
```

## Final Verification

- [ ] **Run:** `cargo test -q`
- [ ] **Run:** `git status --short` (expect clean after commits)
- [ ] **Note:** `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` are enforced by CI workflow; run locally if toolchain components are installed.
