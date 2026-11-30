# CtxPane Design

## Intent and why

CtxPane (`ctxpane` / `ctxpane`) is a local-first background daemon that passively captures recent working context - clipboard history, active window/focus transitions, and temporary scratchpads - and exposes it to MCP-compatible AI clients (Claude Desktop, Cursor, OpenCode, local CLI agents) through standard MCP resources and tools.

The problem: agents working locally need context scattered across terminals, browsers, editors, and notes. Today users manually copy, switch windows, and paste. CtxPane removes that friction by making recent local context queryable without manual transfer.

## Goals

- **Zero-friction context:** expose recent clipboard items, window focus trail, and scratchpads via MCP Resources and Tools.
- **Small footprint:** event-driven OS hooks, target < 30 MB RAM and < 1% idle CPU.
- **Privacy by default:** 100% local data, ephemeral retention, app denylist, concealed-clipboard respect, secret/entropy redaction.
- **Cross-platform parity over time:** Linux (Wayland/X11), macOS, Windows via modular OS adapters. Milestone 1 targets Linux.

## Non-goals

- Full-screen OCR, keylogging, or continuous screenshot recording.
- Long-term personal knowledge management or cloud synchronization.
- Replacing system clipboard managers with rich UI launchers.

## Constraints

- **Local-only transport:** MCP stdio bridge spawned by host; daemon IPC over user-owned Unix domain socket (`$XDG_RUNTIME_DIR/ctxpane.sock`, mode `0600`).
- **Retention:** default 4 hours or 100 clipboard items, FIFO/TTL eviction; optional `--ephemeral` keeps SQLite in `:memory:` with zero disk writes.
- **Privacy:** never index denylisted apps, concealed clipboard types, or detected secrets (drop or mask per config).
- **Milestone 1 Linux priority:** KDE Plasma first; other Linux compositors/environments best-effort.
- **Stack (as specified):** Rust single static binary (`ctxpane` and `ctxpane` entrypoints), `rmcp` for MCP, `rusqlite` bundled with FTS5, `tokio` async IPC/runtime.

## Approaches

### 1. KDE-first adapters behind one interface (chosen)

- Define a common internal adapter interface for clipboard events, focus events, and scratchpad file watching.
- Implement a KDE Plasma Linux backend first. Use KDE/Plasma-native interfaces (KWin/DBus signals and Plasma clipboard/focus facilities) where stable and observable on KDE Plasma Wayland; use targeted fallbacks only where needed.
- Implement generic Wayland and X11 backends behind the same interface as best-effort. Generic Wayland may use data-control/foreign-toplevel style protocols where the compositor exposes them; X11 may use standard clipboard/focus hooks.
- **Tradeoff:** more adapter structure up front. **Payoff:** Milestone 1 has a clear KDE contract; best-effort backends do not compromise KDE behavior.

### 2. Generic Linux backend first, validate on KDE (rejected)

- Build around generic Wayland protocols plus X11 hooks, then validate on KDE.
- **Tradeoff:** fewer initial adapters. **Cost:** KDE may not expose the same Wayland protocols/capabilities as wlroots compositors; Milestone 1 risks being fragile on the prioritized desktop.

## Architecture

```text
+-------------------------------------------------------------------+
|                        OS Event Layer                             |
|  [Clipboard Listener]   [Window Focus Hook]   [Scratchpad Watcher]|
+-----------+---------------------+--------------------+------------+
            |                     |                    |
            v                     v                    v
+-------------------------------------------------------------------+
|                     Ingestion & Privacy Pipeline                  |
|  1. App Denylist Check (1Password, KeePassXC, Keychain, etc.)     |
|  2. Concealed clipboard type check                                |
|  3. Secret/Entropy Redaction (API keys, JWTs, CC, private keys)   |
|  4. Deduplication & Content Hashing (SHA-256)                     |
+---------------------------------+---------------------------------+
                                  |
                                  v
+-------------------------------------------------------------------+
|                  Ephemeral Context Store (SQLite WAL)             |
|  - Ring buffer / TTL eviction (default: 4 hours / 100 items)      |
|  - FTS5 full-text search index                                    |
|  - :memory: mode for --ephemeral                                  |
+---------------------------------+---------------------------------+
                                  |
                                  v
+-------------------------------------------------------------------+
|                       MCP Server Interface                        |
|  Transport: stdio (primary) / Unix Domain Socket                  |
|  - Resources (live context snapshots)                             |
|  - Tools (search, read, scratchpad mutation)                      |
+-------------------------------------------------------------------+
```

