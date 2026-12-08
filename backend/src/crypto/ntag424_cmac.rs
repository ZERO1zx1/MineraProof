use crate::error::AppError;
use aes::Aes128;
use cmac::{Cmac, Mac};

/// Domain separation string for the NTAG 424 DNA SUN contract used by the
/// MineraProof mobile/desktop readers.
pub const SUN_DOMAIN: &[u8] = b"mineraproof/ntag424-sun/v1";

pub const UID_LEN: usize = 7;
pub const CMAC_LEN: usize = 8;
pub const MAX_COUNTER: u32 = 0x00FF_FFFF; // NTAG 424 counter is 3 bytes.

/// Build the exact byte string that both the client and backend MAC.
/// Layout: `SUN_DOMAIN || 0x00 || len(uid) || uid || ctr[3 big-endian]`.
pub fn mac_input(uid: &[u8], ctr: u32) -> Result<Vec<u8>, AppError> {
    if uid.len() != UID_LEN {
        return Err(AppError::unprocessable(
            "INVALID_NFC_UID",
            format!("NTAG 424 UID must be {UID_LEN} bytes"),
        ));
    }
    if ctr > MAX_COUNTER {
        return Err(AppError::unprocessable(
            "INVALID_NFC_COUNTER",
            "NTAG 424 counter must fit in 3 bytes",
        ));
    }
    let ctr_bytes = ctr.to_be_bytes();
    let mut out = Vec::with_capacity(SUN_DOMAIN.len() + 2 + UID_LEN + 3);
    out.extend_from_slice(SUN_DOMAIN);
    out.push(0x00);
    out.push(UID_LEN as u8);
    out.extend_from_slice(uid);
    out.extend_from_slice(&ctr_bytes[1..]);
    Ok(out)
}

/// AES-128-CMAC over the SUN input, truncated to the 8 bytes carried by the chip.
pub fn compute_cmac(k_sdm: &[u8], uid: &[u8], ctr: u32) -> Result<[u8; CMAC_LEN], AppError> {
    if k_sdm.len() != 16 {
        return Err(AppError::internal("NTAG 424 K_sdm must be 16 bytes"));
    }
    let input = mac_input(uid, ctr)?;
    let mut mac = <Cmac<Aes128> as Mac>::new_from_slice(k_sdm)
        .map_err(|_| AppError::internal("invalid AES-128 key"))?;
    mac.update(&input);
    let full = mac.finalize().into_bytes();
    let mut out = [0u8; CMAC_LEN];
    out.copy_from_slice(&full[..CMAC_LEN]);
    Ok(out)
}

pub fn verify_cmac(k_sdm: &[u8], uid: &[u8], ctr: u32, presented: &[u8]) -> Result<bool, AppError> {
    if presented.len() != CMAC_LEN {
        return Ok(false);
    }
    let expected = compute_cmac(k_sdm, uid, ctr)?;
    Ok(crate::crypto::ed25519::constant_time_eq(
        &expected, presented,
    ))
}

pub fn decode_uid(input: &str) -> Result<Vec<u8>, AppError> {
    let raw = crate::crypto::ed25519::decode_key_hex_or_b64(input)?;
    if raw.len() != UID_LEN {
        return Err(AppError::unprocessable(
            "INVALID_NFC_UID",
            format!("NTAG 424 UID must be {UID_LEN} bytes"),
        ));
    }
    Ok(raw)
}

pub fn decode_cmac(input: &str) -> Result<Vec<u8>, AppError> {
    use base64::{
        engine::general_purpose::STANDARD, engine::general_purpose::URL_SAFE_NO_PAD, Engine,
    };
    let raw = STANDARD
        .decode(input)
        .or_else(|_| URL_SAFE_NO_PAD.decode(input))
        .or_else(|_| hex::decode(input))
        .map_err(|_| AppError::unprocessable("INVALID_NFC_CMAC", "CMAC must be base64 or hex"))?;
    if raw.len() != CMAC_LEN {
        return Err(AppError::unprocessable(
            "INVALID_NFC_CMAC",
            format!("NTAG 424 CMAC must be {CMAC_LEN} bytes"),
        ));
    }
    Ok(raw)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_cmac_is_stable() {
        let key = [0x2bu8; 16];
        let uid = [0x04, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66];
        let mac1 = compute_cmac(&key, &uid, 7).unwrap();
        let mac2 = compute_cmac(&key, &uid, 7).unwrap();
        assert_eq!(mac1, mac2);
        assert!(verify_cmac(&key, &uid, 7, &mac1).unwrap());
        assert!(!verify_cmac(&key, &uid, 8, &mac1).unwrap());
    }

    #[test]
    fn rejects_bad_lengths() {
        assert!(compute_cmac(&[0u8; 15], &[0u8; 7], 1).is_err());
        assert!(compute_cmac(&[0u8; 16], &[0u8; 6], 1).is_err());
        assert!(compute_cmac(&[0u8; 16], &[0u8; 7], MAX_COUNTER + 1).is_err());
    }
}
