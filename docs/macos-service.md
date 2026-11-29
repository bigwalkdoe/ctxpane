# macOS Service (launchd LaunchAgent)

ClipWake can run as a macOS LaunchAgent for the current user.

> This template is provided for Milestone 3 service coverage. Validate it on your macOS version before relying on it.

## Install

1. Build or install `cw`:
   ```bash
   cargo install --path .
   ```
2. Copy the LaunchAgent template:
   ```bash
   mkdir -p ~/Library/LaunchAgents ~/Library/Logs
   cp contrib/launchd/io.clipwake.daemon.plist ~/Library/LaunchAgents/io.clipwake.daemon.plist
   ```
3. Edit `ProgramArguments` in `~/Library/LaunchAgents/io.clipwake.daemon.plist` so the first string points to your `cw` binary (for example `/Users/you/.cargo/bin/cw`).
4. Load the agent:
   ```bash
   launchctl bootstrap gui/$(id -u) ~/Library/LaunchAgents/io.clipwake.daemon.plist
   launchctl enable gui/$(id -u)/io.clipwake.daemon
   launchctl kickstart -k gui/$(id -u)/io.clipwake.daemon
   ```

## Verify

```bash
launchctl print gui/$(id -u)/io.clipwake.daemon
cw status
```

## Logs

```bash
tail -f ~/Library/Logs/clipwake.log ~/Library/Logs/clipwake.err.log
```

## Security notes

- ClipWake is local-only and uses a user-owned Unix domain socket (`0600`) under the runtime directory.
- Run as a user LaunchAgent, not a system-wide launch daemon.
- Review log paths and binary path before loading the template. If you use a custom config/data location, ensure the user account has access.
