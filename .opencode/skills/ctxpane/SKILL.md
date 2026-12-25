---
name: ctxpane
description: Peek at the user's recent local context - clipboard history, window focus trail and scratchpad notes - through the ctxpane daemon's MCP bridge (search_context, get_context_bundle, get_clipboard_item, write_scratchpad, clear_context) or its CLI. Use when the user says "what I just copied", "the window I was in", or you need their scratch notes, without asking them to paste anything.
---

# ctxpane

Local-first context daemon for MCP coding agents. Two ways in:

- **CLI** (any shell): `ctxpane <daemon|mcp|status|clear|pad>`
- **MCP** (`stdio` bridge): `ctxpane mcp` talks to the daemon over a Unix socket

## When to use it

- The user refers to something they just copied or a window they were in.
- You need their named scratchpad notes instead of a paste.
- You want to save a working note somewhere durable-ish: `write_scratchpad` / `ctxpane pad push`.

Don't use it to read files or logs - it only holds ephemeral captured context.

## Quick start

```bash
cargo install --path .      # from a checkout; installs the ctxpane binary
ctxpane daemon              # start the local daemon (or install the systemd/launchd unit)
ctxpane status              # store + capability status (needs the daemon)
echo "Investigate borrow checker error" | ctxpane pad push parser-notes
```

- The daemon must be running for `mcp`, `status` and `clear`; `pad push` writes the scratchpad file directly.
- `CTXPANE_SOCKET` - overrides the default `$XDG_RUNTIME_DIR/ctxpane.sock`.
- Config: `~/.config/ctxpane/config.toml` (TTL, retention, privacy filters, excluded apps, redaction).

## The optimal loop

1. **Check the daemon** - `ctxpane status`; if it fails, start `ctxpane daemon` or the user service first.
2. **Pull a bundle** - `get_context_bundle` gives current window, recent clipboard and scratchpad names in one cheap call.
3. **Search when the bundle is not enough** - `search_context` with `query` plus optional `source_type`, `since_minutes`, `content_type`.
4. **Fetch one item precisely** - `get_clipboard_item` by `id` (image bytes only when cached).
5. **Write notes back** - `write_scratchpad` with `name`, `content`, `mode` (`replace`/`append`) or `ctxpane pad push <name>`.

## Rules of thumb

- Context is ephemeral and capped by TTL and item limits; do not treat it as durable storage.
- For clipboard items only, concealed clipboard content and denylisted apps (password managers) are filtered before indexing - if one is missing, that is by design, not a bug. Window focus events are stored without those filters.
- Prefer `get_context_bundle` over several narrow calls; use `max_chars` to keep output small.
- Clearing is destructive: `clear_context` / `ctxpane clear` wipes the scope you pass in the store - confirm with the user first. Clearing removes indexed context; it does not delete the underlying scratchpad `.md` files (they can be reindexed on a later daemon start).

## Command map

| Goal | CLI | MCP tool / resource |
|---|---|---|
| Start the daemon | `ctxpane daemon` | - |
| Status | `ctxpane status` | - |
| Current snapshot | - | `ctxpane://now` |
| Recent clipboard | - | `ctxpane://clipboard/recent` / `get_clipboard_item` |
| Window trail | - | `ctxpane://windows/trail` |
| Search everything | - | `search_context` |
| Bundled snapshot | - | `get_context_bundle` |
| Read/write notes | `ctxpane pad push <name>` | `ctxpane://scratchpad/{name}` / `write_scratchpad` |
| Clear context | `ctxpane clear [--clipboard|--windows|--scratchpads]` | `clear_context` |

## Troubleshooting

- **Commands fail with a connection error** - the daemon is not running; start `ctxpane daemon` or the systemd/launchd user service.
- **Daemon will not start** - invalid `config.toml` fails startup with a clear error; fix or remove the file to fall back to defaults.
- **Nothing captured from an app (clipboard)** - the app is denylisted or the clipboard content was concealed; both are intentional privacy filters for clipboard ingestion.
- **A secret shows as `[REDACTED_SECRET]`** - redaction is on; adjust `[privacy]` in config only if the user asks.
- **Wrong socket** - set `CTXPANE_SOCKET` to the daemon's actual path.

## For other agents

- **Claude Desktop / generic**: `{"mcpServers": {"ctxpane": {"command": "ctxpane", "args": ["mcp"]}}}`.
- **Cursor / OpenCode-style**: a stdio server entry with command `ctxpane`, args `["mcp"]`.
- **Service setup**: `contrib/systemd/user/ctxpane.service` (Linux) or `contrib/launchd/io.ctxpane.daemon.plist` (macOS).
