//! LicenseClient — the product-vendor-facing interface.
//!
//! Example:
//! ```ignore
//! use arcvanti_license_sdk::LicenseClient;
//!
//! let license = LicenseClient::new(config)
//!     .load()
//!     .await?;
//!
//! license.require_feature("advanced_reporting")?;
//! if license.get_entitlement("container_scanning")?.enabled {
//!     run_advanced_scan();
//! }
//! ```

use crate::cache::OfflineCache;
use crate::crypto::{load_public_key_from_pem, verify_signature};
use base64::Engine;
pub use crate::errors::{LicenseError, LicenseResult};
use crate::token::{
    decode_claims, get_limit, is_feature_entitled, offline_valid_until, validate_audience,
    validate_temporal,
};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::Arc;
use tokio::sync::RwLock;

#[cfg(test)]
use std::collections::HashMap;

// Re-export for convenience.
pub use crate::token::TokenClaims;

/// Configuration for the license client.
#[derive(Debug, Clone)]
pub struct LicenseClientConfig {
    /// Product id (e.g. "treecut", "spectre-docker"). Used as the token audience.
    pub product: String,
    /// Path to the public verification key PEM file.
    pub public_key_path: String,
    /// Embedded public key PEM (takes precedence over `public_key_path`).
    /// Useful for products that compile the public key in at build time.
    pub public_key_pem: Option<String>,
    /// Path to the offline cache directory.
    pub cache_dir: String,
    /// License key string (raw key from the customer). Optional; when set the
    /// client can refresh online.
    pub license_key: Option<String>,
    /// License server base URL (for online refresh/verify).
    pub license_server: Option<String>,
    /// Clock override (seconds since epoch), mostly for tests.
    pub now_fn: fn() -> i64,
}

impl Default for LicenseClientConfig {
    fn default() -> Self {
        fn now() -> i64 {
            std::time::SystemTime::now()
                .duration_since(std::time::SystemTime::UNIX_EPOCH)
                .unwrap()
                .as_secs() as i64
        }
        Self {
            product: String::new(),
            public_key_path: String::new(),
            public_key_pem: None,
            cache_dir: std::env::temp_dir().join("arcvanti-license-cache").to_string_lossy().into(),
            license_key: None,
            license_server: None,
            now_fn: now,
        }
    }
}

/// An entitlement returned by the SDK.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entitlement {
    pub enabled: bool,
    /// Optional numeric limit associated with the feature (e.g. max seats).
    pub limit: Option<i64>,
}

/// The loaded license state: verified claims plus cached token.
#[derive(Debug, Clone)]
pub struct License {
    pub claims: TokenClaims,
    pub token: String,
}

impl License {
    /// Require that a feature is entitled, failing closed if not.
    pub fn require_feature(&self, feature: &str) -> LicenseResult<()> {
        if !is_feature_entitled(&self.claims, feature) {
            return Err(LicenseError::FeatureNotEntitled(feature.to_string()));
        }
        Ok(())
    }

    /// Look up a feature entitlement.
    pub fn get_entitlement(&self, feature: &str) -> LicenseResult<Entitlement> {
        let enabled = is_feature_entitled(&self.claims, feature);
        let limit = get_limit(&self.claims, feature);
        Ok(Entitlement { enabled, limit })
    }

    /// Check whether the license is still within its offline-valid window.
    pub fn offline_valid_until(&self) -> Option<i64> {
        offline_valid_until(&self.claims)
    }
}

/// The license client: loads, verifies, caches, and refreshes license tokens.
pub struct LicenseClient {
    config: LicenseClientConfig,
    public_key: ed25519_dalek::VerifyingKey,
    cache: OfflineCache,
    state: Arc<RwLock<Option<License>>>,
}

impl LicenseClient {
    /// Create a new client from config, loading the public verification key.
    pub fn new(config: LicenseClientConfig) -> LicenseResult<Self> {
        let public_key = match &config.public_key_pem {
            Some(pem) => load_public_key_from_pem(pem)
                .map_err(|e| LicenseError::MalformedToken(e))?,
            None => {
                let pem = std::fs::read_to_string(&config.public_key_path).map_err(|e| {
                    LicenseError::MalformedToken(format!("cannot read public key: {e}"))
                })?;
                load_public_key_from_pem(&pem)
                    .map_err(|e| LicenseError::MalformedToken(e))?
            }
        };
        let cache = OfflineCache::open(Path::new(&config.cache_dir))?;
        Ok(Self {
            config,
            public_key,
            cache,
            state: Arc::new(RwLock::new(None)),
        })
    }

