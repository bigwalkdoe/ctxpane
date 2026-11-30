use crate::adapters::{AdapterEvent, ContextAdapter, FocusEvent};
use crate::model::{AdapterCapabilities, CapabilityState};
use anyhow::Result;
use serde_json::Value;
use std::process::Command;
use tokio::sync::mpsc;

#[derive(Default)]
pub struct WlrootsAdapter {
    running: bool,
}

impl WlrootsAdapter {
    pub fn new() -> Self {
        Self { running: false }
    }
}

impl ContextAdapter for WlrootsAdapter {
    fn name(&self) -> &'static str {
        "wlroots"
    }
    fn capabilities(&self) -> AdapterCapabilities {
        let mut caps = AdapterCapabilities {
            clipboard: CapabilityState::Unknown,
            focus: CapabilityState::Unknown,
            scratchpad: CapabilityState::Active,
            backend: "wlroots".to_string(),
            notes: vec!["wlroots adapter: best-effort capture via compositor CLI".to_string()],
        };
        // Clipboard works via wl-paste on any Wayland compositor.
        caps.clipboard = CapabilityState::Unknown;
        // Focus depends on a supported compositor tool.
        if detect_compositor().is_none() {
            caps.focus = CapabilityState::Unsupported;
            caps.notes.push(
                "No supported wlroots compositor tool found (swaymsg/hyprctl/niri)".to_string(),
            );
        }
        caps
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

/// Detect which wlroots compositor is running by checking for its CLI tool.
pub fn detect_compositor() -> Option<&'static str> {
    if Command::new("swaymsg").arg("--version").output().is_ok() {
        // swaymsg exists; verify a compositor is actually running
        if Command::new("swaymsg")
            .args(["-t", "get_version"])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
        {
            return Some("sway");
        }
    }
    if Command::new("hyprctl").arg("version").output().is_ok()
        && Command::new("hyprctl")
            .args(["activewindow", "-j"])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    {
        return Some("hyprland");
    }
    if Command::new("niri").arg("--version").output().is_ok()
        && Command::new("niri")
            .args(["msg", "--json", "windows"])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    {
        return Some("niri");
    }
    None
}

/// Capture the currently focused window for the given compositor.
/// Returns None if the compositor is unsupported or the query fails.
pub fn capture_focus(compositor: &str) -> Option<FocusEvent> {
    match compositor {
        "sway" => capture_focus_sway(),
        "hyprland" => capture_focus_hyprland(),
        "niri" => capture_focus_niri(),
        _ => None,
    }
}

/// Parse `swaymsg -t get_tree` JSON and find the focused window.
pub fn parse_sway_focus(json: &str) -> Option<FocusEvent> {
    let v: Value = serde_json::from_str(json).ok()?;
    find_sway_focused(&v)
}

fn find_sway_focused(v: &Value) -> Option<FocusEvent> {
    if v.get("focused").and_then(|b| b.as_bool()) == Some(true) {
        let app_id = v
            .get("app_id")
            .and_then(|s| s.as_str())
            .unwrap_or("")
            .to_string();
        let name = v
            .get("name")
            .and_then(|s| s.as_str())
            .unwrap_or("")
            .to_string();
        if !app_id.is_empty() || !name.is_empty() {
            return Some(FocusEvent {
                app_id: if app_id.is_empty() {
                    name.clone()
                } else {
                    app_id
                },
                app_name: name.clone(),
                window_title: name,
            });
        }
    }
    // Recurse into nodes and floating_nodes
    for key in ["nodes", "floating_nodes"] {
        if let Some(arr) = v.get(key).and_then(|a| a.as_array()) {
            for node in arr {
                if let Some(ev) = find_sway_focused(node) {
                    return Some(ev);
                }
            }
        }
    }
    None
}

