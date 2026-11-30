# CtxPane M3 CI, Release, and Hardening Design

## Intent and why

CtxPane has completed M1, M2, and the Linux systemd service template. The remaining Milestone 3 work in the spec includes cross-platform adapters, service templates, packaging/release polish, docs, and hardening. This slice delivers the **Linux-verifiable** M3 polish: automated CI, a simple tag-based release workflow, and targeted hardening/documentation improvements, while explicitly deferring macOS/Windows adapters and `launchd`.

The goal is to make the repository safer to change and easier to release without adding heavy packaging infrastructure or unverifiable platform-specific behavior.

## Goals

- Add GitHub Actions CI for pull requests and pushes to `main`.
- Add a simple GitHub Release workflow triggered by `v*` tags.
- Improve hardening and security documentation with Linux-verifiable checks.
- Keep runtime behavior unchanged except where hardening is explicitly compatible.

## Non-goals

- macOS/Windows clipboard/focus adapters.
- `launchd` service template.
- `cargo-dist` or multi-platform installer generation.
- Telemetry, cloud sync, or remote transport.

## Constraints

- Local-only product behavior remains unchanged.
- UDS remains user-owned `0600` under `$XDG_RUNTIME_DIR`.
- No daemon auto-start by implicit CLI behavior.
- Systemd hardening must not break access to `$XDG_RUNTIME_DIR`, config under `~/.config/ctxpane`, or data under `~/.local/share/ctxpane`.
- Verification in this environment: `cargo test -q` and file/workflow smoke tests; `rustfmt`/`clippy` may be unavailable locally but will run in CI.

## Approaches

### 1. GitHub Actions CI + simple tag release + targeted hardening (chosen)

- **CI:** `.github/workflows/ci.yml` runs on `push` to `main` and `pull_request`. Installs stable Rust with `rustfmt` and `clippy` components. Runs `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test -q`.
- **Release:** `.github/workflows/release.yml` triggers on tags matching `v*`. Builds `cargo build --release`, packages `ctxpane`, `ctxpane`, `README.md`, `LICENSE`, and relevant docs into a Linux x86_64 tarball, generates SHA256 checksum, and publishes a GitHub Release with artifacts.
- **Hardening/docs:** keep systemd unit compatible; add only safe hardening directives (e.g., `UMask=0077`) after verifying no path conflicts. Add/extend tests for service unit and security expectations. Document threat model and operational security boundaries.
- **Tradeoff:** simple, auditable, verifiable now. Linux-only release artifacts initially.

### 2. cargo-dist release system + CI (rejected)

- Use cargo-dist for installers/packages/release workflow generation.
- **Tradeoff:** better long-term packaging, but more tooling and cross-platform assumptions than needed for this Linux-verifiable slice.

### 3. Hardening/docs only (rejected)

- No CI/release automation.
- **Tradeoff:** small, but misses spec packaging/release polish.

## Design

### CI workflow

File: `.github/workflows/ci.yml`

- Triggers: `push` branches `[main]`, `pull_request`.
- Permissions: `contents: read`.
- Job `test` on `ubuntu-latest`:
  - checkout
  - install Rust stable + `rustfmt`, `clippy`
  - cache cargo/target (optional, simple `Swatinem/rust-cache`)
  - `cargo fmt --check`
  - `cargo clippy --all-targets -- -D warnings`
  - `cargo test -q`

### Release workflow

File: `.github/workflows/release.yml`

- Trigger: push tags `v*`.
- Permissions: `contents: write`.
- Job `release` on `ubuntu-latest`:
  - checkout
  - install Rust stable
  - `cargo build --release`
  - package `dist/ctxpane-${tag}-linux-x86_64.tar.gz` containing `ctxpane`, `ctxpane`, `README.md`, `LICENSE`, `docs/linux-service.md`, `docs/mcp-host-config.md`
  - generate `.sha256`
  - create GitHub Release and upload artifacts via `softprops/action-gh-release`

Release docs will describe tagging and the automated workflow.

### Hardening

- **Systemd unit:** review for compatible hardening. Candidate: `UMask=0077`. Avoid `ProtectHome`/`ProtectSystem=strict` defaults that would block `~/.config/ctxpane` and `~/.local/share/ctxpane` unless explicitly configured with allowances; this slice prefers compatibility and clear docs.
- **Runtime/socket:** existing runtime dir is user-owned; socket is `0600`. Add/keep tests where practical. Do not weaken permissions.
- **Config validation:** existing invalid config fails startup; add tests only if gaps are found during implementation.
- **Docs:** update `docs/linux-service.md` and `README.md` with security boundaries, CI/release badges/sections as appropriate.

### Tests

- Extend `tests/service_unit.rs` for any new unit directives.
- Add workflow smoke tests (file existence + key strings) in `tests/ci_workflows.rs` or similar lightweight test; this keeps verification possible with `cargo test -q`.
- Run full `cargo test -q`.

## Risks

- **fmt/clippy unavailable locally:** CI may catch style/lint issues not reproducible here. Mitigation: keep changes minimal, avoid style churn, rely on CI.
- **Systemd hardening regressions:** overly strict sandboxing can break user paths. Mitigation: only compatible directives; document tradeoffs.
- **Release packaging drift:** artifact contents may diverge from docs. Mitigation: explicit file list in workflow and release doc.

## Verification

- `cargo test -q`
- Manual inspection of workflow YAML and docs.
- CI will enforce fmt/clippy/test on GitHub.
