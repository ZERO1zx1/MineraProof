use crate::config::Config;
use crate::error::AppError;
use crate::middleware::rbac::Role;
use crate::state::AppState;
use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use chrono::Utc;
use ed25519_dalek::pkcs8::EncodePrivateKey;
use ed25519_dalek::SigningKey;
use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// JWT claims. The token is signed with Ed25519 (EdDSA) only. HS256 and
/// `alg: none` are rejected because `Validation` is pinned to `Algorithm::EdDSA`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    /// Passport id (UUID as a string).
    pub sub: String,
    /// Session id (UUID as a string).
    pub sid: String,
    /// Organization id (UUID as a string).
    pub org: String,
    /// Role at issue time; the extractor re-checks the live database value.
    pub role: String,
    pub client_type: String,
    pub iss: String,
    pub aud: String,
    pub iat: usize,
    pub exp: usize,
    #[serde(default)]
    pub jti: Option<String>,
}

/// Authenticated principal attached to a request after strict JWT validation
/// *and* an active-session check.
#[derive(Debug, Clone)]
pub struct AuthUser {
    pub passport_id: Uuid,
    pub session_id: Uuid,
    pub org_id: Uuid,
    pub role: Role,
    pub client_type: String,
    pub claims: Claims,
}

impl AuthUser {
    pub fn is_mobile(&self) -> bool {
        self.client_type == "MOBILE"
    }
}

#[derive(Debug, sqlx::FromRow)]
struct SessionCheckRow {
    revoked_at: Option<chrono::DateTime<Utc>>,
    expires_at: chrono::DateTime<Utc>,
    passport_status: String,
    role: String,
    org_id: Uuid,
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let header = parts
            .headers
            .get(http::header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .ok_or_else(|| {
                AppError::unauthorized("AUTH_REQUIRED", "missing Authorization header")
            })?;
        let token = header.strip_prefix("Bearer ").ok_or_else(|| {
            AppError::unauthorized("INVALID_AUTH_SCHEME", "Authorization must use Bearer")
        })?;

        let claims = decode_claims(token, state)?;
        let session_id = Uuid::parse_str(&claims.sid)
            .map_err(|_| AppError::unauthorized("INVALID_SESSION_ID", "malformed session id"))?;
        let passport_id = Uuid::parse_str(&claims.sub)
            .map_err(|_| AppError::unauthorized("INVALID_SUBJECT", "malformed passport id"))?;

        let row = sqlx::query_as::<_, SessionCheckRow>(
            r#"
            SELECT s.revoked_at,
                   s.expires_at,
                   p.status AS passport_status,
                   p.role,
                   p.org_id
            FROM sessions s
            JOIN passports p ON p.id = s.passport_id
            WHERE s.id = $1 AND s.passport_id = $2
            "#,
        )
        .bind(session_id)
        .bind(passport_id)
        .fetch_optional(&state.db)
        .await?
        .ok_or_else(|| AppError::unauthorized("SESSION_NOT_FOUND", "session does not exist"))?;

        if row.revoked_at.is_some() || row.expires_at <= Utc::now() {
            return Err(AppError::unauthorized(
                "SESSION_REVOKED",
                "session has been revoked or has expired",
            ));
        }
        if row.passport_status != "ACTIVE" {
            return Err(AppError::forbidden(
                "PASSPORT_REVOKED",
                "passport is no longer active",
            ));
        }
        let role = Role::parse(&row.role)
            .ok_or_else(|| AppError::forbidden("ROLE_UNKNOWN", "passport has an unknown role"))?;

        Ok(AuthUser {
            passport_id,
            session_id,
            org_id: row.org_id,
            role,
            client_type: claims.client_type.clone(),
            claims,
        })
    }
}

/// Build the EdDSA encoding key from the 32-byte Ed25519 seed.
pub fn encoding_key(seed: &[u8; 32]) -> EncodingKey {
    let signing = SigningKey::from_bytes(seed);
    let der = signing
        .to_pkcs8_der()
        .expect("Ed25519 seed always produces a PKCS#8 key");
    EncodingKey::from_ed_der(der.as_bytes())
}

/// Build the EdDSA decoding key from the matching public key.
///
/// `jsonwebtoken` hands Ed25519 verification to *ring*, which expects the raw
/// 32-byte public key (not a SubjectPublicKeyInfo wrapper), so the bytes are
/// passed through directly.
pub fn decoding_key(signing: &SigningKey) -> DecodingKey {
    DecodingKey::from_ed_der(&signing.verifying_key().to_bytes())
}