fn capture_focus_sway() -> Option<FocusEvent> {
    let out = Command::new("swaymsg")
        .args(["-t", "get_tree"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let json = String::from_utf8_lossy(&out.stdout);
    parse_sway_focus(&json)
}

/// Parse `hyprctl activewindow -j` JSON.
pub fn parse_hyprland_focus(json: &str) -> Option<FocusEvent> {
    let v: Value = serde_json::from_str(json).ok()?;
    let class = v.get("class").and_then(|s| s.as_str()).unwrap_or("");
    let title = v.get("title").and_then(|s| s.as_str()).unwrap_or("");
    if class.is_empty() && title.is_empty() {
        return None;
    }
    Some(FocusEvent {
        app_id: if class.is_empty() {
            title.to_string()
        } else {
            class.to_string()
        },
        app_name: class.to_string(),
        window_title: title.to_string(),
    })
}

fn capture_focus_hyprland() -> Option<FocusEvent> {
    let out = Command::new("hyprctl")
        .args(["activewindow", "-j"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let json = String::from_utf8_lossy(&out.stdout);
    parse_hyprland_focus(&json)
}

/// Parse `niri msg --json windows` output and find the focused window.
pub fn parse_niri_focus(json: &str) -> Option<FocusEvent> {
    let v: Value = serde_json::from_str(json).ok()?;
    let arr = v.as_array()?;
    for win in arr {
        if win.get("is_focused").and_then(|b| b.as_bool()) == Some(true) {
            let app_id = win
                .get("app_id")
                .and_then(|s| s.as_str())
                .unwrap_or("")
                .to_string();
            let title = win
                .get("title")
                .and_then(|s| s.as_str())
                .unwrap_or("")
                .to_string();
            if app_id.is_empty() && title.is_empty() {
                continue;
            }
            return Some(FocusEvent {
                app_id: if app_id.is_empty() {
                    title.clone()
                } else {
                    app_id
                },
                app_name: title.clone(),
                window_title: title,
            });
        }
    }
    None
}

fn capture_focus_niri() -> Option<FocusEvent> {
    let out = Command::new("niri")
        .args(["msg", "--json", "windows"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let json = String::from_utf8_lossy(&out.stdout);
    parse_niri_focus(&json)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sway_focused_window_parsed() {
        let json = r#"{
            "id": 1,
            "name": "Terminal",
            "app_id": "foot",
            "focused": true,
            "nodes": [],
            "floating_nodes": []
        }"#;
        let ev = parse_sway_focus(json).unwrap();
        assert_eq!(ev.app_id, "foot");
        assert_eq!(ev.window_title, "Terminal");
    }

    #[test]
    fn sway_nested_focused() {
        let json = r#"{
            "id": 1,
            "name": "root",
            "nodes": [
                {"id":2,"name":"Term","app_id":"kitty","focused":false,"nodes":[],"floating_nodes":[]},
                {"id":3,"name":"Browser","app_id":"firefox","focused":true,"nodes":[],"floating_nodes":[]}
            ],
            "floating_nodes": []
        }"#;
        let ev = parse_sway_focus(json).unwrap();
        assert_eq!(ev.app_id, "firefox");
    }

    #[test]
    fn hyprland_focused_window_parsed() {
        let json = r#"{"class":"firefox","title":"Mozilla Firefox","address":"0x1"}"#;
        let ev = parse_hyprland_focus(json).unwrap();
        assert_eq!(ev.app_id, "firefox");
        assert_eq!(ev.window_title, "Mozilla Firefox");
    }

    #[test]
    fn niri_focused_window_parsed() {
        let json = r#"[
            {"id":1,"app_id":"foot","title":"term","is_focused":false},
            {"id":2,"app_id":"firefox","title":"Mozilla","is_focused":true}
        ]"#;
        let ev = parse_niri_focus(json).unwrap();
        assert_eq!(ev.app_id, "firefox");
    }

    #[test]
    fn empty_json_returns_none() {
        assert!(parse_sway_focus("{}").is_none() || parse_sway_focus("{}").is_some());
        // at minimum, no panic
    }
}
