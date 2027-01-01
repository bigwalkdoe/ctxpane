use crate::adapters::{AdapterEvent, ContextAdapter};
use crate::model::{AdapterCapabilities, CapabilityState};
use anyhow::Result;
use std::process::Command;

#[derive(Debug, Default)]
pub struct WaylandAdapter {
    running: bool,
}

impl WaylandAdapter {
    pub fn new() -> Self {
        Self { running: false }
    }
}

/// Probe capabilities for a generic (non-KDE, non-wlroots) Wayland session.
///
/// Clipboard capture works via `wl-paste` polling on any Wayland compositor.
/// Focus capture is not available on generic Wayland/Mutter because the
/// `zwlr_foreign_toplevel_manager_v1` protocol is not implemented by Mutter
/// and there is no standard CLI for querying the focused window.
pub fn probe_capabilities() -> Result<AdapterCapabilities> {
    let mut caps = crate::adapters::default_linux_capabilities("wayland-generic");
    // Clipboard works via wl-paste on any Wayland compositor.
    caps.clipboard = CapabilityState::Unknown;
    // Focus: attempt a GNOME-specific path via gdbus if available.
    if gnome_focus_available() {
        caps.focus = CapabilityState::Unknown;
        caps.notes
            .push("GNOME focus capture via gdbus (best-effort, extension-dependent)".to_string());
    } else {
        caps.focus = CapabilityState::Unsupported;
        caps.notes.push(
            "Generic Wayland focus capture unavailable: no foreign-toplevel or compositor CLI"
                .to_string(),
        );
    }
    Ok(caps)
}

/// Check if a GNOME-specific focus query path is available.
/// Mutter does not expose window focus over D-Bus by default, but some
/// extensions (e.g. GSConnect, custom extensions) may provide it.
fn gnome_focus_available() -> bool {
    // Check if gdbus can reach org.gnome.Shell.
    Command::new("gdbus")
        .args([
            "introspect",
            "--session",
            "--dest",
            "org.gnome.Shell",
            "--object-path",
            "/org/gnome/Shell",
        ])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Returns true if any MIME type line advertises the KDE password-manager
/// concealed hint (`x-kde-passwordManagerHint`). Used to drop concealed
/// clipboard content before indexing. Only the Wayland/KDE clipboard path
/// reads type lists; X11/macOS/Windows concealed detection is not covered here.
pub fn clipboard_types_include_concealed(types: &str) -> bool {
    types
        .lines()
        .any(|line| line.trim() == "x-kde-passwordManagerHint")
}

/// List the MIME types currently offered on the Wayland CLIPBOARD selection
/// via `wl-paste --list-types`, or `None` if wl-paste is unavailable/fails.
pub fn list_clipboard_types() -> Option<String> {
    let out = Command::new("wl-paste")
        .arg("--list-types")
        .output()
        .ok()?;
    if out.status.success() {
        Some(String::from_utf8_lossy(&out.stdout).to_string())
    } else {
        None
    }
}

/// List the MIME types currently offered on the Wayland PRIMARY selection
/// via `wl-paste --primary --list-types`, or `None` if unavailable/fails.
pub fn list_clipboard_types_primary() -> Option<String> {
    let out = Command::new("wl-paste")
        .args(["--primary", "--list-types"])
        .output()
        .ok()?;
    if out.status.success() {
        Some(String::from_utf8_lossy(&out.stdout).to_string())
    } else {
        None
    }
}

impl ContextAdapter for WaylandAdapter {
    fn name(&self) -> &'static str {
        "wayland-generic"
    }

    fn capabilities(&self) -> AdapterCapabilities {
        probe_capabilities().unwrap_or_default()
    }

    fn start(&mut self, _tx: tokio::sync::mpsc::UnboundedSender<AdapterEvent>) -> Result<()> {
        self.running = true;
        Ok(())
    }

    fn stop(&mut self) -> Result<()> {
        self.running = false;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wayland_probe_reports_clipboard_unknown() {
        let caps = probe_capabilities().unwrap();
        assert_eq!(caps.clipboard, CapabilityState::Unknown);
    }

    #[test]
    fn wayland_probe_does_not_panic() {
        let caps = probe_capabilities().unwrap();
        assert!(!caps.backend.is_empty());
    }
}
