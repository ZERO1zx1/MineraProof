//! Deterministic cryptographic core for MineraProof.
//!
//! This crate intentionally has no database, network, environment, or signing-key
//! dependencies. Clients normalize at ingress; canonicalization never mutates text.

use aes_gcm::{
    Aes256Gcm, Nonce,
    aead::{Aead, KeyInit, Payload, consts::U12},
};
use ed25519_dalek::{Signature, VerifyingKey};
use rand::TryRngCore;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use thiserror::Error;
use unicode_normalization::UnicodeNormalization;

pub const PASSPORT_DOMAIN: &[u8] = b"MineraProof-Passport-v1:";
pub const MAX_SAFE_INTEGER: i128 = 9_007_199_254_740_991;

#[derive(Debug, Error)]
pub enum TrustError {
    #[error("integer outside RFC 8785 interoperable range at {0}")]
    UnsafeInteger(String),
    #[error("negative zero is forbidden at {0}")]
    NegativeZero(String),
    #[error("canonicalization failed: {0}")]
    Canonicalization(String),
    #[error("invalid Ed25519 public key")]
    InvalidPublicKey,
    #[error("invalid Ed25519 signature")]
    InvalidSignature,
    #[error("encryption failed")]
    Encryption,
    #[error("decryption failed")]
    Decryption,
    #[error("invalid revision transition from {from:?} to {to:?}")]
    InvalidTransition {
        from: RevisionState,
        to: RevisionState,
    },
    #[error("effective revision cannot exceed latest revision")]
    InvalidRevisionBounds,
}

pub fn normalize_nfc(input: &str) -> String {
    input.nfc().collect()
}

pub fn canonicalize(value: &Value) -> Result<Vec<u8>, TrustError> {
    validate_numbers(value, "$".to_owned())?;
    serde_json_canonicalizer::to_vec(value)
        .map_err(|error| TrustError::Canonicalization(error.to_string()))
}

pub fn sha256(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(sha256(bytes))
}

pub fn passport_digest(value: &Value) -> Result<[u8; 32], TrustError> {
    Ok(sha256(&canonicalize(value)?))
}

pub fn passport_signing_message(value: &Value) -> Result<Vec<u8>, TrustError> {
    let digest = passport_digest(value)?;
    let mut message = Vec::with_capacity(PASSPORT_DOMAIN.len() + digest.len());
    message.extend_from_slice(PASSPORT_DOMAIN);
    message.extend_from_slice(&digest);
    Ok(message)
}

pub fn verify_passport_signature(
    value: &Value,
    public_key: &[u8; 32],
    signature: &[u8; 64],
) -> Result<(), TrustError> {
    verify_domain_signature(value, PASSPORT_DOMAIN, public_key, signature)
}

pub fn verify_domain_signature(
    value: &Value,
    domain: &[u8],
    public_key: &[u8; 32],
    signature: &[u8; 64],
) -> Result<(), TrustError> {
    let digest = passport_digest(value)?;
    let mut message = Vec::with_capacity(domain.len() + digest.len());
    message.extend_from_slice(domain);
    message.extend_from_slice(&digest);
    verify_ed25519_message(&message, public_key, signature)
}

