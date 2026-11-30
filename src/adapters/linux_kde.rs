use crate::adapters::{AdapterEvent, ContextAdapter, FocusEvent};
use crate::model::{AdapterCapabilities, CapabilityState, ClipboardEvent};
use anyhow::Result;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

#[derive(Debug, Clone)]
struct PendingFocus {
    app_id: String,
    window_title: String,
    at: Instant,
}

#[derive(Debug)]
pub struct FocusDebouncer {
    min_focus: Duration,
    pending: Option<PendingFocus>,
}

impl FocusDebouncer {
    pub fn new(min_focus_duration_ms: u64) -> Self {
        Self {
            min_focus: Duration::from_millis(min_focus_duration_ms),
            pending: None,
        }
    }

    /// Record a focus event. Returns the previous focus if it was held long enough.
    pub fn on_focus(
        &mut self,
        app_id: &str,
        window_title: &str,
        at: Instant,
    ) -> Option<FocusEvent> {
        let emit = self.pending.as_ref().and_then(|p| {
            if at.saturating_duration_since(p.at) >= self.min_focus {
                Some(FocusEvent {
                    app_id: p.app_id.clone(),
                    app_name: p.app_id.clone(),
                    window_title: p.window_title.clone(),
                })
            } else {
                None
            }
        });
        self.pending = Some(PendingFocus {
            app_id: app_id.to_string(),
            window_title: window_title.to_string(),
            at,
        });
        emit
    }

    pub fn flush(&mut self, now: Instant) -> Option<FocusEvent> {
        let p = self.pending.take()?;
        if now.saturating_duration_since(p.at) >= self.min_focus {
            let app_name = p.app_id.clone();
            Some(FocusEvent {
                app_id: p.app_id,
                app_name,
                window_title: p.window_title,
            })
        } else {
            None
        }
    }
}

#[derive(Debug, Default)]
pub struct KdeAdapter {
    running: bool,
}

impl KdeAdapter {
    pub fn new() -> Self {
        Self { running: false }
    }
}

pub fn probe_capabilities() -> Result<AdapterCapabilities> {
    let mut caps = crate::adapters::default_linux_capabilities("kde-plasma");
    let session = std::env::var("XDG_SESSION_TYPE").unwrap_or_default();
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let has_kde = desktop.to_uppercase().contains("KDE")
        || std::env::var("KDE_SESSION_VERSION").is_ok()
        || std::env::var("KDE_FULL_SESSION").is_ok();
    if !has_kde {
        caps.clipboard = CapabilityState::Unsupported;
        caps.focus = CapabilityState::Unsupported;
        caps.notes
            .push("Not in a KDE Plasma session; KDE capture inactive".to_string());
        return Ok(caps);
    }
    // Clipboard/focus capture depend on session interfaces; mark unknown until verified at runtime.
    caps.clipboard = if session == "wayland" || session == "x11" {
        CapabilityState::Unknown
    } else {
        CapabilityState::Unsupported
    };
    caps.focus = caps.clipboard.clone();
    if caps.clipboard == CapabilityState::Unknown {
        // Version-specific KWin focus observability: probe qdbus-qt6.
        let kwin_ok = std::process::Command::new("qdbus-qt6")
            .args(["org.kde.KWin", "/KWin", "queryWindowInfo"])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        if kwin_ok {
            caps.notes.push(
                "KDE capture available: KWin queryWindowInfo responds (version-specific probe OK)"
                    .to_string(),
            );
        } else {
            caps.focus = CapabilityState::Unsupported;
            caps.notes.push(
                "KDE focus unavailable: KWin queryWindowInfo not responding (version-specific)"
                    .to_string(),
            );
        }
    }
    Ok(caps)
}

/// Normalize raw clipboard text into a ClipboardEvent. Concealed markers are best-effort;
/// KDE/Wayland interfaces may expose hints - callers pass `concealed` when detectable.
pub fn normalize_clipboard_text(
    source_app: &str,
    window_title: &str,
    content: String,
    concealed: bool,
) -> ClipboardEvent {
    ClipboardEvent {
        source_app: source_app.to_string(),
        window_title: window_title.to_string(),
        mime_type: "text/plain".to_string(),
        content: Some(content),
        concealed,
        incognito: crate::privacy::detect_incognito(source_app, window_title),
    }
}

impl ContextAdapter for KdeAdapter {
    fn name(&self) -> &'static str {
        "kde-plasma"
    }

    fn capabilities(&self) -> AdapterCapabilities {
        probe_capabilities().unwrap_or_default()
    }

    fn start(&mut self, _tx: mpsc::UnboundedSender<AdapterEvent>) -> Result<()> {
        self.running = true;
        // Real KDE capture is session-dependent. Task 7 provides debouncer/normalization and
        // capability reporting; runtime capture loops should attach to KDE DBus/KWin interfaces
        // when available. We intentionally do not crash when interfaces are absent.
        Ok(())
    }

    fn stop(&mut self) -> Result<()> {
        self.running = false;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{FocusDebouncer, normalize_clipboard_text};
    use std::time::{Duration, Instant};

    #[test]
    fn focus_debounce_ignores_short_lived_window() {
        let mut t = FocusDebouncer::new(1500);
        let t0 = Instant::now();
        assert!(t.on_focus("A", "a", t0).is_none());
        assert!(
            t.on_focus("B", "b", t0 + Duration::from_millis(500))
                .is_none()
        );
    }

    #[test]
    fn focus_debounce_emits_held_window() {
        let mut t = FocusDebouncer::new(1500);
        let t0 = Instant::now();
        assert!(t.on_focus("A", "a", t0).is_none());
        let emitted = t.on_focus("B", "b", t0 + Duration::from_millis(1600));
        let ev = emitted.expect("should emit held focus");
        assert_eq!(ev.app_id, "A");
        assert_eq!(ev.window_title, "a");
    }

    #[test]
    fn normalize_clipboard_marks_concealed() {
        let ev = normalize_clipboard_text("app", "title", "secret".to_string(), true);
        assert!(ev.concealed);
        assert_eq!(ev.content.as_deref(), Some("secret"));
    }
}
