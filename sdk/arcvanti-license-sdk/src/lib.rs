//! # arcvanti-license-sdk
//!
//! Arcvanti Devtools licensing SDK for commercial products. Provides
//! Ed25519-signed license token verification, offline entitlement caching, and
//! feature gating so products can enforce commercial entitlements locally
//! without contacting the license server on every execution.
//!
//! ## Example
//!
//! ```no_run
//! use arcvanti_license_sdk::LicenseClient;
//!
//! #[tokio::main]
//! async fn main() -> Result<(), Box<dyn std::error::Error>> {
//!     let config = arcvanti_license_sdk::LicenseClientConfig {
//!         product: "treecut".into(),
//!         public_key_path: "/etc/arcvanti/license_public_key.pem".into(),
//!         cache_dir: "/var/lib/arcvanti/license-cache".into(),
//!         license_key: std::env::var("DEVTOOLS_LICENSE_KEY").ok(),
//!         license_server: Some("https://licenses.arcvanti.dev".into()),
//!         ..Default::default()
//!     };
//!     let client = LicenseClient::new(config)?;
//!     let license = client.load().await?;
//!     license.require_feature("advanced_reporting")?;
//!     Ok(())
//! }
//! ```

pub use crate::client::{Entitlement, License, LicenseClient, LicenseClientConfig};
pub use crate::crypto::{load_public_key, load_public_key_from_pem, verify_signature};
pub use crate::errors::{LicenseError, LicenseResult};
pub use crate::token::{
    decode_claims, get_limit, is_feature_entitled, offline_valid_until, validate_audience,
    validate_temporal, TokenClaims, TokenHeader, VerifiedToken,
};

mod cache;
mod client;
mod crypto;
mod errors;
mod token;
