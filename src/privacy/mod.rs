pub mod dedupe;
pub mod denylist;
pub mod secrets;

use crate::config::{Config, RedactionAction};
use crate::model::ClipboardEvent;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrivacyDecision {
    Allow(String),
    Redact(String),
    Drop(String),
}

pub struct PrivacyPipeline {
    redact_secrets: bool,
    redaction_action: RedactionAction,
    ignore_incognito: bool,
    excluded_apps: Vec<String>,
}

/// Best-effort incognito/private-browsing detection from app ID and window title.
/// Returns true if the window title or app name strongly suggests a private
/// browsing session. This is heuristic and may miss some cases; the denylist
/// remains the reliable control.
pub fn detect_incognito(source_app: &str, window_title: &str) -> bool {
    let app = source_app.to_lowercase();
    let title = window_title.to_lowercase();
    // Chrome / Chromium / Edge / Brave: "Incognito" in title
    if title.contains("incognito") {
        return true;
    }
    // Firefox / LibreWolf: "Private Browsing" in title
    if title.contains("private browsing") {
        return true;
    }
    // Safari: "Private" browsing window title pattern
    if (app.contains("safari") || app.contains("webkit")) && title.contains("private") {
        return true;
    }
    // Edge InPrivate
    if title.contains("inprivate") {
        return true;
    }
    // Generic: window title contains "private" for known browsers
    let is_browser = app.contains("chrome")
        || app.contains("chromium")
        || app.contains("firefox")
        || app.contains("brave")
        || app.contains("edge")
        || app.contains("safari")
        || app.contains("opera")
        || app.contains("vivaldi");
    is_browser && (title.contains("private") || title.contains("incognito"))
}

impl PrivacyPipeline {
    pub fn new(cfg: &Config) -> Self {
        Self {
            redact_secrets: cfg.privacy.redact_secrets,
            redaction_action: cfg.privacy.redaction_action.clone(),
            ignore_incognito: cfg.privacy.ignore_incognito,
            excluded_apps: cfg.privacy.excluded_apps.clone(),
        }
    }

    pub fn evaluate_clipboard(&self, event: &ClipboardEvent) -> PrivacyDecision {
        if self.ignore_incognito && event.incognito {
            return PrivacyDecision::Drop("incognito".to_string());
        }
        if event.concealed {
            return PrivacyDecision::Drop("concealed".to_string());
        }
        if denylist::is_denied(&event.source_app, &event.window_title, &self.excluded_apps) {
            return PrivacyDecision::Drop("denylisted_app".to_string());
        }

        let Some(content) = event.content.as_deref() else {
            return PrivacyDecision::Drop("no_content".to_string());
        };

        if self.redact_secrets
            && let Some(redacted) = secrets::redact_secrets(content)
        {
            return match self.redaction_action {
                RedactionAction::Mask => PrivacyDecision::Redact(redacted),
                RedactionAction::Drop => PrivacyDecision::Drop("secret_detected".to_string()),
            };
        }

        PrivacyDecision::Allow(content.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_chrome_incognito() {
        assert!(detect_incognito(
            "google-chrome",
            "Secret - Google Chrome (Incognito)"
        ));
    }

    #[test]
    fn detects_firefox_private() {
        assert!(detect_incognito(
            "firefox",
            "Mozilla Firefox (Private Browsing)"
        ));
    }

    #[test]
    fn detects_edge_inprivate() {
        assert!(detect_incognito("msedge", "Bing - InPrivate"));
    }

    #[test]
    fn normal_window_not_incognito() {
        assert!(!detect_incognito("firefox", "GitHub - Mozilla Firefox"));
    }
}
