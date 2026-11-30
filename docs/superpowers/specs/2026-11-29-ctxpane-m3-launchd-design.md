# CtxPane M3 launchd Service Template Design

## Intent

Complete the Milestone 3 "service templates" requirement by adding a macOS LaunchAgent template for CtxPane, parallel to the existing Linux systemd user service. This is a Linux-verifiable template/docs/tests slice; macOS runtime behavior is not verified in this environment.

## Goals

- Add a `launchd` LaunchAgent plist template under `contrib/launchd/`.
- Add macOS service installation/verification/security docs.
- Update README to reference the macOS service template.
- Add smoke tests that assert key plist keys/values and docs presence.

## Non-goals

- macOS clipboard/focus adapters.
- Windows adapters or service templates.
- Runtime verification on macOS.
- Auto-install scripts or package-manager integration.

## Constraints

- Local-only, user-run daemon; no system-wide/root LaunchDaemon.
- Template must run `ctxpane daemon` and be easy to edit for custom binary paths.
- Keep the template minimal and conservative; document that users should verify on their macOS version.

## Approaches

### 1. Static template + docs + smoke tests (chosen)

- Add `contrib/launchd/io.ctxpane.daemon.plist` with `Label`, `ProgramArguments` (`ctxpane daemon`), `RunAtLoad`, `KeepAlive`, `ProcessType`, log paths, and `RUST_LOG`.
- Add `docs/macos-service.md` mirroring `docs/linux-service.md` structure: install, edit path, load/start, verify, logs, security notes.
- Add `tests/service_unit.rs`-style smoke tests (new `tests/macos_service.rs` or extend service tests) checking plist contains required keys/values.
- **Tradeoff:** no runtime proof on macOS. **Payoff:** completes M3 template requirement with low risk and Linux-verifiable tests.

### 2. Cross-platform CI macOS smoke job (rejected for this slice)

- Add macOS GitHub Actions job to `launchctl bootstrap`/validate plist.
- **Tradeoff:** real runner signal. **Cost:** more CI complexity and still limited without full macOS adapter/runtime context; better as follow-up once macOS behavior exists.

### 3. Implement macOS adapters now (rejected for this slice)

- Build NSPasteboard/Accessibility adapters.
- **Tradeoff:** most M3 progress. **Cost:** cannot runtime-verify on Linux; high risk of unverified behavior.

## Design

### Files

- Create: `contrib/launchd/io.ctxpane.daemon.plist`
- Create: `docs/macos-service.md`
- Create: `tests/macos_service.rs`
- Modify: `README.md` (add macOS Service section and docs link)

### Plist template

- `Label`: `io.ctxpane.daemon`
- `ProgramArguments`: absolute placeholder path to `ctxpane` plus `daemon`; docs instruct user to edit.
- `RunAtLoad`: `true`
- `KeepAlive`: `true` (simple restart behavior; document)
- `ProcessType`: `Background`
- `EnvironmentVariables`: `RUST_LOG=info`
- `StandardOutPath` / `StandardErrorPath`: `~/Library/Logs/ctxpane.log` and `~/Library/Logs/ctxpane.err.log` paths documented as editable (use absolute paths in plist; docs explain).

### Docs

`docs/macos-service.md` will cover:
- Copy plist to `~/Library/LaunchAgents/`.
- Edit `ProgramArguments` binary path.
- `launchctl bootstrap gui/$(id -u) ~/Library/LaunchAgents/io.ctxpane.daemon.plist` / `launchctl enable`/`kickstart` or legacy `load -w` note; prefer modern commands with a note.
- Verify with `launchctl print gui/$(id -u)/io.ctxpane.daemon` and `ctxpane status`.
- Logs and security notes: runs as user, local-only socket `0600` under runtime dir, avoid system LaunchDaemon.

### Tests

Smoke tests assert plist exists and contains required keys/strings (`Label`, `io.ctxpane.daemon`, `ProgramArguments`, `ctxpane`, `daemon`, `RunAtLoad`, `KeepAlive`). README/docs presence can be covered by simple file assertions where useful.

## Risks

- **macOS runtime unverified:** template may need adjustment on real macOS. Mitigation: keep minimal, document clearly, smoke-test key strings.
- **Log path assumptions:** `~/Library/Logs` may need creation; docs should mention `mkdir -p ~/Library/Logs`.

## Approval gate

No product code/scaffolding beyond this design doc until approved. After approval, invoke `writing-plans`.
