<div align="center">

# `clipwake`

**Local-first context daemon for MCP coding agents**

[![CI](https://github.com/bigwalkdoe/clipwake/actions/workflows/ci.yml/badge.svg)](https://github.com/bigwalkdoe/clipwake/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Built With Rust](https://img.shields.io/badge/built_with-Rust-CE422B.svg)](https://rust-lang.org)
[![MCP Compatible](https://img.shields.io/badge/MCP-compatible-8A2BE2.svg)](https://modelcontextprotocol.io)
[![SQLite FTS5](https://img.shields.io/badge/store-SQLite_FTS5-003B57.svg)](https://sqlite.org)
[![Linux](https://img.shields.io/badge/platform-Linux-FCC624.svg)](docs/linux-service.md)

Stop copy-pasting terminal output, window titles, and scratch notes into your AI chat.<br/>
`clipwake` passively captures recent local context and exposes it to MCP clients over a local stdio bridge.

[Quickstart](#quickstart) • [MCP Setup](#mcp-setup) • [CLI](#cli) • [Configuration](#configuration) • [Privacy & Security](#privacy--security)

</div>

---

## Why `clipwake`?

AI coding agents work better when they can see what you just copied, which window you were in, and the scratch notes you left behind. `clipwake` keeps that context local, ephemeral, and queryable:

* **Clipboard history**: Captures clipboard text and image metadata with privacy filtering, dedupe, TTL, and size limits.
* **Window focus trail**: Tracks active app/window transitions with debounce, so agents can see recent working context.
* **Ephemeral scratchpads**: Watches `~/.local/share/clipwake/scratchpads/*.md` and exposes named notes through CLI and MCP.
* **MCP-native bridge**: `cw mcp` runs a stdio MCP server that talks to the local daemon over a user-owned Unix socket.
* **Privacy by default**: Local-only storage, denylisted apps, concealed clipboard handling, secret redaction/masking, and retention limits.
* **Linux-first, KDE Plasma primary**: Targets KDE Plasma, with best-effort generic Wayland/X11 capability reporting behind a common adapter interface.

> **Status:** Milestones 1 and 2 are implemented. Milestone 3 is in progress (Linux service template, macOS launchd template, CI/release/hardening done; macOS/Windows adapters pending).

---

## Quickstart

### Install from source

```bash
git clone https://github.com/bigwalkdoe/clipwake.git
cd clipwake
cargo install --path .
```

This installs both `cw` and `clipwake`.

### Start the daemon

```bash
cw daemon
```

### Check status

```bash
cw status
```

### Push a scratchpad note

```bash
echo "Investigate borrow checker error in parser" | cw pad push parser-notes
```

`cw status`, `cw clear`, and `cw mcp` require a running daemon. `cw pad push` writes the scratchpad file directly.

---

## MCP Setup

`cw mcp` is a stdio MCP bridge. It connects to the local ClipWake daemon over `$XDG_RUNTIME_DIR/clipwake.sock` (or `CLIPWAKE_SOCKET`).

### Claude Desktop / generic stdio MCP config

```json
{
  "mcpServers": {
    "clipwake": {
      "command": "cw",
      "args": ["mcp"]
    }
  }
}
```

### Cursor / OpenCode-style stdio config

```json
{
  "mcp": {
    "servers": {
      "clipwake": {
        "type": "stdio",
        "command": "cw",
        "args": ["mcp"]
      }
    }
  }
}
```

Adjust the config shape to your host's MCP schema; the important part is running `cw mcp` as a stdio server.

### MCP Resources

| Resource | Purpose |
| :--- | :--- |
| `clipwake://now` | Current context snapshot (JSON) |
| `clipwake://clipboard/recent` | Recent clipboard items (JSON) |
| `clipwake://windows/trail` | Recent window focus trail (JSON) |
| `clipwake://scratchpad/{name}` | Named scratchpad content |

### MCP Tools

| Tool | Purpose | Key arguments |
| :--- | :--- | :--- |
| `search_context` | Full-text search across clipboard, window, and scratchpad context | `query`, `source_type?`, `since_minutes?` |
| `get_clipboard_item` | Fetch a clipboard item by ID; image metadata always, bytes only when cached | `id` |
| `write_scratchpad` | Create or replace a named scratchpad | `name`, `content` |
| `clear_context` | Clear selected context scope | `scope?` (`all` \| `clipboard` \| `windows` \| `scratchpads`) |

See [`docs/mcp-host-config.md`](docs/mcp-host-config.md) for host configuration details.

---

## CLI

```bash
cw daemon                 # start local daemon
cw mcp                    # start stdio MCP bridge (requires daemon)
cw status                 # show store/capability status (requires daemon)
cw clear                  # clear all context (requires daemon)
cw clear --clipboard      # clear clipboard items
cw clear --windows        # clear window events
cw clear --scratchpads    # clear scratchpad index entries
cw pad push <name>        # write stdin to a scratchpad markdown file
```

Both `clipwake` and `cw` point to the same binary.

---

## Configuration

ClipWake loads `~/.config/clipwake/config.toml` by default. Missing config uses defaults; invalid config fails startup with a clear error.

```toml
[storage]
mode = "ephemeral_sqlite" # "ephemeral_sqlite" | "memory"
ttl_minutes = 240
max_clipboard_items = 100
max_item_bytes = 524288

[privacy]
redact_secrets = true
redaction_action = "mask" # "mask" | "drop"
ignore_incognito = true
excluded_apps = [
  "org.keepassxc.KeePassXC",
  "com.bitwarden.desktop",
  "com.1password.1password",
  "com.apple.keychainaccess"
]

[window_tracker]
enabled = true
min_focus_duration_ms = 1500
max_trail_length = 25

[scratchpad]
directory = "~/.local/share/clipwake/scratchpads"
auto_expire_hours = 24
```

### Runtime paths

| Path | Purpose |
| :--- | :--- |
| `~/.config/clipwake/config.toml` | Config file (platform config dir) |
| `$XDG_RUNTIME_DIR/clipwake.sock` | Daemon IPC socket (`CLIPWAKE_SOCKET` overrides) |
| `~/.local/share/clipwake/scratchpads/` | Scratchpad markdown files |
| `~/.local/share/clipwake/clipwake.db` | SQLite DB in ephemeral-sqlite mode (platform data dir) |

---

## Privacy & Security

* **Local-only:** No telemetry, no cloud sync, no remote endpoints.
* **User-owned IPC:** The MCP bridge talks to the daemon over a local Unix domain socket under the user runtime directory.
* **Denylist & concealed handling:** Excluded apps and concealed clipboard signals are filtered before indexing.
* **Secret redaction:** High-confidence secrets can be masked (`[REDACTED_SECRET]`) or dropped based on config.
* **Ephemeral retention:** TTL and item limits cap stored context; `mode = "memory"` keeps the store in-memory.
* **Image safety:** Image bytes are not persisted in SQLite; image retrieval follows in-memory cache/metadata rules.

See the design spec for the full threat model and guardrails: [`docs/superpowers/specs/2026-11-29-clipwake-design.md`](docs/superpowers/specs/2026-11-29-clipwake-design.md).

---

## Architecture

```text
                  ┌──────────────────────────────┐
                  │     MCP client / AI agent    │
                  └──────────────┬───────────────┘
                                 │ stdio JSON-RPC
                                 ▼
                  ┌──────────────────────────────┐
                  │        `cw mcp` bridge       │
                  └──────────────┬───────────────┘
                                 │ Unix domain socket
                                 ▼
┌────────────────────────────────────────────────────────────────┐
│                      `cw daemon` / ClipWake                    │
│  • Clipboard/focus adapters   • Privacy & redaction pipeline   │
│  • Scratchpad watcher         • SQLite/FTS5 or in-memory store │
└────────────────────────────────────────────────────────────────┘
```

---

## Service Templates

### Linux (systemd user service)

A systemd user unit template is provided at [`contrib/systemd/user/clipwake.service`](contrib/systemd/user/clipwake.service).

See [`docs/linux-service.md`](docs/linux-service.md) for installation and hardening notes.

### macOS (launchd LaunchAgent)

A launchd LaunchAgent template is provided at [`contrib/launchd/io.clipwake.daemon.plist`](contrib/launchd/io.clipwake.daemon.plist).

See [`docs/macos-service.md`](docs/macos-service.md) for installation and security notes.

> The macOS template is provided for Milestone 3 service coverage; validate it on your macOS version before relying on it.

---

## Development

```bash
cargo test -q
cargo fmt --check
cargo clippy --all-targets -- -D warnings
```

CI runs fmt, clippy, and tests on GitHub Actions. Tagged `v*` releases publish Linux x86_64 artifacts. See [`docs/releasing.md`](docs/releasing.md).

---

## Docs

- [Design spec](docs/superpowers/specs/2026-11-29-clipwake-design.md)
- [MCP host config](docs/mcp-host-config.md)
- [Linux service](docs/linux-service.md)
- [macOS service](docs/macos-service.md)
- [Releasing](docs/releasing.md)

## License

[MIT](LICENSE)
