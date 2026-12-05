# CtxPane MCP Host Configuration

CtxPane exposes a stdio MCP bridge via `ctxpane mcp`. The bridge connects to the local CtxPane daemon over `$XDG_RUNTIME_DIR/ctxpane.sock` (or `CTXPANE_SOCKET`).

## Prerequisites

- Start the daemon: `ctxpane daemon`
- Ensure `ctxpane` is on `PATH` for the MCP host process.

If the daemon is not running, `ctxpane mcp` exits with an actionable error telling you to start `ctxpane daemon`.

## MCP Resources

- `ctxpane://now` - current context snapshot (JSON)
- `ctxpane://clipboard/recent` - recent clipboard items (JSON)
- `ctxpane://windows/trail` - recent window focus trail (JSON)
- `ctxpane://scratchpad/{name}` - named scratchpad content

## MCP Tools

- `search_context(query, source_type?, since_minutes?, content_type?)` - full-text search across clipboard/window/scratchpad context. `source_type`: `all|clipboard|window|scratchpad`. `content_type`: `stack_trace|git_diff|url|shell_command|json_payload|prose`.
- `get_context_bundle(max_chars?)` - bundled snapshot of the current window, recent clipboard, and scratchpad names; `max_chars` truncates the output.
- `get_clipboard_item(id)` - fetch a clipboard item by ID. For image items, metadata is always returned; `bytes_available`/`image_base64` are only available when in-memory bytes are cached (reports unavailable when not cached).
- `write_scratchpad(name, content, mode?)` - create/replace a named scratchpad. `mode`: `replace|append`.
- `clear_context(scope?)` - clear context. `scope`: `all|clipboard|windows|scratchpads`.

## Example Host Configs

### Claude Desktop / generic stdio MCP config

```json
{
  "mcpServers": {
    "ctxpane": {
      "command": "ctxpane",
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
      "ctxpane": {
        "type": "stdio",
        "command": "ctxpane",
        "args": ["mcp"]
      }
    }
  }
}
```

Adjust the config shape to match your host's MCP schema; the important part is running `ctxpane mcp` as a stdio MCP server.
