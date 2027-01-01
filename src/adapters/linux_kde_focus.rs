//! KDE-native active-window capture via `kdotool`.
//!
//! KWin exposes the active window to `kdotool` (it drives the same KWin
//! scripting API the `qdbus-qt6 ... queryWindowInfo` fallback parses). This
//! module prefers kdotool and is a pure helper layer: the daemon calls it
//! first and falls back to the existing qdbus parse when it returns `None`.

use crate::adapters::FocusEvent;
use std::process::Command;

/// True when `kdotool` is installed and runnable.
pub fn kdotool_available() -> bool {
    Command::new("kdotool")
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Parse the window id printed by `kdotool getactivewindow`.
///
/// kdotool prints a brace-wrapped UUID. Returns `None` for empty or
/// non-UUID output so callers can fall back instead of guessing.
pub fn parse_window_id(stdout: &str) -> Option<String> {
    let trimmed = stdout.trim();
    let inner = trimmed.strip_prefix('{')?.strip_suffix('}')?;
    let bytes = inner.as_bytes();
    if bytes.len() != 36 {
        return None;
    }
    let hyphens = [8usize, 13, 18, 23];
    if !hyphens.iter().all(|&i| bytes[i] == b'-') {
        return None;
    }
    if bytes
        .iter()
        .enumerate()
        .all(|(i, &b)| hyphens.contains(&i) || b.is_ascii_hexdigit())
    {
        Some(inner.to_string())
    } else {
        None
    }
}

/// Build a focus event from kdotool's class/name queries for an active window.
///
/// The class name is used as both app id and app name (KWin has no separate
/// desktop-file id for every window); the window name is the titlebar text.
pub fn parse_active_window(id: &str, classname: &str, title: &str) -> Option<FocusEvent> {
    if parse_window_id(id).is_none() {
        return None;
    }
    let classname = classname.trim();
    let title = title.trim();
    if classname.is_empty() || title.is_empty() {
        return None;
    }
    Some(FocusEvent {
        app_id: classname.to_string(),
        app_name: classname.to_string(),
        window_title: title.to_string(),
    })
}

/// Select the active window, preferring kdotool's answer over the qdbus parse.
pub fn select_focus(kdotool: Option<FocusEvent>, qdbus: Option<FocusEvent>) -> Option<FocusEvent> {
    kdotool.or(qdbus)
}

/// Query the active window through kdotool. Returns `None` when kdotool is
/// missing or any query fails, so callers can fall back.
pub fn active_window_kdotool() -> Option<FocusEvent> {
    let out = Command::new("kdotool")
        .arg("getactivewindow")
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let id = parse_window_id(&String::from_utf8_lossy(&out.stdout))?;
    let class_out = Command::new("kdotool")
        .args(["getwindowclassname", &id])
        .output()
        .ok()?;
    if !class_out.status.success() {
        return None;
    }
    let classname = String::from_utf8_lossy(&class_out.stdout).trim().to_string();
    let title_out = Command::new("kdotool")
        .args(["getwindowname", &id])
        .output()
        .ok()?;
    if !title_out.status.success() {
        return None;
    }
    let title = String::from_utf8_lossy(&title_out.stdout).trim().to_string();
    parse_active_window(&id, &classname, &title)
}
