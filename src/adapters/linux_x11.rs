use crate::adapters::{AdapterEvent, ContextAdapter, FocusEvent};
use crate::model::{AdapterCapabilities, CapabilityState};
use anyhow::Result;
use std::process::Command;

#[derive(Debug, Default)]
pub struct X11Adapter {
    running: bool,
}

impl X11Adapter {
    pub fn new() -> Self {
        Self { running: false }
    }
}

/// Probe capabilities for a generic X11 session.
pub fn probe_capabilities() -> Result<AdapterCapabilities> {
    let mut caps = crate::adapters::default_linux_capabilities("x11-generic");
    // Clipboard works via xclip/xsel on X11.
    if Command::new("xclip").arg("-version").output().is_ok()
        || Command::new("xsel").arg("--version").output().is_ok()
    {
        caps.clipboard = CapabilityState::Unknown;
    }
    // Focus works via xprop (available on virtually all X11 setups).
    if Command::new("xprop").arg("-version").output().is_ok() {
        caps.focus = CapabilityState::Unknown;
    }
    caps.notes.clear();
    caps.notes
        .push("X11 capture: clipboard via xclip, focus via xprop".to_string());
    Ok(caps)
}

/// Parse `xprop -root _NET_ACTIVE_WINDOW` output to extract the window ID.
pub fn parse_active_window_id(output: &str) -> Option<String> {
    // Format: _NET_ACTIVE_WINDOW(WINDOW): window id # 0x200003
    for line in output.lines() {
        if line.contains("_NET_ACTIVE_WINDOW") {
            // Extract the hex id after '#'
            if let Some(idx) = line.rfind('#') {
                let id = line[idx + 1..].trim();
                if !id.is_empty() {
                    return Some(id.to_string());
                }
            }
        }
    }
    None
}

/// Parse `xprop -id <id> WM_CLASS WM_NAME` output.
pub fn parse_x11_window_info(output: &str) -> Option<FocusEvent> {
    let mut wm_class = String::new();
    let mut wm_name = String::new();
    for line in output.lines() {
        if line.starts_with("WM_CLASS") {
            // WM_CLASS(STRING) = "instance", "Class"
            if let Some(eq) = line.find('=') {
                let val = &line[eq + 1..];
                // Take the last quoted string (the class name)
                let quotes: Vec<&str> = val.split('"').collect();
                // quotes = ["", "instance", ", ", "Class", ""]
                if quotes.len() >= 4 {
                    wm_class = quotes[quotes.len() - 2].to_string();
                } else if quotes.len() >= 2 {
                    wm_class = quotes[1].to_string();
                }
            }
        }
        if line.starts_with("WM_NAME")
            && let Some(eq) = line.find('=')
        {
            let val = &line[eq + 1..].trim();
            // WM_NAME(STRING) = "title"
            if val.starts_with('"') && val.ends_with('"') && val.len() >= 2 {
                wm_name = val[1..val.len() - 1].to_string();
            }
        }
    }
    if wm_class.is_empty() && wm_name.is_empty() {
        return None;
    }
    Some(FocusEvent {
        app_id: if wm_class.is_empty() {
            wm_name.clone()
        } else {
            wm_class.clone()
        },
        app_name: wm_class,
        window_title: wm_name,
    })
}

/// Capture the focused window on X11 via xprop.
pub fn capture_focus_x11() -> Option<FocusEvent> {
    let out = Command::new("xprop")
        .args(["-root", "_NET_ACTIVE_WINDOW"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let id = parse_active_window_id(&String::from_utf8_lossy(&out.stdout))?;
    let out2 = Command::new("xprop")
        .args(["-id", &id, "WM_CLASS", "WM_NAME"])
        .output()
        .ok()?;
    if !out2.status.success() {
        return None;
    }
    parse_x11_window_info(&String::from_utf8_lossy(&out2.stdout))
}

/// Capture clipboard on X11 via xclip.
pub fn capture_clipboard_x11() -> Option<String> {
    let out = Command::new("xclip")
        .args(["-o", "-selection", "clipboard"])
        .output()
        .ok()?;
    if out.status.success() {
        let text = String::from_utf8_lossy(&out.stdout).to_string();
        if !text.is_empty() {
            return Some(text);
        }
    }
    // Fallback to xsel
    let out = Command::new("xsel")
        .args(["--clipboard", "--output"])
        .output()
        .ok()?;
    if out.status.success() {
        let text = String::from_utf8_lossy(&out.stdout).to_string();
        if !text.is_empty() {
            return Some(text);
        }
    }
    None
}

impl ContextAdapter for X11Adapter {
    fn name(&self) -> &'static str {
        "x11-generic"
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
    fn parse_active_window_id_works() {
        let out = "_NET_ACTIVE_WINDOW(WINDOW): window id # 0x200003\n";
        assert_eq!(parse_active_window_id(out).unwrap(), "0x200003");
    }

    #[test]
    fn parse_active_window_id_none() {
        assert!(parse_active_window_id("garbage").is_none());
    }

    #[test]
    fn parse_x11_window_info_works() {
        let out =
            "WM_CLASS(STRING) = \"firefox\", \"Firefox\"\nWM_NAME(STRING) = \"Mozilla Firefox\"\n";
        let ev = parse_x11_window_info(out).unwrap();
        assert_eq!(ev.app_id, "Firefox");
        assert_eq!(ev.window_title, "Mozilla Firefox");
    }

    #[test]
    fn parse_x11_window_info_name_only() {
        let out = "WM_NAME(STRING) = \"Terminal\"\n";
        let ev = parse_x11_window_info(out).unwrap();
        assert_eq!(ev.window_title, "Terminal");
    }

    #[test]
    fn parse_x11_window_info_empty() {
        assert!(parse_x11_window_info("").is_none());
    }

    #[test]
    fn x11_probe_does_not_panic() {
        let caps = probe_capabilities().unwrap();
        assert!(!caps.backend.is_empty());
    }
}