### Process / IPC shape

- **`ctxpane daemon`** starts the long-running indexing daemon. It owns OS listeners, privacy pipeline, SQLite store, retention/eviction, and the UDS IPC server.
- **`ctxpane mcp`** runs the stdio MCP server expected by MCP hosts. It is a thin bridge that connects to the daemon over `$XDG_RUNTIME_DIR/ctxpane.sock`, translates MCP resource/tool requests into daemon IPC requests, and returns MCP responses.
- **CLI commands** (`status`, `pad push`, `clear`) communicate with the daemon over the same UDS IPC. If the daemon is not running, commands return a clear error indicating the daemon must be started; they do not silently spawn a background daemon unless explicitly added later.
- **Rationale:** this matches the spec, keeps MCP host lifecycle simple (stdio process), and keeps the privileged/indexing state in one daemon process.

## Core components

### 4.1 Clipboard Indexer

- Listens for OS clipboard change notifications through the active OS adapter.
- Supported MIME types: `text/plain`, `text/markdown`, `text/html` (stripped/sanitized to clean text/markdown), `image/png`.
- **Image handling (Option A, approved):** store metadata + thumbnail hash; raw PNG bytes are held only in a short-lived in-memory cache (15-minute TTL), never persisted to SQLite. After TTL, only metadata/hash remain. In `:memory:` mode the same in-memory-only rule applies. MCP retrieval returns metadata always; `image_base64` is included only while bytes are still cached, with an explicit `bytes_available` flag. Search/recent surfaces never inline image bytes.
- Each entry records active app ID/name and window title at copy time when available.

Data model:

```json
{
  "id": "clip_01J9X8K2M4",
  "timestamp": "2026-11-29T02:30:15Z",
  "source_app": "com.mitchellh.ghostty",
  "window_title": "zsh — cargo test",
  "mime_type": "text/plain",
  "content": "error[E0382]: borrow of moved value: `ctx_store`",
  "char_count": 48,
  "sha256": "e3b0c44298fc1c149afbf4c8996fb924..."
}
```

For `image/png` items, `content` is replaced by image metadata fields (for example `byte_size`, optional `dimensions`, `thumbnail_hash`), and MCP `get_clipboard_item` includes `bytes_available` and `image_base64` only when the 15-minute cache still holds bytes.

### 4.2 Active Window Tracker

- Subscribes to focus change events from the OS adapter.
- Debounce: ignore focus events lasting < 1500 ms (`min_focus_duration_ms`).
- Record `focused_at`, `duration_sec` (computed when focus leaves or on query), `app_name`, `app_id`, `window_title`.
- Sanitize browser window titles: strip URL query parameters if titles contain URLs; do not store full sensitive URL query strings.

Data model:

```json
{
  "id": "win_01J9X8K9P1",
  "focused_at": "2026-11-29T02:31:02Z",
  "duration_sec": 42,
  "app_name": "Firefox",
  "app_id": "org.mozilla.firefox",
  "window_title": "Model Context Protocol Specification — Mozilla Firefox"
}
```

### 4.3 Ephemeral Scratchpads

- Watches `~/.local/share/ctxpane/scratchpads/*.md` via filesystem notifications (inotify/FSEvents/ReadDirectoryChangesW per platform).
- Exposes scratchpads through MCP resources/tools and CLI.
- `ctxpane pad push <name>` reads stdin and writes/replaces a named scratchpad file; daemon watcher indexes the update.
- Scratchpads auto-expire by `auto_expire_hours` (default 24). Expiry removes index entries and may optionally remove expired files; initial implementation removes index entries and leaves files unless configured otherwise - **builder call, document in code/config**.

### 4.4 Ingestion & Privacy Pipeline

Order of checks for clipboard/window events before storage:

