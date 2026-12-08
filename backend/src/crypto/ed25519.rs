use crate::error::AppError;
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};

pub const GENESIS_HASH: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// Canonical JSON (RFC 8785 / JCS). All signatures and content hashes are
/// computed over these bytes, never whitespace-dependent JSON.
pub fn canonical_json<T: Serialize>(value: &T) -> Result<Vec<u8>, AppError> {
    serde_jcs::to_vec(value).map_err(|e| {
        AppError::bad_request(
            "JCS_ENCODE_FAILED",
            format!("cannot canonicalise JSON: {e}"),
        )
    })
}

pub fn canonical_value(value: &Value) -> Result<Vec<u8>, AppError> {
    canonical_json(value)
}

pub fn signing_key_from_seed(seed: &[u8; 32]) -> SigningKey {
    SigningKey::from_bytes(seed)
}

pub fn public_key_hex(signing: &SigningKey) -> String {
    hex::encode(signing.verifying_key().to_bytes())
}

pub fn verifying_key_from_bytes(bytes: &[u8]) -> Result<VerifyingKey, AppError> {
    let raw: [u8; 32] = bytes.try_into().map_err(|_| {
        AppError::unprocessable("INVALID_PUBLIC_KEY", "Ed25519 public key must be 32 bytes")
    })?;
    VerifyingKey::from_bytes(&raw)
        .map_err(|_| AppError::unprocessable("INVALID_PUBLIC_KEY", "invalid Ed25519 public key"))
}

pub fn verify_canonical_signature_b64(
    pubkey: &[u8],
    payload: &Value,
    signature_b64: &str,
) -> Result<(), AppError> {
    let message = canonical_value(payload)?;
    verify_signature_b64(pubkey, &message, signature_b64)
}

pub fn verify_signature_b64(
    pubkey: &[u8],
    message: &[u8],
    signature_b64: &str,
) -> Result<(), AppError> {
    let signature = decode_signature_b64(signature_b64)?;
    let verifying_key = verifying_key_from_bytes(pubkey)?;
    // SPEC RULE: only verify_strict() is allowed. It rejects small-order and
    // non-canonical keys/signatures that could enable malleability.
    verifying_key
        .verify_strict(message, &signature)
        .map_err(|_| {
            AppError::unprocessable("INVALID_SIGNATURE", "Ed25519 strict verification failed")
        })
}

pub fn decode_signature_b64(signature_b64: &str) -> Result<Signature, AppError> {
    use base64::{
        engine::general_purpose::STANDARD, engine::general_purpose::URL_SAFE_NO_PAD, Engine,
    };
    let raw = STANDARD
        .decode(signature_b64)
        .or_else(|_| URL_SAFE_NO_PAD.decode(signature_b64))
        .map_err(|_| {
            AppError::unprocessable("INVALID_SIGNATURE", "signature is not valid base64")
        })?;
    let bytes: [u8; 64] = raw.try_into().map_err(|_| {
        AppError::unprocessable("INVALID_SIGNATURE", "Ed25519 signature must be 64 bytes")
    })?;
    Ok(Signature::from_bytes(&bytes))
}

pub fn sign_canonical(signing: &SigningKey, payload: &Value) -> Result<String, AppError> {
    let message = canonical_value(payload)?;
    Ok(sign_bytes(signing, &message))
}

pub fn sign_bytes(signing: &SigningKey, message: &[u8]) -> String {
    use base64::{engine::general_purpose::STANDARD, Engine};
    STANDARD.encode(signing.sign(message).to_bytes())
}

pub fn decode_32_b64(input: &str) -> Result<Vec<u8>, AppError> {
    use base64::{
        engine::general_purpose::STANDARD, engine::general_purpose::URL_SAFE_NO_PAD, Engine,
    };
    let raw = STANDARD
        .decode(input)
        .or_else(|_| URL_SAFE_NO_PAD.decode(input))
        .map_err(|_| AppError::bad_request("INVALID_BASE64", "value is not valid base64"))?;
    if raw.len() != 32 {
        return Err(AppError::bad_request(
            "INVALID_LENGTH",
            "value must decode to 32 bytes",
        ));
    }
    Ok(raw)
}

/// Accepts either 64 hex characters or base64 for keys/UIDs.
pub fn decode_key_hex_or_b64(input: &str) -> Result<Vec<u8>, AppError> {
    let trimmed = input.trim();
    if trimmed.len() == 64 && trimmed.chars().all(|c| c.is_ascii_hexdigit()) {
        return hex::decode(trimmed)
            .map_err(|_| AppError::bad_request("INVALID_HEX", "value is not valid hex"));
    }
    use base64::{
        engine::general_purpose::STANDARD, engine::general_purpose::URL_SAFE_NO_PAD, Engine,
    };
    STANDARD
        .decode(trimmed)
        .or_else(|_| URL_SAFE_NO_PAD.decode(trimmed))
        .map_err(|_| AppError::bad_request("INVALID_ENCODING", "value must be hex or base64"))
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

pub fn sha256_bytes(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

pub fn sign_message(signing: &SigningKey, message: &[u8]) -> String {
    sign_bytes(signing, message)
}

pub fn verify_message(pubkey: &[u8], message: &[u8], signature: &Signature) -> bool {
    verifying_key_from_bytes(pubkey)
        .map(|key| key.verify_strict(message, signature).is_ok())
        .unwrap_or(false)
}

pub fn ensure_hex_64(input: &str, code: &str) -> Result<String, AppError> {
    let value = input.trim().to_ascii_lowercase();
    if value.len() != 64 || !value.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(AppError::bad_request(
            code,
            "value must be 64 hexadecimal characters",
        ));
    }
    Ok(value)
}

/// Constant-time comparison for low-entropy protocol values.
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    use subtle::ConstantTimeEq;
    if a.len() != b.len() {
        return false;
    }
    a.ct_eq(b).into()
}

pub fn wipe(buf: &mut Vec<u8>) {
    use zeroize::Zeroize;
    buf.zeroize();
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::OsRng;

    #[test]
    fn strict_roundtrip() {
        let key = SigningKey::generate(&mut OsRng);
        let payload = serde_json::json!({"b": 2, "a": 1});
        let sig = sign_canonical(&key, &payload).unwrap();
        verify_canonical_signature_b64(&key.verifying_key().to_bytes(), &payload, &sig).unwrap();
        assert!(verify_canonical_signature_b64(
            &key.verifying_key().to_bytes(),
            &serde_json::json!({"a": 1, "b": 3}),
            &sig
        )
        .is_err());
    }

    #[test]
    fn jcs_is_order_independent() {
        let a = serde_json::json!({"z": 1, "a": {"y": 2, "x": 3}});
        let b = serde_json::json!({"a": {"x": 3, "y": 2}, "z": 1});
        assert_eq!(canonical_value(&a).unwrap(), canonical_value(&b).unwrap());
    }

    #[test]
    fn zeroize_buffer_helper() {
        let mut v = vec![1u8, 2, 3];
        wipe(&mut v);
        assert!(v.iter().all(|b| *b == 0));
    }
}
