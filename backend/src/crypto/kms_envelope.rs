use crate::error::AppError;
use aes_gcm::{
    aead::{Aead, Payload},
    Aes256Gcm, KeyInit, Nonce,
};
use rand::{rngs::OsRng, RngCore};
use zeroize::Zeroizing;

const DOMAIN: &[u8] = b"mineraproof/nfc-key-envelope/v1";

#[derive(Debug, Clone)]
pub struct WrappedKey {
    pub ciphertext: Vec<u8>,
    pub nonce: [u8; 12],
}

/// AES-256-GCM envelope wrap. The KEK is the 32-byte `KMS_KEK_SECRET`; the AAD
/// binds the ciphertext to a specific passport so blobs cannot be swapped
/// between passports even with database write access.
pub fn wrap(kek: &[u8; 32], plaintext: &[u8], aad: &[u8]) -> Result<WrappedKey, AppError> {
    let cipher =
        Aes256Gcm::new_from_slice(kek).map_err(|_| AppError::internal("invalid KEK length"))?;

    let mut nonce_bytes = [0u8; 12];
    OsRng.fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);

    let mut aad_buf = Vec::with_capacity(DOMAIN.len() + aad.len());
    aad_buf.extend_from_slice(DOMAIN);
    aad_buf.extend_from_slice(aad);

    let ciphertext = cipher
        .encrypt(
            nonce,
            Payload {
                msg: plaintext,
                aad: &aad_buf,
            },
        )
        .map_err(|_| AppError::internal("KMS envelope encryption failed"))?;

    Ok(WrappedKey {
        ciphertext,
        nonce: nonce_bytes,
    })
}

/// Unwrap a K_sdm key. The returned buffer is `Zeroizing`, so plaintext key
/// material is wiped from RAM when it goes out of scope.
pub fn unwrap(
    kek: &[u8; 32],
    ciphertext: &[u8],
    nonce_bytes: &[u8],
    aad: &[u8],
) -> Result<Zeroizing<Vec<u8>>, AppError> {
    if nonce_bytes.len() != 12 {
        return Err(AppError::internal("wrapped NFC key has an invalid nonce"));
    }
    let cipher =
        Aes256Gcm::new_from_slice(kek).map_err(|_| AppError::internal("invalid KEK length"))?;
    let nonce = Nonce::from_slice(nonce_bytes);

    let mut aad_buf = Vec::with_capacity(DOMAIN.len() + aad.len());
    aad_buf.extend_from_slice(DOMAIN);
    aad_buf.extend_from_slice(aad);

    let plaintext = cipher
        .decrypt(
            nonce,
            Payload {
                msg: ciphertext,
                aad: &aad_buf,
            },
        )
        .map_err(|_| AppError::internal("NFC key envelope authentication failed"))?;

    Ok(Zeroizing::new(plaintext))
}

pub fn self_test(kek: &[u8; 32]) -> bool {
    let plaintext = b"mineraproof-kms-self-test";
    match wrap(kek, plaintext, b"self-test") {
        Ok(wrapped) => match unwrap(kek, &wrapped.ciphertext, &wrapped.nonce, b"self-test") {
            Ok(out) => out.as_slice() == plaintext,
            Err(_) => false,
        },
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kek() -> [u8; 32] {
        let mut key = [0u8; 32];
        for (i, b) in key.iter_mut().enumerate() {
            *b = i as u8 + 1;
        }
        key
    }

    #[test]
    fn wraps_and_unwraps_with_aad_binding() {
        let key = kek();
        let wrapped = wrap(&key, &[7u8; 16], b"passport-a").unwrap();
        let plain = unwrap(&key, &wrapped.ciphertext, &wrapped.nonce, b"passport-a").unwrap();
        assert_eq!(plain.as_slice(), &[7u8; 16]);
        assert!(unwrap(&key, &wrapped.ciphertext, &wrapped.nonce, b"passport-b").is_err());
    }

    #[test]
    fn rejects_tampered_ciphertext() {
        let key = kek();
        let mut wrapped = wrap(&key, &[9u8; 16], b"x").unwrap();
        wrapped.ciphertext[0] ^= 0x01;
        assert!(unwrap(&key, &wrapped.ciphertext, &wrapped.nonce, b"x").is_err());
    }

    #[test]
    fn self_test_works() {
        assert!(self_test(&kek()));
    }
}
