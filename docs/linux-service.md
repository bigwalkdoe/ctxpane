# Linux Service (systemd --user)

CtxPane can run as a systemd user service.

## Install

1. Build or install `ctxpane`:
   ```bash
   cargo install --path .
   ```
2. Copy the user unit:
   ```bash
   mkdir -p ~/.config/systemd/user
   cp contrib/systemd/user/ctxpane.service ~/.config/systemd/user/
   ```
3. If `ctxpane` is not at `~/.cargo/bin/ctxpane`, edit `ExecStart=` in the copied unit.
4. Enable and start:
   ```bash
   systemctl --user daemon-reload
   systemctl --user enable --now ctxpane.service
   ```

## Verify

```bash
systemctl --user status ctxpane.service
ctxpane status
```

## Logs

```bash
journalctl --user -u ctxpane.service -f
```

## Security notes

- CtxPane is local-only and uses a user-owned Unix domain socket (`0600`) under `$XDG_RUNTIME_DIR`.
- The service runs as your user; do not install it as a system-wide root service.
- The template includes compatible hardening (`NoNewPrivileges=yes`, `PrivateTmp=yes`, `UMask=0077`). `UMask=0077` hardens files created by the service.
- Avoid overly strict sandbox directives that block `~/.config/ctxpane` or `~/.local/share/ctxpane`. Review and adjust directives if your environment uses non-standard XDG paths.
