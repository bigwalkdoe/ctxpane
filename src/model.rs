use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SourceType {
    All,
    Clipboard,
    Window,
    Scratchpad,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ClearScope {
    All,
    Clipboard,
    Windows,
    Scratchpads,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CapabilityState {
    Active,
    Unsupported,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AdapterCapabilities {
    pub clipboard: CapabilityState,
    pub focus: CapabilityState,
    pub scratchpad: CapabilityState,
    pub backend: String,
    pub notes: Vec<String>,
}

impl Default for AdapterCapabilities {
    fn default() -> Self {
        Self {
            clipboard: CapabilityState::Unknown,
            focus: CapabilityState::Unknown,
            scratchpad: CapabilityState::Unknown,
            backend: "unknown".to_string(),
            notes: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ClipboardItem {
    pub id: String,
    pub timestamp: DateTime<Utc>,
    pub source_app: String,
    pub window_title: String,
    pub mime_type: String,
    pub content: Option<String>,
    pub char_count: usize,
    pub sha256: String,
    pub byte_size: Option<usize>,
    pub dimensions: Option<String>,
    pub thumbnail_hash: Option<String>,
    pub content_type: Option<String>,
    pub session_id: Option<String>,
}

impl ClipboardItem {
    pub fn new_text(source_app: &str, window_title: &str, content: &str) -> Self {
        use sha2::{Digest, Sha256};
        let mut hasher = Sha256::new();
        hasher.update(content.as_bytes());
        let sha256 = format!("{:x}", hasher.finalize());
        Self {
            id: ulid::Ulid::new().to_string(),
            timestamp: Utc::now(),
            source_app: source_app.to_string(),
            window_title: window_title.to_string(),
            mime_type: "text/plain".to_string(),
            char_count: content.chars().count(),
            content: Some(content.to_string()),
            sha256,
            byte_size: None,
            dimensions: None,
            thumbnail_hash: None,
            content_type: Some(classify_content_type(content)),
            session_id: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WindowEvent {
    pub id: String,
    pub focused_at: DateTime<Utc>,
    pub duration_sec: i64,
    pub app_name: String,
    pub app_id: String,
    pub window_title: String,
    pub session_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Scratchpad {
    pub name: String,
    pub path: String,
    pub content: String,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SearchHit {
    pub source_type: SourceType,
    pub id: String,
    pub timestamp: DateTime<Utc>,
    pub snippet: String,
    pub source_app: Option<String>,
    pub window_title: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct StoreStats {
    pub clipboard_count: usize,
    pub window_count: usize,
    pub scratchpad_count: usize,
    pub memory_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ClipboardEvent {
    pub source_app: String,
    pub window_title: String,
    pub mime_type: String,
    pub content: Option<String>,
    pub concealed: bool,
    pub incognito: bool,
}

impl ClipboardEvent {
    pub fn text(source_app: &str, window_title: &str, content: &str) -> Self {
        Self {
            source_app: source_app.to_string(),
            window_title: window_title.to_string(),
            mime_type: "text/plain".to_string(),
            content: Some(content.to_string()),
            concealed: false,
            incognito: false,
        }
    }
}

pub fn classify_content_type(content: &str) -> String {
    let t = content.trim();
    if t.starts_with('{') || t.starts_with('[') {
        return "json_payload".to_string();
    }
    if t.starts_with("http://") || t.starts_with("https://") {
        return "url".to_string();
    }
    if t.contains("error[") || t.contains("Traceback") || t.contains("panic") {
        return "stack_trace".to_string();
    }
    if t.starts_with("diff --git") || t.contains("@@ ") {
        return "git_diff".to_string();
    }
    if t.starts_with("$ ") || t.contains("cargo ") || t.contains("npm ") {
        return "shell_command".to_string();
    }
    "prose".to_string()
}