    /// Load a license: try the offline cache first, then the provided license
    /// key (online refresh if a server is configured). Returns the verified
    /// license or an error if nothing usable is available.
    pub async fn load(&self) -> LicenseResult<License> {
        let now = (self.config.now_fn)();

        // 1. Offline cache (fast path, works during server outages).
        if let Some(cached) = self.cache.get(&self.config.product, now)? {
            let verified = self.verify_token_sync(&cached, now)?;
            self.set_state(verified.clone());
            return Ok(verified);
        }

        // 2. Provided license key — verify online if a server is configured.
        if let Some(key) = &self.config.license_key {
            if let Some(server) = &self.config.license_server {
                let token = self.refresh_online(key, server, now).await?;
                self.cache.put(&self.config.product, &token, now)?;
                let verified = self.verify_token_sync(&token, now)?;
                self.set_state(verified.clone());
                return Ok(verified);
            }
            // No server configured: treat the raw key as a token if it looks
            // like one (contains two dots), otherwise fail.
            if key.contains('.') && key.split('.').count() == 3 {
                let verified = self.verify_token_sync(key, now)?;
                self.cache.put(&self.config.product, key, now)?;
                self.set_state(verified.clone());
                return Ok(verified);
            }
        }

        Err(LicenseError::NotConfigured)
    }

    /// Require a feature on the currently loaded license, refreshing if needed.
    pub async fn require_feature_async(&self, feature: &str) -> LicenseResult<()> {
        let license = self.ensure_loaded().await?;
        license.require_feature(feature)
    }

    /// Get an entitlement on the currently loaded license.
    pub async fn get_entitlement_async(&self, feature: &str) -> LicenseResult<Entitlement> {
        let license = self.ensure_loaded().await?;
        license.get_entitlement(feature)
    }

    /// Synchronously require a feature (for non-async product code). Uses the
    /// cached license if available; otherwise errors.
    pub fn require_feature_sync(&self, feature: &str) -> LicenseResult<()> {
        let state = self.state.try_read().map_err(|_| {
            LicenseError::ServiceUnavailable("license state locked".into())
        })?;
        let license = state.as_ref().ok_or(LicenseError::NotConfigured)?;
        license.require_feature(feature)
    }

    /// Ensure a license is loaded (cache or online), cloning the Arc.
    async fn ensure_loaded(&self) -> LicenseResult<License> {
        if let Some(state) = self.state.read().await.as_ref() {
            let now = (self.config.now_fn)();
            // Re-check offline boundary even for cached state.
            if let Some(valid_until) = state.offline_valid_until() {
                if now < valid_until {
                    return Ok(state.clone());
                }
            }
        }
        self.load().await
    }

    fn set_state(&self, license: License) {
        if let Ok(mut guard) = self.state.try_write() {
            *guard = Some(license);
        }
    }

    /// Verify a token string synchronously: signature + temporal + audience.
    fn verify_token_sync(&self, token: &str, now: i64) -> LicenseResult<License> {
        let (signing_input, claims) = decode_claims(token)?;
        validate_temporal(&claims, now)?;
        validate_audience(&claims, &self.config.product)?;

        let (_header_b64, _payload_b64, sig_b64) = crate::token::split_token(token)?;
        let signature = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .decode(format!("{sig_b64}="))
            .map_err(|e| LicenseError::MalformedToken(format!("bad signature encoding: {e}")))?;
        verify_signature(&self.public_key, &signing_input, &signature)
            .map_err(|_| LicenseError::InvalidSignature)?;

        Ok(License {
            claims,
            token: token.to_string(),
        })
    }

