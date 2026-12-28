//! License token decode and claim validation.
//!
//! Token format (minimal JWS-like envelope):
//!   header.payload.signature   (each part base64url)
//! header  = {"alg":"EdDSA","kid":...,"typ":"JWT"}
//! payload = {"iss":...,"aud":...,"sub":...,"jti":...,"sku":...,"tier":...,
//!            "features":[...],"limits":{...},"iat":...,"nbf":...,"exp":...,
//!            "offline_until":...}

use crate::errors::{LicenseError, LicenseResult};
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// The JWT-style header of a license token.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenHeader {
    pub alg: String,
    pub kid: String,
    #[serde(rename = "typ")]
    pub typ: String,
}

/// The claims payload of a license token.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenClaims {
    pub iss: String,
    pub aud: String,
    pub sub: String,
    pub jti: String,
    pub sku: String,
    pub tier: String,
    #[serde(default)]
    pub features: Vec<String>,
    #[serde(default)]
    pub limits: HashMap<String, i64>,
    pub iat: i64,
    pub nbf: i64,
    #[serde(default)]
    pub exp: Option<i64>,
    #[serde(default)]
    pub offline_until: Option<i64>,
    #[serde(flatten)]
    pub extra: HashMap<String, serde_json::Value>,
}

/// A decoded and verified license token.
#[derive(Debug, Clone)]
pub struct VerifiedToken {
    pub header: TokenHeader,
    pub claims: TokenClaims,
}

/// base64url-decode a string (with padding handling).
fn b64url_decode(s: &str) -> LicenseResult<Vec<u8>> {
    let add_padding = "=".repeat((4 - s.len() % 4) % 4);
    let padded = format!("{s}{add_padding}");
    base64::engine::general_purpose::URL_SAFE
        .decode(&padded)
        .map_err(|e| LicenseError::MalformedToken(format!("base64url decode failed: {e}")))
}

/// Split a compact token into header, payload, signature bytes.
pub(crate) fn split_token(token: &str) -> LicenseResult<(&str, &str, &str)> {
    let mut parts = token.split('.');
    let header = parts
        .next()
        .ok_or_else(|| LicenseError::MalformedToken("missing header".into()))?;
    let payload = parts
        .next()
        .ok_or_else(|| LicenseError::MalformedToken("missing payload".into()))?;
    let signature = parts
        .next()
        .ok_or_else(|| LicenseError::MalformedToken("missing signature".into()))?;
    if parts.next().is_some() {
        return Err(LicenseError::MalformedToken("too many segments".into()));
    }
    Ok((header, payload, signature))
}

/// Decode and validate a license token's claims (without signature verification).
pub fn decode_claims(token: &str) -> LicenseResult<(Vec<u8>, TokenClaims)> {
    let (header_b64, payload_b64, _sig_b64) = split_token(token)?;

    let _header: TokenHeader = {
        let bytes = b64url_decode(header_b64)?;
        serde_json::from_slice(&bytes)
            .map_err(|e| LicenseError::MalformedToken(format!("invalid header: {e}")))?
    };

    let claims: TokenClaims = {
        let bytes = b64url_decode(payload_b64)?;
        serde_json::from_slice(&bytes)
            .map_err(|e| LicenseError::MalformedToken(format!("invalid payload: {e}")))?
    };

    let signing_input = format!("{header_b64}.{payload_b64}").into_bytes();

    Ok((signing_input, claims))
}

/// Validate temporal claims (exp, nbf) against the current time.
pub fn validate_temporal(claims: &TokenClaims, now: i64) -> LicenseResult<()> {
    if let Some(exp) = claims.exp {
        if now >= exp {
            return Err(LicenseError::Expired(exp));
        }
    }
    if now < claims.nbf {
        return Err(LicenseError::NotYetValid(claims.nbf));
    }
    Ok(())
}

/// Validate the audience against the expected product id.
pub fn validate_audience(claims: &TokenClaims, expected_aud: &str) -> LicenseResult<()> {
    if claims.aud != expected_aud {
        return Err(LicenseError::AudienceMismatch {
            expected: expected_aud.to_string(),
            got: claims.aud.clone(),
        });
    }
    Ok(())
}

/// Check whether a feature is entitled.
pub fn is_feature_entitled(claims: &TokenClaims, feature: &str) -> bool {
    claims.features.contains(&feature.to_string())
}

/// Get a numeric limit value.
pub fn get_limit(claims: &TokenClaims, key: &str) -> Option<i64> {
    claims.limits.get(key).copied()
}

/// The offline-leasable validity boundary. Returns the earliest of `exp` and
/// `offline_until` (if either is set), indicating when offline use must stop.
pub fn offline_valid_until(claims: &TokenClaims) -> Option<i64> {
    match (claims.exp, claims.offline_until) {
        (Some(e), Some(o)) => Some(e.min(o)),
        (Some(e), None) => Some(e),
        (None, Some(o)) => Some(o),
        (None, None) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_token_rejects_wrong_segment_count() {
        assert!(split_token("a.b").is_err());
        assert!(split_token("a.b.c.d").is_err());
        let (h, p, s) = split_token("h.p.s").unwrap();
        assert_eq!((h, p, s), ("h", "p", "s"));
    }

    #[test]
    fn validate_temporal_rejects_expired() {
        let claims = TokenClaims {
            iss: "x".into(),
            aud: "y".into(),
            sub: "z".into(),
            jti: "j".into(),
            sku: "s".into(),
            tier: "t".into(),
            features: vec![],
            limits: HashMap::new(),
            iat: 100,
            nbf: 100,
            exp: Some(200),
            offline_until: None,
            extra: HashMap::new(),
        };
        assert!(validate_temporal(&claims, 199).is_ok());
        assert!(validate_temporal(&claims, 200).is_err());
    }

    #[test]
    fn validate_audience_matches_product() {
        let claims = TokenClaims {
            iss: "x".into(),
            aud: "treecut".into(),
            sub: "z".into(),
            jti: "j".into(),
            sku: "s".into(),
            tier: "t".into(),
            features: vec![],
            limits: HashMap::new(),
            iat: 100,
            nbf: 100,
            exp: None,
            offline_until: None,
            extra: HashMap::new(),
        };
        assert!(validate_audience(&claims, "treecut").is_ok());
        assert!(validate_audience(&claims, "logcut").is_err());
    }

    #[test]
    fn offline_valid_until_prefers_earlier_boundary() {
        let claims = TokenClaims {
            iss: "x".into(),
            aud: "y".into(),
            sub: "z".into(),
            jti: "j".into(),
            sku: "s".into(),
            tier: "t".into(),
            features: vec![],
            limits: HashMap::new(),
            iat: 100,
            nbf: 100,
            exp: Some(500),
            offline_until: Some(300),
            extra: HashMap::new(),
        };
        assert_eq!(offline_valid_until(&claims), Some(300));
    }
}
