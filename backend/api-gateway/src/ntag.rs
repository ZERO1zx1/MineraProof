use aes::Aes128;
use cmac::{Cmac, KeyInit, Mac};

use super::ApiError;

const SV2_PREFIX: [u8; 6] = [0x3C, 0xC3, 0x00, 0x01, 0x00, 0x80];

pub(crate) fn verify_plain_sdm(
    file_read_key: &[u8; 16],
    uid: &[u8; 7],
    counter_le: &[u8; 3],
    mac_input: &[u8],
    received_truncated: &[u8; 8],
) -> Result<(), ApiError> {
    let expected = calculate_plain_sdm(file_read_key, uid, counter_le, mac_input)?;
    if !bool::from(subtle::ConstantTimeEq::ct_eq(
        expected.as_slice(),
        received_truncated.as_slice(),
    )) {
        return Err(ApiError::unprocessable("NTAG_SDM_INVALID_CMAC"));
    }
    Ok(())
}

fn calculate_plain_sdm(
    file_read_key: &[u8; 16],
    uid: &[u8; 7],
    counter_le: &[u8; 3],
    mac_input: &[u8],
) -> Result<[u8; 8], ApiError> {
    let mut sv2 = [0u8; 16];
    sv2[..6].copy_from_slice(&SV2_PREFIX);
    sv2[6..13].copy_from_slice(uid);
    sv2[13..].copy_from_slice(counter_le);
    let session_key = aes_cmac(file_read_key, &sv2)?;
    let full = aes_cmac(&session_key, mac_input)?;
    let mut truncated = [0u8; 8];
    for (target, source) in truncated.iter_mut().zip(full.iter().skip(1).step_by(2)) {
        *target = *source;
    }
    Ok(truncated)
}

fn aes_cmac(key: &[u8; 16], input: &[u8]) -> Result<[u8; 16], ApiError> {
    let mut mac = Cmac::<Aes128>::new_from_slice(key).map_err(ApiError::internal)?;
    mac.update(input);
    Ok(mac.finalize().into_bytes().into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_nxp_an12196_truncated_mac_vector() {
        let key = [0u8; 16];
        let uid: [u8; 7] = hex::decode("04958CAA5C5E80").unwrap().try_into().unwrap();
        let ctr: [u8; 3] = hex::decode("080000").unwrap().try_into().unwrap();
        let input = b"CEE9A53E3E463EF1F459635736738962&cmac=";
        assert_eq!(
            hex::encode_upper(calculate_plain_sdm(&key, &uid, &ctr, input).unwrap()),
            "ECC1E7F6C6C73BF6"
        );
    }
}
