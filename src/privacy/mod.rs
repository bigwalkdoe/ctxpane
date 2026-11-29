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
