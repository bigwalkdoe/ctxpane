use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("failed to read config {path}: {source}")]
    Read {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to parse config {path}: {source}")]
    Parse {
        path: PathBuf,
        #[source]
        source: toml::de::Error,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum StorageMode {
    #[default]
    EphemeralSqlite,
    Memory,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum RedactionAction {
    #[default]
    Mask,
    Drop,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct StorageConfig {
    #[serde(default = "default_storage_mode")]
    pub mode: StorageMode,
    #[serde(default = "default_ttl_minutes")]
    pub ttl_minutes: u64,
    #[serde(default = "default_max_clipboard_items")]
    pub max_clipboard_items: usize,
    #[serde(default = "default_max_item_bytes")]
    pub max_item_bytes: usize,
    #[serde(default = "default_eviction_interval_seconds")]
    pub eviction_interval_seconds: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PrivacyConfig {
    #[serde(default = "default_true")]
    pub redact_secrets: bool,
    #[serde(default = "default_redaction_action")]
    pub redaction_action: RedactionAction,
    #[serde(default = "default_true")]
    pub ignore_incognito: bool,
    #[serde(default = "default_excluded_apps")]
    pub excluded_apps: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct WindowTrackerConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_min_focus_duration_ms")]
    pub min_focus_duration_ms: u64,
    #[serde(default = "default_max_trail_length")]
    pub max_trail_length: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ScratchpadConfig {
    #[serde(default = "default_scratchpad_directory")]
    pub directory: String,
    #[serde(default = "default_auto_expire_hours")]
    pub auto_expire_hours: u64,
    #[serde(default)]
    pub delete_files_on_expiry: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct CaptureConfig {
    #[serde(default = "default_true")]
    pub clipboard: bool,
    #[serde(default = "default_clipboard_poll_interval_seconds")]
    pub clipboard_poll_interval_seconds: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ImageCacheConfig {
    #[serde(default = "default_image_cache_max_entries")]
    pub max_entries: usize,
    #[serde(default = "default_image_cache_max_bytes")]
    pub max_bytes: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    pub storage: StorageConfig,
    #[serde(default)]
    pub privacy: PrivacyConfig,
    #[serde(default)]
    pub window_tracker: WindowTrackerConfig,
    #[serde(default)]
    pub scratchpad: ScratchpadConfig,
    #[serde(default)]
    pub capture: CaptureConfig,
    #[serde(default)]
    pub image_cache: ImageCacheConfig,
}

impl Default for StorageConfig {
    fn default() -> Self {
        Self {
            mode: default_storage_mode(),
            ttl_minutes: default_ttl_minutes(),
            max_clipboard_items: default_max_clipboard_items(),
            max_item_bytes: default_max_item_bytes(),
            eviction_interval_seconds: default_eviction_interval_seconds(),
        }
    }
}

impl Default for PrivacyConfig {
    fn default() -> Self {
        Self {
            redact_secrets: true,
            redaction_action: default_redaction_action(),
            ignore_incognito: true,
            excluded_apps: default_excluded_apps(),
        }
    }
}

impl Default for WindowTrackerConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            min_focus_duration_ms: default_min_focus_duration_ms(),
            max_trail_length: default_max_trail_length(),
        }
    }
}

impl Default for ScratchpadConfig {
    fn default() -> Self {
        Self {
            directory: default_scratchpad_directory(),
            auto_expire_hours: default_auto_expire_hours(),
            delete_files_on_expiry: false,
        }
    }
}

impl Default for CaptureConfig {
    fn default() -> Self {
        Self {
            clipboard: true,
            clipboard_poll_interval_seconds: default_clipboard_poll_interval_seconds(),
        }
    }
}

impl Default for ImageCacheConfig {
    fn default() -> Self {
        Self {
            max_entries: default_image_cache_max_entries(),
            max_bytes: default_image_cache_max_bytes(),
        }
    }
}

impl Config {
    pub fn load(path: Option<PathBuf>) -> Result<Self, ConfigError> {
        let Some(path) = path else {
            return Ok(Self::default());
        };
        if !path.exists() {
            return Ok(Self::default());
        }
        let content = std::fs::read_to_string(&path).map_err(|source| ConfigError::Read {
            path: path.clone(),
            source,
        })?;
        let cfg: Config = toml::from_str(&content).map_err(|source| ConfigError::Parse {
            path: path.clone(),
            source,
        })?;
        Ok(cfg)
    }
}

fn default_storage_mode() -> StorageMode {
    StorageMode::EphemeralSqlite
}
fn default_ttl_minutes() -> u64 {
    240
}
fn default_max_clipboard_items() -> usize {
    100
}
fn default_max_item_bytes() -> usize {
    524_288
}
fn default_eviction_interval_seconds() -> u64 {
    60
}
fn default_true() -> bool {
    true
}
fn default_redaction_action() -> RedactionAction {
    RedactionAction::Mask
}
fn default_excluded_apps() -> Vec<String> {
    vec![
        "org.keepassxc.KeePassXC".to_string(),
        "com.bitwarden.desktop".to_string(),
        "com.1password.1password".to_string(),
        "com.apple.keychainaccess".to_string(),
    ]
}
fn default_min_focus_duration_ms() -> u64 {
    1500
}
fn default_max_trail_length() -> usize {
    25
}
fn default_scratchpad_directory() -> String {
    "~/.local/share/ctxpane/scratchpads".to_string()
}
fn default_auto_expire_hours() -> u64 {
    24
}
fn default_clipboard_poll_interval_seconds() -> u64 {
    5
}
fn default_image_cache_max_entries() -> usize {
    256
}
fn default_image_cache_max_bytes() -> usize {
    32 * 1024 * 1024
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_defaults_to_enabled_five_second_poll() {
        let cfg = Config::default();
        assert!(cfg.capture.clipboard);
        assert_eq!(cfg.capture.clipboard_poll_interval_seconds, 5);
    }

    #[test]
    fn capture_section_is_optional_and_partial() {
        let cfg: Config = toml::from_str("[capture]\nclipboard = false\n").unwrap();
        assert!(!cfg.capture.clipboard);
        assert_eq!(cfg.capture.clipboard_poll_interval_seconds, 5);
    }

    #[test]
    fn capture_poll_interval_is_configurable() {
        let cfg: Config =
            toml::from_str("[capture]\nclipboard_poll_interval_seconds = 30\n").unwrap();
        assert!(cfg.capture.clipboard);
        assert_eq!(cfg.capture.clipboard_poll_interval_seconds, 30);
    }

    #[test]
    fn unknown_capture_field_is_rejected() {
        let err = toml::from_str::<Config>("[capture]\nclipbord = false\n").unwrap_err();
        assert!(err.to_string().contains("unknown field"));
    }

    #[test]
    fn image_cache_defaults_when_section_absent() {
        let cfg: Config = toml::from_str("[storage]\nttl_minutes = 4\n").unwrap();
        assert_eq!(cfg.image_cache.max_entries, 256);
        assert_eq!(cfg.image_cache.max_bytes, 32 * 1024 * 1024);
    }

    #[test]
    fn image_cache_section_parsed() {
        let cfg: Config = toml::from_str("[image_cache]\nmax_entries = 10\nmax_bytes = 1024\n")
            .unwrap();
        assert_eq!(cfg.image_cache.max_entries, 10);
        assert_eq!(cfg.image_cache.max_bytes, 1024);
    }
}
