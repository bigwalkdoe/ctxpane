//! Offline entitlement cache.
//!
//! Products cache verified license tokens to disk so they can continue to
//! operate during temporary license-server outages, honouring the offline
//! lease boundary (`offline_until` / `exp`).

use crate::errors::{LicenseError, LicenseResult};
use crate::token::offline_valid_until;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[cfg(test)]
use base64::Engine;

/// Serialized on-disk cache entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheEntry {
    pub token: String,
    pub verified_at: i64,
}

/// A file-backed offline cache keyed by product id.
pub struct OfflineCache {
    dir: PathBuf,
}

impl OfflineCache {
    /// Open (creating if necessary) a cache directory.
    pub fn open(dir: &Path) -> LicenseResult<Self> {
        fs::create_dir_all(dir).map_err(|e| LicenseError::CacheIo(e))?;
        Ok(Self { dir: dir.to_path_buf() })
    }

    /// Path to the cache file for a product.
    fn path_for(&self, product: &str) -> PathBuf {
        self.dir.join(format!("{product}.json"))
    }

    /// Read a cached verified token for a product, if present and still
    /// within its offline validity window.
    pub fn get(&self, product: &str, now: i64) -> LicenseResult<Option<String>> {
        let path = self.path_for(product);
        if !path.exists() {
            return Ok(None);
        }
        let data = fs::read_to_string(&path).map_err(|e| LicenseError::CacheIo(e))?;
        let entry: CacheEntry = match serde_json::from_str(&data) {
            Ok(e) => e,
            // Corrupt cache entry: treat as a cache miss so the caller
            // re-fetches/refreshes rather than failing hard.
            Err(_) => return Ok(None),
        };

        // Decode claims to check the offline boundary without verifying the
        // signature again (signature was verified when cached).
        let (_input, claims) = match crate::token::decode_claims(&entry.token) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("CACHE DEBUG: decode_claims failed: {e}");
                return Ok(None);
            }
        };

        if let Some(valid_until) = offline_valid_until(&claims) {
            if now >= valid_until {
                return Ok(None); // offline lease expired
            }
        }
        Ok(Some(entry.token))
    }

    /// Store a verified token for a product.
    pub fn put(&self, product: &str, token: &str, verified_at: i64) -> LicenseResult<()> {
        let entry = CacheEntry {
            token: token.to_string(),
            verified_at,
        };
        let data = serde_json::to_string_pretty(&entry)
            .map_err(|e| LicenseError::Serialization(e))?;
        let path = self.path_for(product);
        fs::write(&path, data).map_err(|e| LicenseError::CacheIo(e))?;
        Ok(())
    }

    /// Remove a cached token (e.g. after revocation).
    /// Remove a cached token for a product (public API; consumers may purge).
    #[allow(dead_code)]
    pub fn remove(&self, product: &str) -> LicenseResult<()> {
        let path = self.path_for(product);
        if path.exists() {
            fs::remove_file(&path).map_err(|e| LicenseError::CacheIo(e))?;
        }
        Ok(())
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
    fn cache_roundtrip() {
        // Build a minimal valid JWS token (header + payload are valid JSON;
        // signature is dummy — decode_claims only checks structure, not sig).
        let header_json = r#"{"alg":"EdDSA","kid":"test","typ":"JWT"}"#;
        let payload_json = r#"{"aud":"treecut","iss":"test","sub":"org","jti":"lic1","sku":"sku","tier":"t","features":[],"limits":{},"iat":100,"nbf":100}"#;
        let header = base64::engine::general_purpose::URL_SAFE.encode(header_json);
        let payload = base64::engine::general_purpose::URL_SAFE.encode(payload_json);
        let token = format!("{header}.{payload}.dummysig");

        let dir = tempfile::tempdir().unwrap();
        let cache = OfflineCache::open(dir.path()).unwrap();

        assert!(cache.get("treecut", now_i64()).unwrap().is_none());

        cache.put("treecut", &token, now_i64()).unwrap();
        let got = cache.get("treecut", now_i64()).unwrap().unwrap();
        assert_eq!(got, token);

        cache.remove("treecut").unwrap();
        assert!(cache.get("treecut", now_i64()).unwrap().is_none());
    }
}
