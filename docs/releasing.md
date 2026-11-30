# Releasing CtxPane

## Automated release (GitHub Actions)

Pushing a tag matching `v*` triggers `.github/workflows/release.yml`. The workflow builds the Linux x86_64 release, packages `ctxpane`, `ctxpane`, README/LICENSE, and key docs, generates a SHA256 checksum, and publishes a GitHub Release.

```bash
git tag vX.Y.Z
git push origin vX.Y.Z
```

## Local pre-tag checks

1. Verify tests pass:
   ```bash
   cargo test -q
   ```
2. Build release binary:
   ```bash
   cargo build --release
   ```
3. Smoke-check CLI:
   ```bash
   ./target/release/ctxpane --help
   ./target/release/ctxpane status
   ```
4. Update version/changelog/docs as needed.

## Install from source

```bash
cargo install --path .
```

This installs `ctxpane` and `ctxpane` into `~/.cargo/bin/` by default.
