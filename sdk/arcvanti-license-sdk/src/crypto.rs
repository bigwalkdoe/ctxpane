//! Ed25519 cryptographic primitives for license token verification.
//!
//! Products embed only the public verification key. The private signing key
//! never leaves the server-side signing environment (KMS/HSM in production).

use base64::Engine;
use ed25519_dalek::VerifyingKey;
use std::convert::TryInto;
use std::fs;

/// Strip PEM armor (headers, footers, blank lines) and concatenate the body.
fn pem_body(pem: &str) -> String {
    pem.lines()
        .filter(|l| {
            let l = l.trim();
            !l.is_empty() && !l.starts_with("-----")
        })
        .collect()
}

/// Parse an Ed25519 SubjectPublicKeyInfo DER and extract the raw 32-byte key.
fn spki_to_verifying_key(der: &[u8]) -> Result<VerifyingKey, String> {
    // RFC 8410 Ed25519 SPKI prefix: 30 2a 30 05 06 03 2b 65 70 03 21 00 (12 bytes)
    const PREFIX_RFC8410: [u8; 12] = [
        0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00,
    ];
    // EC-style prefix (1.2.840.10045.2.1 + curve Ed25519): 15 bytes.
    const PREFIX_EC_STYLE: [u8; 15] = [
        0x30, 0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x01, 0x05, 0x00, 0x03, 0x21,
        0x00,
    ];
    let prefix: &[u8] = if der.len() == PREFIX_RFC8410.len() + 32
        && der[..PREFIX_RFC8410.len()] == PREFIX_RFC8410
    {
        &PREFIX_RFC8410
    } else if der.len() == PREFIX_EC_STYLE.len() + 32 && der[..PREFIX_EC_STYLE.len()] == PREFIX_EC_STYLE {
        &PREFIX_EC_STYLE
    } else {
        return Err(format!(
            "invalid Ed25519 public key: expected SPKI ({} or {} bytes with prefix), got {} bytes",
            PREFIX_RFC8410.len() + 32,
            PREFIX_EC_STYLE.len() + 32,
            der.len()
        ));
    };
    let key_bytes: [u8; 32] = der[prefix.len()..]
        .try_into()
        .map_err(|_| "invalid public key length".to_string())?;
    VerifyingKey::from_bytes(&key_bytes).map_err(|e| format!("invalid public key: {e}"))
}

/// Load an Ed25519 public verification key from a PEM file (SubjectPublicKeyInfo).
///
/// The PEM file is fetched from the license server's `/license/public-key`
/// endpoint and embedded in the product at build time.
pub fn load_public_key(pem_path: &str) -> Result<VerifyingKey, String> {
    let pem = fs::read_to_string(pem_path).map_err(|e| format!("cannot read public key: {e}"))?;
    load_public_key_from_pem(&pem)
}

/// Load an Ed25519 public verification key from a PEM-encoded string.
pub fn load_public_key_from_pem(pem: &str) -> Result<VerifyingKey, String> {
    // PEM bodies use standard base64 (RFC 7518), not base64url.
    let der = base64::engine::general_purpose::STANDARD
        .decode(pem_body(pem))
        .map_err(|e| format!("invalid public key encoding: {e}"))?;
    spki_to_verifying_key(&der)
}

/// Verify an Ed25519 signature over `message` using `public_key`.
pub fn verify_signature(
    public_key: &VerifyingKey,
    message: &[u8],
    signature: &[u8],
) -> Result<(), String> {
    use signature::Verifier;
    let sig = ed25519::Signature::from_slice(signature).map_err(|e| format!("{e}"))?;
    public_key
        .verify(message, &sig)
        .map_err(|e| format!("signature verification failed: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::SigningKey;

    /// Build a PEM (SPKI + armor) from a raw 32-byte public key (RFC 8410).
    fn pem_from_raw_public_key(raw: &[u8; 32]) -> String {
        const PREFIX: [u8; 12] = [
            0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00,
        ];
        let mut der = Vec::with_capacity(44);
        der.extend_from_slice(&PREFIX);
        der.extend_from_slice(raw);
        let b64 = base64::engine::general_purpose::STANDARD.encode(&der);
        let mut pem = String::from("-----BEGIN PUBLIC KEY-----\n");
        for chunk in b64.as_bytes().chunks(64) {
            pem.push_str(std::str::from_utf8(chunk).unwrap());
            pem.push('\n');
        }
        pem.push_str("-----END PUBLIC KEY-----\n");
        pem
    }

    #[test]
    fn loads_pem_public_key_roundtrip() {
        let signing = SigningKey::from_bytes(&[7u8; 32]);
        let verifying = signing.verifying_key();
        let pem = pem_from_raw_public_key(&verifying.to_bytes());

        let loaded = load_public_key_from_pem(&pem).expect("should load PEM public key");
        assert_eq!(loaded.to_bytes(), verifying.to_bytes());
        // And a file-based load agrees.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("pub.pem");
        std::fs::write(&path, &pem).unwrap();
        assert_eq!(
            load_public_key(path.to_str().unwrap()).unwrap().to_bytes(),
            verifying.to_bytes()
        );
    }

    #[test]
    fn rejects_malformed_pem() {
        assert!(load_public_key_from_pem("not a pem").is_err());
        assert!(load_public_key_from_pem("-----BEGIN PUBLIC KEY-----\n!!!\n-----END PUBLIC KEY-----\n").is_err());
    }
}
