# CtxPane M3 launchd Service Template Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add a macOS LaunchAgent service template, docs, and smoke tests to complete the M3 service-template requirement.

**Architecture:** Add a static `launchd` plist template under `contrib/launchd/`, parallel macOS service docs, README links, and Rust smoke tests that assert required plist keys/strings. No runtime macOS verification in this Linux environment; tests are file-content smoke checks like the existing systemd tests.

**Tech Stack:** Launchd plist XML, Markdown docs, Rust integration tests (`cargo test`).

**Spec:** `docs/superpowers/specs/2026-11-29-ctxpane-m3-launchd-design.md`

## Global Constraints

- Local-only, user-run daemon; no system-wide/root LaunchDaemon.
- Template must run `ctxpane daemon` and be easy to edit for custom binary paths.
- Keep the template minimal and conservative; document that users should verify on their macOS version.
- Linux-verifiable only in this environment: smoke tests and `cargo test -q`; no macOS runtime claims.

## Review Focus

- **Plist missing required keys** - LaunchAgent template must include `Label`, `ProgramArguments` with `ctxpane daemon`, `RunAtLoad`, and `KeepAlive`; missing keys make the service unusable.
- **System-wide/root service drift** - docs/template must not instruct users to install a LaunchDaemon or run as root; CtxPane is user-local with a `0600` runtime socket.
- **Hardcoded-path confusion** - plist uses an absolute placeholder binary path; docs must clearly tell users to edit it for their install location.
- **README/docs drift** - README should reference macOS service template/docs alongside Linux service; missing links make the template undiscoverable.
- **False runtime confidence** - tests/docs must not claim macOS runtime verification in this Linux environment; smoke tests only assert template content.

---

### Task 1: Add launchd plist template with smoke test

**Files:**
- Create: `contrib/launchd/io.ctxpane.daemon.plist`
- Create: `tests/macos_service.rs`
- Test: `tests/macos_service.rs`

**Interfaces:**
- Produces: LaunchAgent plist template at `contrib/launchd/io.ctxpane.daemon.plist`; smoke test `launchd_plist_has_required_keys`.

- [ ] **Step 1: Write the failing test**

Create `tests/macos_service.rs`:

```rust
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
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --test macos_service launchd_plist_has_required_keys -v`
Expected: FAIL because `contrib/launchd/io.ctxpane.daemon.plist` does not exist.

- [ ] **Step 3: Write minimal implementation**

Create `contrib/launchd/io.ctxpane.daemon.plist`:

```xml
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>io.ctxpane.daemon</string>

  <key>ProgramArguments</key>
  <array>
    <string>/Users/USERNAME/.cargo/bin/ctxpane</string>
    <string>daemon</string>
  </array>

  <key>RunAtLoad</key>
  <true/>

  <key>KeepAlive</key>
  <true/>

  <key>ProcessType</key>
  <string>Background</string>

  <key>EnvironmentVariables</key>
  <dict>
    <key>RUST_LOG</key>
    <string>info</string>
  </dict>

  <key>StandardOutPath</key>
  <string>/Users/USERNAME/Library/Logs/ctxpane.log</string>

  <key>StandardErrorPath</key>
  <string>/Users/USERNAME/Library/Logs/ctxpane.err.log</string>
</dict>
</plist>
```

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test --test macos_service launchd_plist_has_required_keys -v`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add contrib/launchd/io.ctxpane.daemon.plist tests/macos_service.rs
git commit -m "feat: add launchd service template"
```

### Task 2: Add macOS service docs and README wiring

**Files:**
- Create: `docs/macos-service.md`
- Modify: `README.md`
- Modify: `tests/macos_service.rs`
- Test: `tests/macos_service.rs`

**Interfaces:**
- Consumes: plist template from Task 1.
- Produces: macOS service documentation and README discoverability; smoke tests `macos_service_docs_exist` and `readme_links_macos_service`.

- [ ] **Step 1: Write the failing tests**

Append to `tests/macos_service.rs`:

```rust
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
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --test macos_service macos_service_docs_exist -v`
Expected: FAIL because `docs/macos-service.md` does not exist.

- [ ] **Step 3: Write minimal implementation**

Create `docs/macos-service.md`:

```md
# macOS Service (launchd LaunchAgent)

CtxPane can run as a macOS LaunchAgent for the current user.

> This template is provided for Milestone 3 service coverage. Validate it on your macOS version before relying on it.

## Install

1. Build or install `ctxpane`:
   ```bash
   cargo install --path .
   ```
2. Copy the LaunchAgent template:
   ```bash
   mkdir -p ~/Library/LaunchAgents ~/Library/Logs
   cp contrib/launchd/io.ctxpane.daemon.plist ~/Library/LaunchAgents/io.ctxpane.daemon.plist
   ```
3. Edit `ProgramArguments` in `~/Library/LaunchAgents/io.ctxpane.daemon.plist` so the first string points to your `ctxpane` binary (for example `/Users/you/.cargo/bin/ctxpane`).
4. Load the agent:
   ```bash
   launchctl bootstrap gui/$(id -u) ~/Library/LaunchAgents/io.ctxpane.daemon.plist
   launchctl enable gui/$(id -u)/io.ctxpane.daemon
   launchctl kickstart -k gui/$(id -u)/io.ctxpane.daemon
   ```

## Verify

```bash
launchctl print gui/$(id -u)/io.ctxpane.daemon
ctxpane status
```

## Logs

```bash
tail -f ~/Library/Logs/ctxpane.log ~/Library/Logs/ctxpane.err.log
```

## Security notes

- CtxPane is local-only and uses a user-owned Unix domain socket (`0600`) under the runtime directory.
- Run as a user LaunchAgent, not a system-wide LaunchDaemon.
- Review log paths and binary path before loading the template. If you use a custom config/data location, ensure the user account has access.
```

Update `README.md`:

- Add a `## macOS Service` section after `## Linux Service`:

```md
## macOS Service

A launchd LaunchAgent template is provided at `contrib/launchd/io.ctxpane.daemon.plist`. See [`docs/macos-service.md`](docs/macos-service.md) for installation and security notes.
```

- Add macOS service to `## Docs`:

```md
- macOS service: `docs/macos-service.md`
```

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --test macos_service -v`
Expected: PASS (all macos_service tests).

- [ ] **Step 5: Run full tests**

Run: `cargo test -q`
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add docs/macos-service.md README.md tests/macos_service.rs
git commit -m "docs: add macos launchd service guide"
```
