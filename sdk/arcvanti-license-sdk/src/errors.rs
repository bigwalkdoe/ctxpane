//! Error types for the Arcvanti license SDK.

use thiserror::Error;

/// All errors returned by the license SDK.
#[derive(Error, Debug)]
pub enum LicenseError {
    /// The license token is malformed (wrong structure, bad encoding).
    #[error("malformed license token: {0}")]
    MalformedToken(String),

    /// The token signature could not be verified.
    #[error("invalid license token signature")]
    InvalidSignature,

    /// The token has expired.
    #[error("license token expired at {0}")]
    Expired(i64),

    /// The token is not yet valid.
    #[error("license token not yet valid (nbf={0})")]
    NotYetValid(i64),

    /// The token audience does not match the expected product.
    #[error("license token audience mismatch: expected {expected}, got {got}")]
    AudienceMismatch { expected: String, got: String },

    /// The requested feature is not entitled.
    #[error("feature '{0}' is not entitled by this license")]
    FeatureNotEntitled(String),

    /// A seat or installation limit was exceeded.
    #[error("license limit exceeded: {0}")]
    LimitExceeded(String),

    /// The license server could not be reached (network error).
    #[error("license service unavailable: {0}")]
    ServiceUnavailable(String),

    /// The license key was not provided.
    #[error("license key not configured")]
    NotConfigured,

    /// The license was revoked (e.g. after a refund).
    #[error("license revoked")]
    Revoked,

    /// The license does not cover the requested product.
    #[error("license does not cover product '{0}'")]
    NotCovered(String),

    /// IO error reading/writing the offline cache.
    #[error("cache IO error: {0}")]
    CacheIo(#[from] std::io::Error),

    /// Serialization error.
    #[error("serialization error: {0}")]
    Serialization(#[from] serde_json::Error),
}

pub type LicenseResult<T> = Result<T, LicenseError>;
