# CtxPane M3 Linux Polish Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add Linux service/install polish for CtxPane: systemd user service, packaging/release metadata, and basic hardening/docs.

**Architecture:** Keep the single-binary Rust daemon/CLI architecture. Add a systemd `--user` unit under `contrib/systemd/user/ctxpane.service`, document installation/operation, and apply small release/hardening improvements without changing runtime behavior.

**Tech Stack:** Rust (Cargo), systemd user units, Markdown docs.

**Spec:** `docs/superpowers/specs/2026-11-29-ctxpane-design.md` (Milestone 3 - Cross-platform & polish; this plan implements the Linux polish subset: service templates, packaging/release polish, docs, hardening).

## Global Constraints

- Local-only: no telemetry, no cloud sync, no remote endpoints.
- UDS IPC is user-owned `0600`, located under runtime dir.
- No daemon auto-start by implicit CLI behavior; service management is explicit via systemd.
- KDE Plasma-first Linux behavior remains; no macOS/Windows adapter work in this plan.
- Keep changes small and verifiable with `cargo test -q`.

## Review Focus

- **Systemd unit uses user runtime paths correctly** - unit should run `ctxpane daemon` and not assume root/system paths.
- **Service hardening directives do not break XDG runtime/socket access** - sandboxing must allow `$XDG_RUNTIME_DIR/ctxpane.sock` and configured data dirs.
- **Docs match actual CLI behavior** - no claims of auto-start or unsupported platforms.
- **Release profile changes do not affect debug/test behavior unexpectedly** - only `[profile.release]`.
- **Socket/runtime permissions remain private** - no relaxation of 0600/0700 expectations.

---

### Task 1: Add systemd user service and install docs

**Files:**
- Create: `contrib/systemd/user/ctxpane.service`
- Modify: `README.md`
- Create: `docs/linux-service.md`
- Test: `tests/cli_smoke.rs` (or new doc/unit smoke test file)

**Interfaces:**
- Produces: systemd user unit that runs `ctxpane daemon`; docs instructing `systemctl --user daemon-reload`, `enable --now`.

- [ ] **Step 1: Write failing test**

Add a test that asserts `contrib/systemd/user/ctxpane.service` exists and contains `ExecStart=` with `ctxpane daemon` and `WantedBy=default.target`.

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --test service_unit systemd_user_unit_exists -v`
Expected: FAIL because file/test missing.

- [ ] **Step 3: Implement minimal service/docs**

Create service unit with `Description`, `ExecStart=%h/.cargo/bin/ctxpane daemon`? Prefer `ctxpane daemon` (PATH) or `/usr/bin/ctxpane daemon`? Use `ExecStart=ctxpane daemon` and document PATH; alternatively `ExecStart=%h/.cargo/bin/ctxpane daemon` is too specific. Better `ExecStart=ctxpane daemon` with Environment PATH note in docs; for systemd user, may need full path - but keep simple and document. Include restart and hardening directives that are compatible with user service.

Add `docs/linux-service.md` and README section.

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test --test service_unit systemd_user_unit_exists -v`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add contrib/systemd/user/ctxpane.service docs/linux-service.md README.md tests/service_unit.rs
git commit -m "feat: add systemd user service template"
```

### Task 2: Packaging and release polish

**Files:**
- Modify: `Cargo.toml`
- Modify: `README.md`
- Create: `docs/releasing.md`

**Interfaces:**
- Produces: release profile and basic release/install documentation.

- [ ] **Step 1: Write failing test**

Add test/check that Cargo.toml contains `[profile.release]` and `strip = true` (or equivalent) and docs/releasing.md exists.

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --test packaging packaging_metadata_present -v`
Expected: FAIL.

- [ ] **Step 3: Implement minimal packaging polish**

Add:

```toml
[profile.release]
codegen-units = 1
lto = "thin"
strip = true
```

Add `docs/releasing.md` with `cargo test -q`, `cargo build --release`, tag/publish checklist. Update README install section with `cargo install --path .`.

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test --test packaging packaging_metadata_present -v`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add Cargo.toml README.md docs/releasing.md tests/packaging.rs
git commit -m "chore: add release and packaging polish"
```

### Task 3: Hardening and docs verification

**Files:**
- Modify: `contrib/systemd/user/ctxpane.service`
- Modify: `docs/linux-service.md`
- Modify: `README.md`
- Test: `tests/service_unit.rs`

**Interfaces:**
- Produces: documented/templated hardening settings and full green test suite.

- [ ] **Step 1: Write failing test**

Extend service unit test to assert hardening directives are present (`NoNewPrivileges=yes`, `PrivateTmp=yes`) while keeping user-service compatibility.

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --test service_unit -v`
Expected: FAIL for missing directives.

- [ ] **Step 3: Implement minimal hardening**

Add compatible hardening directives to systemd unit; document security model in docs/linux-service.md.

- [ ] **Step 4: Run full verification**

Run: `cargo test -q`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add contrib/systemd/user/ctxpane.service docs/linux-service.md README.md tests/service_unit.rs
git commit -m "docs: harden linux service deployment"
```