/// Validation pinned to EdDSA. `jsonwebtoken` rejects every other algorithm
/// (including `none`) before the signature is even considered.
pub fn validation(cfg: &Config) -> Validation {
    let mut validation = Validation::new(Algorithm::EdDSA);
    validation.set_issuer(&[cfg.jwt_issuer.clone()]);
    validation.set_audience(&[cfg.jwt_audience.clone()]);
    validation.validate_exp = true;
    validation.validate_nbf = false;
    validation.leeway = 5;
    validation
}

pub fn issue_access_token(
    encoding: &EncodingKey,
    cfg: &Config,
    passport_id: Uuid,
    session_id: Uuid,
    org_id: Uuid,
    role: Role,
    client_type: &str,
) -> Result<(String, i64), AppError> {
    let now = Utc::now().timestamp();
    let exp = now + cfg.access_token_ttl_secs;
    let claims = Claims {
        sub: passport_id.to_string(),
        sid: session_id.to_string(),
        org: org_id.to_string(),
        role: role.as_str().to_string(),
        client_type: client_type.to_string(),
        iss: cfg.jwt_issuer.clone(),
        aud: cfg.jwt_audience.clone(),
        iat: now as usize,
        exp: exp as usize,
        jti: Some(Uuid::now_v7().to_string()),
    };

    let mut header = Header::new(Algorithm::EdDSA);
    header.typ = Some("JWT".to_string());

    let token = encode(&header, &claims, encoding)
        .map_err(|e| AppError::internal(format!("failed to sign access token: {e}")))?;
    Ok((token, exp))
}

pub fn decode_token(
    token: &str,
    decoding: &DecodingKey,
    validation: &Validation,
) -> Result<Claims, AppError> {
    let data = decode::<Claims>(token, decoding, validation).map_err(|_| {
        AppError::unauthorized("INVALID_TOKEN", "access token is invalid or expired")
    })?;
    Ok(data.claims)
}

pub fn decode_claims(token: &str, state: &AppState) -> Result<Claims, AppError> {
    decode_token(token, &state.jwt_decoding, &state.jwt_validation)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jsonwebtoken::EncodingKey as JwtEncodingKey;

    fn cfg() -> Config {
        Config::for_test("postgres://unused", [0x11; 32], [0x22; 32])
    }

    #[test]
    fn eddsa_roundtrip() {
        let signing = SigningKey::from_bytes(&[0x23; 32]);
        let enc = encoding_key(&[0x23; 32]);
        let dec = decoding_key(&signing);
        let val = validation(&cfg());
        let (token, _) = issue_access_token(
            &enc,
            &cfg(),
            Uuid::now_v7(),
            Uuid::now_v7(),
            Uuid::now_v7(),
            Role::LabAuditor,
            "DESKTOP",
        )
        .unwrap();
        let claims = decode_token(&token, &dec, &val).unwrap();
        assert_eq!(claims.role, "LAB_AUDITOR");
    }

    #[test]
    fn hs256_is_rejected() {
        let enc = JwtEncodingKey::from_secret(b"not-the-ed25519-key");
        let claims = Claims {
            sub: Uuid::now_v7().to_string(),
            sid: Uuid::now_v7().to_string(),
            org: Uuid::now_v7().to_string(),
            role: "ADMIN".into(),
            client_type: "WEB".into(),
            iss: cfg().jwt_issuer,
            aud: cfg().jwt_audience,
            iat: Utc::now().timestamp() as usize,
            exp: (Utc::now().timestamp() + 600) as usize,
            jti: None,
        };
        let token = encode(&Header::new(Algorithm::HS256), &claims, &enc).unwrap();
        let signing = SigningKey::from_bytes(&[0x23; 32]);
        assert!(decode_token(&token, &decoding_key(&signing), &validation(&cfg())).is_err());
    }

    #[test]
    fn alg_none_is_rejected() {
        // {"alg":"none","typ":"JWT"} . {"sub":"x"} .
        let token = "eyJhbGciOiJub25lIiwidHlwIjoiSldUIn0.eyJzdWIiOiJ4In0.";
        let signing = SigningKey::from_bytes(&[0x23; 32]);
        assert!(decode_token(token, &decoding_key(&signing), &validation(&cfg())).is_err());
    }
}