fn verify_ed25519_message(
    message: &[u8],
    public_key: &[u8; 32],
    signature: &[u8; 64],
) -> Result<(), TrustError> {
    let key = VerifyingKey::from_bytes(public_key).map_err(|_| TrustError::InvalidPublicKey)?;
    let signature = Signature::from_bytes(signature);
    key.verify_strict(message, &signature)
        .map_err(|_| TrustError::InvalidSignature)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Envelope {
    pub nonce: [u8; 12],
    pub ciphertext: Vec<u8>,
}

pub fn encrypt_aes256_gcm(
    plaintext: &[u8],
    dek: &[u8; 32],
    aad: &Value,
) -> Result<Envelope, TrustError> {
    let cipher = Aes256Gcm::new_from_slice(dek).map_err(|_| TrustError::Encryption)?;
    let mut nonce = [0u8; 12];
    rand::rngs::OsRng
        .try_fill_bytes(&mut nonce)
        .map_err(|_| TrustError::Encryption)?;
    let aad = canonicalize(aad)?;
    let nonce_ref: &Nonce<U12> = (&nonce[..])
        .try_into()
        .map_err(|_| TrustError::Encryption)?;
    let ciphertext = cipher
        .encrypt(
            nonce_ref,
            Payload {
                msg: plaintext,
                aad: &aad,
            },
        )
        .map_err(|_| TrustError::Encryption)?;
    Ok(Envelope { nonce, ciphertext })
}

pub fn decrypt_aes256_gcm(
    envelope: &Envelope,
    dek: &[u8; 32],
    aad: &Value,
) -> Result<Vec<u8>, TrustError> {
    let cipher = Aes256Gcm::new_from_slice(dek).map_err(|_| TrustError::Decryption)?;
    let aad = canonicalize(aad)?;
    let nonce_ref: &Nonce<U12> = (&envelope.nonce[..])
        .try_into()
        .map_err(|_| TrustError::Decryption)?;
    cipher
        .decrypt(
            nonce_ref,
            Payload {
                msg: &envelope.ciphertext,
                aad: &aad,
            },
        )
        .map_err(|_| TrustError::Decryption)
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RevisionState {
    Draft,
    SignedPendingSync,
    QueuedForAnchor,
    AnchorSubmitted,
    AnchoredEffective,
    Superseded,
    Revoked,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RevisionHead {
    pub latest_revision: u64,
    pub effective_revision: u64,
    pub state: RevisionState,
}

impl RevisionHead {
    pub fn transition(self, to: RevisionState) -> Result<Self, TrustError> {
        let allowed = matches!(
            (self.state, to),
            (RevisionState::Draft, RevisionState::SignedPendingSync)
                | (
                    RevisionState::SignedPendingSync,
                    RevisionState::QueuedForAnchor
                )
                | (
                    RevisionState::QueuedForAnchor,
                    RevisionState::AnchorSubmitted
                )
                | (
                    RevisionState::AnchorSubmitted,
                    RevisionState::AnchoredEffective
                )
                | (
                    RevisionState::AnchorSubmitted,
                    RevisionState::QueuedForAnchor
                )
                | (RevisionState::AnchoredEffective, RevisionState::Superseded)
                | (_, RevisionState::Revoked)
        );
        if !allowed {
            return Err(TrustError::InvalidTransition {
                from: self.state,
                to,
            });
        }
        let effective_revision = if to == RevisionState::AnchoredEffective {
            self.latest_revision
        } else {
            self.effective_revision
        };
        if effective_revision > self.latest_revision {
            return Err(TrustError::InvalidRevisionBounds);
        }
        Ok(Self {
            state: to,
            effective_revision,
            ..self
        })
    }
}

fn validate_numbers(value: &Value, path: String) -> Result<(), TrustError> {
    match value {
        Value::Number(number) => {
            if let Some(integer) = number.as_i64() {
                if i128::from(integer).abs() > MAX_SAFE_INTEGER {
                    return Err(TrustError::UnsafeInteger(path));
                }
            } else if let Some(integer) = number.as_u64() {
                if i128::from(integer) > MAX_SAFE_INTEGER {
                    return Err(TrustError::UnsafeInteger(path));
                }
            } else if number
                .as_f64()
                .is_some_and(|float| float == 0.0 && float.is_sign_negative())
            {
                return Err(TrustError::NegativeZero(path));
            }
        }
        Value::Array(values) => {
            for (index, child) in values.iter().enumerate() {
                validate_numbers(child, format!("{path}[{index}]"))?;
            }
        }
        Value::Object(values) => {
            for (key, child) in values {
                validate_numbers(child, format!("{path}.{key}"))?;
            }
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};
    use serde_json::json;

    #[test]
    fn shared_canonical_vectors() {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../fixtures/crypto/canonical_vectors.json"
        ))
        .unwrap();
        for vector in fixture["jcs"].as_array().unwrap() {
            let value: Value = serde_json::from_str(vector["input"].as_str().unwrap()).unwrap();
            let actual = canonicalize(&value).unwrap();
            assert_eq!(
                actual,
                vector["encoded"].as_str().unwrap().as_bytes(),
                "{}",
                vector["name"]
            );
        }
        for vector in fixture["cbor"].as_array().unwrap() {
            let entries: Vec<(i64, String)> =
                serde_json::from_value(vector["entries"].clone()).unwrap();
            let values = entries
                .into_iter()
                .collect::<std::collections::BTreeMap<_, _>>();
            let actual = cbor2::to_canonical_vec(&values).unwrap();
            assert_eq!(
                hex::encode(actual),
                vector["encoded_hex"],
                "{}",
                vector["name"]
            );
        }
    }

    #[test]
    fn checks_c2sp_wycheproof_ed25519() {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../fixtures/crypto/wycheproof/ed25519_test.json"
        ))
        .unwrap();
        let mut count = 0;
        for group in fixture["testGroups"].as_array().unwrap() {
            let public_key: [u8; 32] = hex::decode(group["publicKey"]["pk"].as_str().unwrap())
                .unwrap()
                .try_into()
                .unwrap();
            for vector in group["tests"].as_array().unwrap() {
                let message = hex::decode(vector["msg"].as_str().unwrap()).unwrap();
                let signature = hex::decode(vector["sig"].as_str().unwrap()).unwrap();
                let accepted = <[u8; 64]>::try_from(signature).is_ok_and(|signature| {
                    verify_ed25519_message(&message, &public_key, &signature).is_ok()
                });
                match vector["result"].as_str().unwrap() {
                    "valid" => assert!(accepted, "Wycheproof test {}", vector["tcId"]),
                    "invalid" => assert!(!accepted, "Wycheproof test {}", vector["tcId"]),
                    "acceptable" => {
                        // Wycheproof leaves acceptance of mixed-order keys to the verifier.
                        if vector["flags"]
                            .as_array()
                            .unwrap()
                            .contains(&json!("SmallOrderPublicKey"))
                        {
                            assert!(!accepted, "Wycheproof test {}", vector["tcId"]);
                        }
                    }
                    result => panic!("unknown Wycheproof result: {result}"),
                }
                count += 1;
            }
        }
        assert_eq!(fixture["numberOfTests"], count);
    }

    #[test]
    fn rejects_unsafe_integer() {
        assert!(matches!(
            canonicalize(&json!({"unsafe": 9_007_199_254_740_992_u64})),
            Err(TrustError::UnsafeInteger(_))
        ));
    }

    #[test]
    fn rejects_negative_zero_in_signing_payload() {
        assert!(matches!(
            canonicalize(&json!([-0.0])),
            Err(TrustError::NegativeZero(_))
        ));
    }

    #[test]
    fn strict_signature_round_trip() {
        let key = SigningKey::from_bytes(&[7u8; 32]);
        let payload = json!({"lot_id":"MN-CU-2026-0001","net_weight_t":"22.3500"});
        let signature = key
            .sign(&passport_signing_message(&payload).unwrap())
            .to_bytes();
        verify_passport_signature(&payload, &key.verifying_key().to_bytes(), &signature).unwrap();
    }

    #[test]
    fn envelope_binds_canonical_aad() {
        let key = [9u8; 32];
        let aad = json!({"lot_id":"lot-1","org_did":"did:web:mineraproof.mn:org:mine","rev":1});
        let envelope = encrypt_aes256_gcm(b"commercial terms", &key, &aad).unwrap();
        assert_eq!(
            decrypt_aes256_gcm(&envelope, &key, &aad).unwrap(),
            b"commercial terms"
        );
        assert!(decrypt_aes256_gcm(&envelope, &key, &json!({"lot_id":"lot-2"})).is_err());
    }

    #[test]
    fn finality_alone_advances_effective_revision() {
        let head = RevisionHead {
            latest_revision: 2,
            effective_revision: 1,
            state: RevisionState::AnchorSubmitted,
        };
        assert_eq!(
            head.transition(RevisionState::AnchoredEffective)
                .unwrap()
                .effective_revision,
            2
        );
    }
}
