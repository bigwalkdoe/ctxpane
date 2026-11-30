pub mod gnome;
pub mod kde;
pub mod linux_kde;
pub mod linux_wayland;
pub mod linux_x11;
pub mod wlroots;
#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(target_os = "windows")]
pub mod windows;

use crate::model::{AdapterCapabilities, CapabilityState, ClipboardEvent};
use anyhow::Result;
use tokio::sync::mpsc;

#[derive(Debug, Clone)]
pub struct FocusEvent {
    pub app_id: String,
    pub app_name: String,
    pub window_title: String,
}

#[derive(Debug, Clone)]
pub enum AdapterEvent {
    Clipboard(ClipboardEvent),
    Focus(FocusEvent),
}

pub trait ContextAdapter: Send {
    fn name(&self) -> &'static str;
    fn capabilities(&self) -> AdapterCapabilities;
    fn start(&mut self, tx: mpsc::UnboundedSender<AdapterEvent>) -> Result<()>;
    fn stop(&mut self) -> Result<()>;
}

pub fn select_linux_backend(env: &[(&str, &str)]) -> String {
    let mut has_kde = false;
    let mut session_type = String::new();
    for (k, v) in env {
        match *k {
            "XDG_CURRENT_DESKTOP" => {
                let upper = v.to_uppercase();
                if upper.contains("KDE") || upper.contains("PLASMA") {
                    has_kde = true;
                }
            }
            "KDE_SESSION_VERSION" | "KDE_FULL_SESSION" | "PLASMA_SESSION" => has_kde = true,
            "XDG_SESSION_TYPE" => session_type = v.to_lowercase(),
            _ => {}
        }
    }
    if has_kde {
        return "kde-plasma".to_string();
    }
    if session_type == "wayland" {
        return "wayland-generic".to_string();
    }
    if session_type == "x11" {
        return "x11-generic".to_string();
    }
    "unknown".to_string()
}

pub fn default_linux_capabilities(backend: &str) -> AdapterCapabilities {
    match backend {
        "kde-plasma" => AdapterCapabilities {
            clipboard: CapabilityState::Unknown,
            focus: CapabilityState::Unknown,
            scratchpad: CapabilityState::Active,
            backend: backend.to_string(),
            notes: vec!["KDE adapter probe only; capture implemented in Task 7".to_string()],
        },
        "wayland-generic" => AdapterCapabilities {
            clipboard: CapabilityState::Unsupported,
            focus: CapabilityState::Unsupported,
            scratchpad: CapabilityState::Active,
            backend: backend.to_string(),
            notes: vec![
                "Generic Wayland capture is best-effort and may be unsupported".to_string(),
            ],
        },
        "x11-generic" => AdapterCapabilities {
            clipboard: CapabilityState::Unsupported,
            focus: CapabilityState::Unsupported,
            scratchpad: CapabilityState::Active,
            backend: backend.to_string(),
            notes: vec!["Generic X11 capture is best-effort".to_string()],
        },
        _ => AdapterCapabilities {
            backend: backend.to_string(),
            ..AdapterCapabilities::default()
        },
    }
}