1. **Denylist / incognito check:** drop events from excluded apps and private/incognito browser windows where detectable. Excluded apps are matched by app ID/name using configured values.
2. **Concealed clipboard check:** respect platform concealed markers (`x-kde-passwordManagerHint` on Linux, `org.nspasteboard.ConcealedType` on macOS, Windows clipboard concealed/monitoring protections where available).
3. **Secret/entropy redaction:** scan text for high-confidence secrets - AWS keys, GitHub PATs, private key headers, JWT-like tokens, credit card Luhn matches, and similar high-confidence patterns. When `redact_secrets = true`, `redaction_action` controls behavior: `mask` (default) replaces matches with `[REDACTED_SECRET]`; `drop` discards the item/event.
4. **Normalization/dedupe:** normalize text, compute SHA-256, suppress adjacent duplicates by content hash and source.

Pipeline is applied consistently to clipboard content, scratchpad indexing, and any text persisted to search indexes.

### 4.5 Ephemeral Context Store

- SQLite with WAL for on-disk ephemeral mode; `:memory:` for `--ephemeral`.
- Tables: `clipboard_items`, `window_events`, `scratchpads`, `scratchpad_content`/FTS tables as needed.
- FTS5 indexes searchable text: clipboard content, window titles/app names, scratchpad names/content.
- Retention enforcement:
  - clipboard: max `max_clipboard_items` and TTL `ttl_minutes`.
  - windows: max `max_trail_length` and TTL.
  - scratchpads: `auto_expire_hours`.
- Eviction runs on write and periodically via timer.

## OS adapter strategy (Milestone 1 detail)

Common Rust trait/interface (conceptual): emit normalized `ClipboardEvent`, `FocusEvent`, and scratchpad changes into the ingestion pipeline.

### Linux / KDE Plasma (primary)

- **Focus tracking:** prefer KDE Plasma / KWin-observable interfaces for active window/app/title changes. Candidate mechanisms include KWin scripting/DBus signals or Plasma window management APIs available in user session; implementation should pick the most reliable user-session mechanism for KDE Plasma Wayland and document required permissions/capabilities.
- **Clipboard:** prefer KDE/Wayland-compatible clipboard monitoring available on Plasma; support text and PNG where available. Respect concealed hints.
- **Fallback:** where KDE-native signals are unavailable, attempt generic Wayland/X11 hooks if the session exposes them.

### Linux / generic Wayland (best-effort)

- Clipboard via data-control/ext-data-control compatible mechanisms where available.
- Focus via foreign-toplevel protocols where compositor exposes them; otherwise report unsupported capability in `ctxpane status`.

### Linux / X11 (best-effort)

- Clipboard via X11 clipboard monitoring hooks.
- Focus via `_NET_ACTIVE_WINDOW`/EWMH properties and X event hooks.

Capability reporting: daemon exposes adapter capabilities in status/diagnostics so users can see which signals are active.

## MCP interface

### Resources

- `ctxpane://now` - synthesized JSON: current active window, previous 3 focused windows, latest clipboard entry, active scratchpad names.
- `ctxpane://clipboard/recent` - last 10 clipboard items. Text content truncated to 2000 chars; image items return metadata only (no inline bytes), with `bytes_available`. Includes full IDs.
- `ctxpane://windows/trail` - last 15 window focus transitions with timestamps and durations.
- `ctxpane://scratchpad/{name}` - full UTF-8 content of a specific scratchpad.

### Tools

- **`search_context`** - FTS search across clipboard/window/scratchpads.
  - `query` (string, required)
  - `source_type` (`all|clipboard|window|scratchpad`, default `all`)
  - `since_minutes` (int, default 120)
  - Returns ranked snippets with IDs, source type, timestamps.
- **`get_clipboard_item`** - full clipboard item by `id`. For text items, returns full untruncated content. For `image/png`, returns metadata always plus `bytes_available`; includes `image_base64` only when the 15-minute in-memory cache still has the bytes.
- **`write_scratchpad`** - create/append/replace scratchpad.
  - `name` (alphanumeric + hyphens), `content`, `mode` (`replace|append`, default `replace`).
- **`clear_context`** - purge `all|clipboard|windows|scratchpads`.

## CLI

- `ctxpane daemon` - start background indexing daemon.
- `ctxpane mcp` - run stdio MCP bridge connected to local daemon store.
- `ctxpane status` - print store stats, memory usage, adapter capabilities, current focused window, latest clipboard summary.
- `ctxpane pad push <name>` - read stdin, write/replace named scratchpad.
- `ctxpane clear [--clipboard|--windows|--scratchpads]` - purge selected scope.

