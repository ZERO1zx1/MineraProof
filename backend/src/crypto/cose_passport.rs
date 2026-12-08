use crate::error::AppError;
use crate::middleware::rbac::Role;
use ciborium::value::Value;
use coset::iana::Algorithm;
use coset::{CborSerializable, CoseSign1, CoseSign1Builder, HeaderBuilder};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use uuid::Uuid;

/// Compact, offline-verifiable employee passport.
///
/// The COSE_Sign1 protected header carries `alg = EdDSA`. In the IANA COSE
/// registry EdDSA is `-8`; `-19` is ECDH-ES and cannot be used with Ed25519.
/// The payload is a six-element CBOR array so the whole envelope stays
/// comfortably below the 200-byte NTAG 424 NDEF budget:
///
/// ```text
/// [ version, passport_uuid, org_uuid, role, device_pubkey(32B), issued_at ]
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PassportClaims {
    pub passport_id: Uuid,
    pub org_id: Uuid,
    pub role: Role,
    pub device_pubkey: [u8; 32],
    pub issued_at: i64,
}

const PASSPORT_VERSION: i64 = 1;
const MAX_PASSPORT_BYTES: usize = 200;

pub fn issue_passport(signing: &SigningKey, claims: &PassportClaims) -> Result<Vec<u8>, AppError> {
    let payload = encode_payload(claims)?;

    let protected = HeaderBuilder::new().algorithm(Algorithm::EdDSA).build();

    let sign1 = CoseSign1Builder::new()
        .protected(protected)
        .payload(payload)
        .create_signature(&[], |tbs| signing.sign(tbs).to_bytes().to_vec())
        .build();

    let bytes = sign1
        .to_vec()
        .map_err(|e| AppError::internal(format!("cannot serialise COSE passport: {e}")))?;

    if bytes.len() > MAX_PASSPORT_BYTES {
        return Err(AppError::internal(format!(
            "COSE passport is {} bytes; the offline budget is {MAX_PASSPORT_BYTES}",
            bytes.len()
        )));
    }
    Ok(bytes)
}

pub fn verify_passport(verifying: &VerifyingKey, bytes: &[u8]) -> Result<PassportClaims, AppError> {
    let sign1 = CoseSign1::from_slice(bytes).map_err(|_| {
        AppError::unprocessable(
            "INVALID_COSE_PASSPORT",
            "passport is not a COSE_Sign1 envelope",
        )
    })?;

    let algorithm_ok = sign1
        .protected
        .header
        .alg
        .as_ref()
        .map(|alg| {
            matches!(
                alg,
                coset::RegisteredLabelWithPrivate::Assigned(Algorithm::EdDSA)
            )
        })
        .unwrap_or(false);
    if !algorithm_ok {
        return Err(AppError::unprocessable(
            "INVALID_COSE_ALGORITHM",
            "passport must be signed with COSE algorithm EdDSA (-8)",
        ));
    }

    sign1.verify_signature::<_, AppError>(&[], |signature, tbs| {
        let raw: [u8; 64] = signature.try_into().map_err(|_| {
            AppError::unprocessable("INVALID_COSE_SIGNATURE", "COSE signature must be 64 bytes")
        })?;
        verifying
            .verify_strict(tbs, &Signature::from_bytes(&raw))
            .map_err(|_| {
                AppError::unprocessable(
                    "INVALID_COSE_SIGNATURE",
                    "COSE passport signature failed strict Ed25519 verification",
                )
            })
    })?;

    let payload = sign1.payload.as_deref().ok_or_else(|| {
        AppError::unprocessable("INVALID_COSE_PASSPORT", "COSE passport has no payload")
    })?;
    decode_payload(payload)
}

fn encode_payload(claims: &PassportClaims) -> Result<Vec<u8>, AppError> {
    let value = Value::Array(vec![
        Value::Integer(PASSPORT_VERSION.into()),
        Value::Bytes(claims.passport_id.as_bytes().to_vec()),
        Value::Bytes(claims.org_id.as_bytes().to_vec()),
        Value::Text(claims.role.as_str().to_string()),
        Value::Bytes(claims.device_pubkey.to_vec()),
        Value::Integer(claims.issued_at.into()),
    ]);
    let mut out = Vec::new();
    ciborium::ser::into_writer(&value, &mut out)
        .map_err(|e| AppError::internal(format!("cannot encode COSE payload: {e}")))?;
    Ok(out)
}