    /// Refresh a license token online against the license server.
    async fn refresh_online(
        &self,
        key: &str,
        server: &str,
        now: i64,
    ) -> LicenseResult<String> {
        let url = format!(
            "{}/license/validate",
            server.trim_end_matches('/')
        );
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(10))
            .build()
            .map_err(|e| LicenseError::ServiceUnavailable(e.to_string()))?;

        let body = serde_json::json!({ "key": key, "product": self.config.product });
        let resp = client
            .post(&url)
            .json(&body)
            .send()
            .await
            .map_err(|e| LicenseError::ServiceUnavailable(e.to_string()))?;

        if !resp.status().is_success() {
            return Err(LicenseError::ServiceUnavailable(format!(
                "HTTP {}",
                resp.status()
            )));
        }

        let json: serde_json::Value = resp
            .json()
            .await
            .map_err(|e| LicenseError::ServiceUnavailable(e.to_string()))?;

        // Expect either {"token": "..."} or {"license": {"token": "..."}}.
        let token = json
            .get("token")
            .and_then(|v| v.as_str())
            .or_else(|| json.get("license").and_then(|v| v.get("token")).and_then(|v| v.as_str()))
            .ok_or_else(|| LicenseError::ServiceUnavailable("no token in response".into()))?;

        // Validate it immediately before caching.
        let _ = self.verify_token_sync(token, now)?;
        Ok(token.to_string())
    }
}

/// Synchronous convenience constructor for blocking product code.
impl LicenseClient {
    /// Blocking variant of `load` for sync contexts (no online refresh).
    pub fn load_sync(&self) -> LicenseResult<License> {
        let now = (self.config.now_fn)();
        if let Some(cached) = self.cache.get(&self.config.product, now)? {
            let verified = self.verify_token_sync(&cached, now)?;
            self.set_state(verified.clone());
            return Ok(verified);
        }
        if let Some(key) = &self.config.license_key {
            if key.contains('.') && key.split('.').count() == 3 {
                let verified = self.verify_token_sync(key, now)?;
                self.cache.put(&self.config.product, key, now)?;
                self.set_state(verified.clone());
                return Ok(verified);
            }
        }
        Err(LicenseError::NotConfigured)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::SystemTime;

    fn now_i64() -> i64 {
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64
    }

    #[test]
    fn entitlement_enabled_when_feature_present() {
        let claims = TokenClaims {
            iss: "x".into(),
            aud: "treecut".into(),
            sub: "z".into(),
            jti: "j".into(),
            sku: "s".into(),
            tier: "t".into(),
            features: vec!["advanced_reporting".into()],
            limits: HashMap::new(),
            iat: now_i64(),
            nbf: now_i64(),
            exp: None,
            offline_until: None,
            extra: HashMap::new(),
        };
        let license = License { claims, token: "t".into() };
        assert!(license.require_feature("advanced_reporting").is_ok());
        assert!(license.require_feature("missing").is_err());
        let e = license.get_entitlement("advanced_reporting").unwrap();
        assert!(e.enabled);
    }

    #[test]
    fn default_config_has_clock() {
        let cfg = LicenseClientConfig::default();
        assert!((cfg.now_fn)() > 0);
    }

    #[test]
    fn client_accepts_embedded_public_key_pem() {
        // The real Arcvanti public key (RFC 8410 SPKI PEM), embedded at build
        // time by products instead of reading a file.
        const PEM: &str = "-----BEGIN PUBLIC KEY-----\n\
            MCowBQYDK2VwAyEAW8lwZ0WFj0XXdW/sJ/KmzxPRxOcm3HRvOZBlA4TxMwQ=\n\
            -----END PUBLIC KEY-----\n";
        let dir = tempfile::tempdir().unwrap();
        let cfg = LicenseClientConfig {
            product: "treecut".into(),
            public_key_path: String::new(),
            public_key_pem: Some(PEM.to_string()),
            cache_dir: dir.path().to_string_lossy().into_owned(),
            license_key: None,
            license_server: None,
            now_fn: || 0,
        };
        let client = LicenseClient::new(cfg).expect("embedded public key should load");
        // No cached license and no key/server: NotConfigured, not a key error.
        assert!(matches!(
            client.load_sync(),
            Err(LicenseError::NotConfigured)
        ));
    }
}
