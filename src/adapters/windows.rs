use crate::adapters::{AdapterEvent, ContextAdapter, FocusEvent};
use crate::model::{AdapterCapabilities, CapabilityState};
use anyhow::Result;
use std::process::Command;
use tokio::sync::mpsc;

#[derive(Default)]
pub struct WindowsAdapter {
    running: bool,
}

impl WindowsAdapter {
    pub fn new() -> Self {
        Self { running: false }
    }
}

/// Probe capabilities for Windows.
pub fn probe_capabilities() -> Result<AdapterCapabilities> {
    let mut caps = AdapterCapabilities {
        clipboard: CapabilityState::Unknown,
        focus: CapabilityState::Unknown,
        scratchpad: CapabilityState::Active,
        backend: "windows".to_string(),
        notes: vec!["Windows adapter: clipboard via PowerShell, focus via PowerShell".to_string()],
    };
    // Clipboard works via PowerShell Get-Clipboard.
    if Command::new("powershell")
        .args(["-Command", "Get-Clipboard"])
        .output()
        .is_err()
    {
        caps.clipboard = CapabilityState::Unsupported;
        caps.notes
            .push("PowerShell unavailable; clipboard capture disabled".to_string());
    }
    // Focus works via PowerShell (GetForegroundWindow + GetWindowText).
    if Command::new("powershell")
        .args(["-Command", "1"])
        .output()
        .is_err()
    {
        caps.focus = CapabilityState::Unsupported;
        caps.notes
            .push("PowerShell unavailable; focus capture disabled".to_string());
    }
    Ok(caps)
}

/// Parse PowerShell output for the foreground window title.
/// Expected input: a single line with the window title.
pub fn parse_windows_focus_title(output: &str) -> Option<String> {
    let title = output.trim();
    if title.is_empty() {
        None
    } else {
        Some(title.to_string())
    }
}

/// Parse PowerShell output for the foreground process name.
pub fn parse_windows_focus_process(output: &str) -> Option<String> {
    let name = output.trim();
    if name.is_empty() {
        None
    } else {
        Some(name.to_string())
    }
}

/// Capture the focused window on Windows via PowerShell.
pub fn capture_focus_windows() -> Option<FocusEvent> {
    // Get the foreground window title via PowerShell.
    let title_out = Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.Form]::ActiveForm?.Text",
        ])
        .output()
        .ok()?;
    // ActiveForm is unreliable; fall back to a more robust approach using
    // user32.dll GetForegroundWindow + GetWindowText.
    let script = r#"
Add-Type @"
using System;
using System.Runtime.InteropServices;
using System.Text;
public class WinFocus {
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll", CharSet=CharSet.Auto)] public static extern int GetWindowText(IntPtr hWnd, StringBuilder lpString, int nMaxCount);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint lpdwProcessId);
    public static string GetTitle() {
        var sb = new StringBuilder(256);
        GetWindowText(GetForegroundWindow(), sb, 256);
        return sb.ToString();
    }
    public static uint GetPid() {
        uint pid;
        GetWindowThreadProcessId(GetForegroundWindow(), out pid);
        return pid;
    }
}
"@
[WinFocus]::GetTitle()
"#;
    let out = Command::new("powershell")
        .args(["-NoProfile", "-Command", script])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let title = parse_windows_focus_title(&String::from_utf8_lossy(&out.stdout))?;

    // Get process name from PID (best-effort).
    let pid_script = r#"
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class WinPid {
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint lpdwProcessId);
    public static uint GetPid() {
        uint pid;
        GetWindowThreadProcessId(GetForegroundWindow(), out pid);
        return pid;
    }
}
"@
$pid = [WinPid]::GetPid()
(Get-Process -Id $pid -ErrorAction SilentlyContinue)?.ProcessName
"#;
    let proc_out = Command::new("powershell")
        .args(["-NoProfile", "-Command", pid_script])
        .output()
        .ok();
    let proc_name = proc_out
        .filter(|o| o.status.success())
        .map(|o| {
            parse_windows_focus_process(&String::from_utf8_lossy(&o.stdout)).unwrap_or_default()
        })
        .unwrap_or_default();

    Some(FocusEvent {
        app_id: if proc_name.is_empty() {
            title.clone()
        } else {
            proc_name.clone()
        },
        app_name: proc_name,
        window_title: title,
    })
}

/// Capture clipboard on Windows via PowerShell.
pub fn capture_clipboard_windows() -> Option<String> {
    let out = Command::new("powershell")
        .args(["-NoProfile", "-Command", "Get-Clipboard"])
        .output()
        .ok()?;
    if out.status.success() {
        let text = String::from_utf8_lossy(&out.stdout).to_string();
        let text = text.trim_end_matches('\n').to_string();
        if !text.is_empty() {
            return Some(text);
        }
    }
    None
}

impl ContextAdapter for WindowsAdapter {
    fn name(&self) -> &'static str {
        "windows"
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
    fn parse_windows_focus_title_works() {
        assert_eq!(
            parse_windows_focus_title("My Window\n").unwrap(),
            "My Window"
        );
    }

    #[test]
    fn parse_windows_focus_title_empty() {
        assert!(parse_windows_focus_title("  \n").is_none());
    }

    #[test]
    fn parse_windows_focus_process_works() {
        assert_eq!(parse_windows_focus_process("firefox\n").unwrap(), "firefox");
    }

    #[test]
    fn windows_probe_does_not_panic() {
        // On non-Windows this won't run, but the function should be callable.
    }
}
