use crate::adapters::{AdapterEvent, ContextAdapter, FocusEvent};
use crate::model::{AdapterCapabilities, CapabilityState};
use anyhow::Result;
use std::process::Command;
use tokio::sync::mpsc;

#[derive(Default)]
pub struct MacosAdapter {
    running: bool,
}

impl MacosAdapter {
    pub fn new() -> Self {
        Self { running: false }
    }
}

/// Probe capabilities for macOS.
pub fn probe_capabilities() -> Result<AdapterCapabilities> {
    let mut caps = AdapterCapabilities {
        clipboard: CapabilityState::Unknown,
        focus: CapabilityState::Unknown,
        scratchpad: CapabilityState::Active,
        backend: "macos".to_string(),
        notes: vec!["macOS adapter: clipboard via pbpaste, focus via osascript".to_string()],
    };
    // Clipboard works via pbpaste on macOS.
    if Command::new("pbpaste").arg("--help").output().is_err()
        && Command::new("pbpaste").output().is_err()
    {
        caps.clipboard = CapabilityState::Unsupported;
        caps.notes
            .push("pbpaste unavailable; clipboard capture disabled".to_string());
    }
    // Focus works via osascript (AppleScript).
    if !Command::new("osascript")
        .arg("-e")
        .arg("1")
        .output()
        .is_ok()
    {
        caps.focus = CapabilityState::Unsupported;
        caps.notes
            .push("osascript unavailable; focus capture disabled".to_string());
    }
    Ok(caps)
}

/// Parse `osascript` output for the frontmost application name.
/// Expected input: a single line with the app name, e.g. "Safari"
pub fn parse_macos_focus_app(output: &str) -> Option<String> {
    let name = output.trim();
    if name.is_empty() {
        None
    } else {
        Some(name.to_string())
    }
}

/// Parse `osascript` output for the frontmost window title.
pub fn parse_macos_focus_title(output: &str) -> Option<String> {
    let title = output.trim();
    if title.is_empty() {
        None
    } else {
        Some(title.to_string())
    }
}

/// Capture the focused window on macOS via osascript (AppleScript).
pub fn capture_focus_macos() -> Option<FocusEvent> {
    // Get frontmost application name.
    let app_out = Command::new("osascript")
        .args(["-e", "tell application \"System Events\" to get name of first application process whose frontmost is true"])
        .output()
        .ok()?;
    if !app_out.status.success() {
        return None;
    }
    let app_name = parse_macos_focus_app(&String::from_utf8_lossy(&app_out.stdout))?;

    // Get frontmost window title (best-effort; may fail for some apps).
    let title_out = Command::new("osascript")
        .args(["-e", "tell application \"System Events\" to get name of front window of (first application process whose frontmost is true)"])
        .output()
        .ok();
    let title = title_out
        .filter(|o| o.status.success())
        .map(|o| parse_macos_focus_title(&String::from_utf8_lossy(&o.stdout)).unwrap_or_default())
        .unwrap_or_default();

    Some(FocusEvent {
        app_id: app_name.clone(),
        app_name,
        window_title: title,
    })
}

/// Capture clipboard on macOS via pbpaste.
pub fn capture_clipboard_macos() -> Option<String> {
    let out = Command::new("pbpaste").output().ok()?;
    if out.status.success() {
        let text = String::from_utf8_lossy(&out.stdout).to_string();
        if !text.is_empty() {
            return Some(text);
        }
    }
    None
}

impl ContextAdapter for MacosAdapter {
    fn name(&self) -> &'static str {
        "macos"
    }

    fn capabilities(&self) -> AdapterCapabilities {
        probe_capabilities().unwrap_or_default()
    }

    fn start(&mut self, _tx: mpsc::UnboundedSender<AdapterEvent>) -> Result<()> {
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
    fn parse_macos_focus_app_works() {
        assert_eq!(parse_macos_focus_app("Safari\n").unwrap(), "Safari");
    }

    #[test]
    fn parse_macos_focus_app_empty() {
        assert!(parse_macos_focus_app("  \n").is_none());
    }

    #[test]
    fn parse_macos_focus_title_works() {
        assert_eq!(parse_macos_focus_title("My Page\n").unwrap(), "My Page");
    }

    #[test]
    fn macos_probe_does_not_panic() {
        let caps = probe_capabilities().unwrap();
        assert!(!caps.backend.is_empty());
    }
}