`ctxpane` and `ctxpane` are entrypoints to the same binary.

## Configuration

Default path: `~/.config/ctxpane/config.toml`.

```toml
[storage]
mode = "ephemeral_sqlite" # "memory" | "ephemeral_sqlite"
ttl_minutes = 240
max_clipboard_items = 100
max_item_bytes = 524288 # 512 KB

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
directory = "~/.local/share/ctxpane/scratchpads"
auto_expire_hours = 24
```

Config behavior:
- Missing config file uses defaults.
- Invalid config fails startup with a clear error.
- `max_item_bytes` truncates/rejects oversized clipboard payloads before indexing; behavior is explicit in logs/status.

## Security and privacy guardrails

1. **App denylist:** drop events from password managers/private/incognito contexts where detectable.
2. **Concealed types:** honor OS concealed clipboard markers.
3. **Secret scanner:** high-confidence regex + Luhn/entropy-aware checks for keys/tokens/private key material; mask or drop based on config.
4. **TTL and memory-only mode:** FIFO/TTL eviction; `--ephemeral` uses in-memory SQLite only.
5. **Local-only transport:** stdio for MCP host; UDS IPC is user-owned `0600`, located under runtime dir.
6. **Least data:** no cloud sync, no telemetry, no remote endpoints.

## Testing strategy

- **Unit tests:** secret redaction patterns, Luhn/entropy checks, denylist matching, URL query stripping, dedupe/hash, TTL eviction, config parsing/defaults, scratchpad name validation.
- **Store tests:** SQLite FTS5 search ranking/filters, retention, memory mode, concurrent read/write behavior.
- **IPC/MCP tests:** UDS request/response contract, MCP resource/tool schema and behavior, truncation/full-item retrieval, clear/search filters.
- **Adapter tests:** Linux adapter capability detection; KDE adapter integration tests behind environment-gated test suites/mocks where real Plasma session is unavailable.
- **End-to-end smoke:** daemon + CLI + MCP bridge in a temp runtime dir, with fake adapter events.

## Milestones

### Milestone 1 - Core Daemon & CLI (Linux KDE-first)
- Rust workspace/binary skeleton (`ctxpane`, `ctxpane`).
- Config loading, runtime dirs, logging.
- SQLite store (WAL + memory), FTS5, retention/eviction.
- Privacy pipeline: denylist, concealed markers where available, secret redaction, dedupe.
- Linux adapter interface.
- KDE Plasma clipboard + focus adapters (primary), generic Wayland/X11 best-effort stubs/capability reporting.
- Scratchpad watcher + `ctxpane pad push`.
- CLI: `daemon`, `status`, `clear`, `pad push`.

### Milestone 2 - MCP Bridge
- `ctxpane mcp` stdio server over UDS.
- Resources: `ctxpane://now`, `ctxpane://clipboard/recent`, `ctxpane://windows/trail`, `ctxpane://scratchpad/{name}`.
- Tools: `search_context`, `get_clipboard_item`, `write_scratchpad`, `clear_context`.
- MCP integration tests and example host config snippets.

### Milestone 3 - Cross-platform & polish
- macOS adapters (NSPasteboard + Accessibility/focus APIs).
- Windows adapters (clipboard format listener + focus hooks).
- Service templates: systemd --user, launchd.
- Packaging/release polish, docs, hardening.

## Risks and open implementation calls

- **KDE Wayland focus/clipboard observability:** KDE Plasma APIs differ by version/session; Milestone 1 should target current Plasma Wayland session and document supported versions. Builder must verify the most reliable user-session mechanism during implementation.
- **Incognito detection:** best-effort; may depend on browser/window metadata. Denylist remains the reliable control.
- **Image raw-byte cache (resolved):** Option A approved - metadata always available over MCP; raw bytes only from in-memory 15-min cache with `bytes_available`/`image_base64`; never persisted to disk.
- **Daemon auto-start:** not in initial scope; CLI/MCP bridge return actionable errors when daemon is absent.
- **Scratchpad file deletion on expiry:** index expiry is required; physical file deletion should be configurable or clearly documented to avoid surprising data loss.

## Approval gate

This is a project-size design. No product code, scaffolding, dependency installation, or implementation skill should start until this design is approved.
