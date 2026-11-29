# ClipWake

ClipWake (`clipwake` / `cw`) is a local-first Linux daemon that captures clipboard, window-focus, and scratchpad context for MCP clients.

Milestone 1 targets KDE Plasma on Linux, with a common adapter interface and best-effort generic Wayland/X11 capability reporting. Milestone 2 adds the MCP stdio bridge over the local daemon socket.

## Status

- KDE Plasma-first clipboard/focus adapters behind a common interface
- Generic Wayland/X11 best-effort stubs with capability reporting
- SQLite + FTS5 local store (ephemeral SQLite or in-memory mode)
- Privacy pipeline: denylist, secret redaction/mask/drop, size limits
- Scratchpad markdown files with watcher/indexing
- UDS IPC + CLI: `cw daemon`, `cw status`, `cw clear`, `cw pad push`
- MCP stdio bridge: `cw mcp` over `$XDG_RUNTIME_DIR/clipwake.sock` with tools/resources for clipboard, windows, and scratchpads

## Commands

```bash
cw daemon                 # start local daemon
cw status                 # show store/capability status (requires daemon)
cw clear --clipboard      # clear clipboard items (requires daemon)
cw clear --windows        # clear window events (requires daemon)
cw clear --scratchpads    # clear scratchpad index entries (requires daemon)
cw clear                  # clear all (requires daemon)
cw pad push <name>        # write stdin to scratchpad markdown file
cw mcp                    # start stdio MCP bridge (requires daemon)
```

When the daemon is not running, `status`/`clear`/`mcp` return an actionable error telling you to start `cw daemon`. `cw pad push` is file-based and can work without the daemon.

## Runtime paths

- Config: `~/.config/clipwake/config.toml` (or platform config dir)
- Socket: `$XDG_RUNTIME_DIR/clipwake.sock` (override with `CLIPWAKE_SOCKET`)
- Scratchpads: `~/.local/share/clipwake/scratchpads/` by default
- Data/DB: platform data dir, e.g. `~/.local/share/clipwake/clipwake.db`

## Configuration

ClipWake loads `~/.config/clipwake/config.toml` by default. Example defaults:

```toml
[storage]
mode = "ephemeral_sqlite" # or "memory"
ttl_minutes = 240
max_clipboard_items = 100
max_item_bytes = 524288

[capture]
min_focus_duration_ms = 1500
max_trail_length = 25

[scratchpad]
directory = "~/.local/share/clipwake/scratchpads"
auto_expire_hours = 24

[privacy]
denylist_apps = []
redaction_action = "mask" # or "drop"
```

## Privacy

- Local-only: no telemetry, no cloud sync.
- Denylist/concealed/secret redaction is on by default.
- Clipboard content can be masked or dropped based on privacy rules.
- Image bytes are not persisted in SQLite; image handling follows the Milestone 1 design (metadata/cache behavior as implemented).

## Install

```bash
cargo install --path .
```

See [`docs/releasing.md`](docs/releasing.md) for release checks.

## Development

```bash
cargo test -q
cargo run -- --help
```

CI runs `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test -q` on GitHub Actions. Tagged `v*` releases publish Linux x86_64 artifacts.

## MCP

See [`docs/mcp-host-config.md`](docs/mcp-host-config.md) for host configuration and tool/resource details.

## Linux Service

A systemd user unit template is provided at `contrib/systemd/user/clipwake.service`. See [`docs/linux-service.md`](docs/linux-service.md) for installation and hardening notes.

## macOS Service

A launchd LaunchAgent template is provided at `contrib/launchd/io.clipwake.daemon.plist`. See [`docs/macos-service.md`](docs/macos-service.md) for installation and security notes.

## Docs

- Design: `docs/superpowers/specs/2026-11-29-clipwake-design.md`
- MCP host config: `docs/mcp-host-config.md`
- Linux service: `docs/linux-service.md`
- macOS service: `docs/macos-service.md`
- Releasing: `docs/releasing.md`
- Milestone 1 plan: `docs/superpowers/plans/2026-11-29-clipwake-m1.md`
- Milestone 2 plan: `docs/superpowers/plans/2026-11-29-clipwake-m2.md`

## License

[MIT](LICENSE)
