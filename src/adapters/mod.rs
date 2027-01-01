pub mod gnome;
pub mod kde;
pub mod linux_kde;
pub mod linux_kde_focus;
pub mod linux_wayland;
pub mod linux_x11;
#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(target_os = "windows")]
pub mod windows;
pub mod wlroots;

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

/// Select the appropriate backend for the current platform.
pub fn select_backend() -> String {
    #[cfg(target_os = "linux")]
    {
        let env = current_env_pairs();
        let env_refs: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, &v[..])).collect();
        return select_linux_backend(&env_refs);
    }
    #[cfg(target_os = "macos")]
    {
        return "macos".to_string();
    }
    #[cfg(target_os = "windows")]
    {
        return "windows".to_string();
    }
    #[allow(unreachable_code)]
    "unknown".to_string()
}

fn current_env_pairs() -> Vec<(&'static str, String)> {
    let mut pairs = Vec::new();
    for key in [
        "XDG_CURRENT_DESKTOP",
        "KDE_SESSION_VERSION",
        "KDE_FULL_SESSION",
        "PLASMA_SESSION",
        "XDG_SESSION_TYPE",
    ] {
        if let Ok(val) = std::env::var(key) {
            pairs.push((key, val));
        }
    }
    pairs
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
    // Detect wlroots-based compositors (Sway, Hyprland, Niri, River, ...).
    let desktop_upper = env
        .iter()
        .find(|(k, _)| *k == "XDG_CURRENT_DESKTOP")
        .map(|(_, v)| v.to_uppercase())
        .unwrap_or_default();
    let is_wlroots = desktop_upper.contains("SWAY")
        || desktop_upper.contains("HYPRLAND")
        || desktop_upper.contains("NIRI")
        || desktop_upper.contains("RIVER")
        || desktop_upper.contains("DWL")
        || std::process::Command::new("swaymsg")
            .arg("--version")
            .output()
            .is_ok()
        || std::process::Command::new("hyprctl")
            .arg("version")
            .output()
            .is_ok()
        || std::process::Command::new("niri")
            .arg("--version")
            .output()
            .is_ok();
    if is_wlroots && session_type == "wayland" {
        return "wlroots".to_string();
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
        "wlroots" => AdapterCapabilities {
            clipboard: CapabilityState::Unknown,
            focus: CapabilityState::Unknown,
            scratchpad: CapabilityState::Active,
            backend: backend.to_string(),
            notes: vec![
                "wlroots capture: clipboard via wl-paste, focus via compositor CLI".to_string(),
            ],
        },
        "wayland-generic" => AdapterCapabilities {
            clipboard: CapabilityState::Unknown,
            focus: CapabilityState::Unsupported,
            scratchpad: CapabilityState::Active,
            backend: backend.to_string(),
            notes: vec![
                "Generic Wayland: clipboard via wl-paste; focus unavailable (no foreign-toplevel on Mutter)".to_string(),
            ],
        },
        "x11-generic" => AdapterCapabilities {
            clipboard: CapabilityState::Unknown,
            focus: CapabilityState::Unknown,
            scratchpad: CapabilityState::Active,
            backend: backend.to_string(),
            notes: vec!["X11 capture: clipboard via xclip, focus via xprop".to_string()],
        },
        _ => AdapterCapabilities {
            backend: backend.to_string(),
            ..AdapterCapabilities::default()
        },
    }
}