fn decode_payload(payload: &[u8]) -> Result<PassportClaims, AppError> {
    let value: Value = ciborium::de::from_reader(payload).map_err(|_| {
        AppError::unprocessable("INVALID_COSE_PASSPORT", "COSE payload is not valid CBOR")
    })?;
    let items = match value {
        Value::Array(items) if items.len() == 6 => items,
        _ => {
            return Err(AppError::unprocessable(
                "INVALID_COSE_PASSPORT",
                "COSE payload must be a six-element array",
            ))
        }
    };

    let version = as_integer(&items[0])?;
    if version != PASSPORT_VERSION {
        return Err(AppError::unprocessable(
            "INVALID_COSE_VERSION",
            "unsupported COSE passport version",
        ));
    }

    let passport_id = Uuid::from_slice(as_bytes(&items[1])?).map_err(|_| {
        AppError::unprocessable("INVALID_COSE_PASSPORT", "passport id is not a UUID")
    })?;
    let org_id = Uuid::from_slice(as_bytes(&items[2])?).map_err(|_| {
        AppError::unprocessable("INVALID_COSE_PASSPORT", "organization id is not a UUID")
    })?;
    let role_text = match &items[3] {
        Value::Text(text) => text.clone(),
        _ => {
            return Err(AppError::unprocessable(
                "INVALID_COSE_PASSPORT",
                "role is not text",
            ))
        }
    };
    let role = Role::parse(&role_text)
        .ok_or_else(|| AppError::unprocessable("INVALID_COSE_PASSPORT", "unknown passport role"))?;
    let device_pubkey: [u8; 32] = as_bytes(&items[4])?.try_into().map_err(|_| {
        AppError::unprocessable(
            "INVALID_COSE_PASSPORT",
            "device public key must be 32 bytes",
        )
    })?;
    let issued_at = as_integer(&items[5])?;

    Ok(PassportClaims {
        passport_id,
        org_id,
        role,
        device_pubkey,
        issued_at,
    })
}

fn as_bytes(value: &Value) -> Result<&[u8], AppError> {
    value.as_bytes().map(Vec::as_slice).ok_or_else(|| {
        AppError::unprocessable("INVALID_COSE_PASSPORT", "expected a CBOR byte string")
    })
}

fn as_integer(value: &Value) -> Result<i64, AppError> {
    let int = value.as_integer().ok_or_else(|| {
        AppError::unprocessable("INVALID_COSE_PASSPORT", "expected a CBOR integer")
    })?;
    i64::try_from(int).map_err(|_| {
        AppError::unprocessable("INVALID_COSE_PASSPORT", "integer does not fit in i64")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::OsRng;

    fn claims() -> PassportClaims {
        PassportClaims {
            passport_id: Uuid::now_v7(),
            org_id: Uuid::now_v7(),
            role: Role::LabAuditor,
            device_pubkey: [9u8; 32],
            issued_at: 1_767_225_600,
        }
    }

    #[test]
    fn issues_under_200_bytes_and_verifies() {
        let key = SigningKey::generate(&mut OsRng);
        let expected = claims();
        let passport = issue_passport(&key, &expected).unwrap();
        assert!(
            passport.len() <= 200,
            "passport was {} bytes",
            passport.len()
        );
        let decoded = verify_passport(&key.verifying_key(), &passport).unwrap();
        assert_eq!(decoded, expected);
    }

    #[test]
    fn rejects_tampering_and_wrong_keys() {
        let key = SigningKey::generate(&mut OsRng);
        let mut passport = issue_passport(&key, &claims()).unwrap();
        let last = passport.len() - 1;
        passport[last] ^= 0x01;
        assert!(verify_passport(&key.verifying_key(), &passport).is_err());

        let other = SigningKey::generate(&mut OsRng);
        let good = issue_passport(&key, &claims()).unwrap();
        assert!(verify_passport(&other.verifying_key(), &good).is_err());
    }
}
