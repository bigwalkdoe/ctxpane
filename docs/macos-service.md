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
- Run as a user LaunchAgent, not a system-wide launch daemon.
- Review log paths and binary path before loading the template. If you use a custom config/data location, ensure the user account has access.
