use chrono::{DateTime, Duration, Utc};
use mineraproof_trust_core::sha256_hex;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OtpError {
    Invalid,
    Expired,
    Locked,
    Consumed,
}

#[derive(Debug, Clone)]
pub struct OtpChallenge {
    code_hash: String,
    pub attempts: u8,
    pub expires_at: DateTime<Utc>,
    pub consumed_at: Option<DateTime<Utc>>,
}

impl OtpChallenge {
    pub fn new(code: &str, now: DateTime<Utc>) -> Self {
        assert!(code.len() == 6 && code.bytes().all(|byte| byte.is_ascii_digit()));
        Self {
            code_hash: sha256_hex(code.as_bytes()),
            attempts: 0,
            expires_at: now + Duration::minutes(5),
            consumed_at: None,
        }
    }

    pub fn verify(&mut self, candidate: &str, now: DateTime<Utc>) -> Result<(), OtpError> {
        if self.consumed_at.is_some() {
            return Err(OtpError::Consumed);
        }
        if now >= self.expires_at {
            return Err(OtpError::Expired);
        }
        if self.attempts >= 3 {
            return Err(OtpError::Locked);
        }
        if sha256_hex(candidate.as_bytes()) != self.code_hash {
            self.attempts += 1;
            return Err(if self.attempts >= 3 {
                OtpError::Locked
            } else {
                OtpError::Invalid
            });
        }
        self.consumed_at = Some(now);
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemoteError {
    Expired,
    Reused,
    FingerprintMismatch,
}

#[derive(Debug, Clone)]
pub struct RemoteSession {
    pub jti: Uuid,
    pub fingerprint: String,
    pub expires_at: DateTime<Utc>,
    pub consumed_at: Option<DateTime<Utc>>,
}

impl RemoteSession {
    pub fn new(fingerprint: String, now: DateTime<Utc>) -> Self {
        Self {
            jti: Uuid::new_v4(),
            fingerprint,
            expires_at: now + Duration::seconds(60),
            consumed_at: None,
        }
    }

    pub fn consume(&mut self, fingerprint: &str, now: DateTime<Utc>) -> Result<(), RemoteError> {
        if self.consumed_at.is_some() {
            return Err(RemoteError::Reused);
        }
        if now >= self.expires_at {
            return Err(RemoteError::Expired);
        }
        if fingerprint != self.fingerprint {
            return Err(RemoteError::FingerprintMismatch);
        }
        self.consumed_at = Some(now);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn otp_locks_after_three_attempts_without_oracle() {
        let now = Utc::now();
        let mut challenge = OtpChallenge::new("123456", now);
        assert_eq!(challenge.verify("000000", now), Err(OtpError::Invalid));
        assert_eq!(challenge.verify("000001", now), Err(OtpError::Invalid));
        assert_eq!(challenge.verify("000002", now), Err(OtpError::Locked));
        assert_eq!(challenge.verify("123456", now), Err(OtpError::Locked));
    }

    #[test]
    fn remote_challenge_is_single_use_and_sixty_seconds() {
        let now = Utc::now();
        let mut session = RemoteSession::new("fingerprint".into(), now);
        assert!(
            session
                .consume("fingerprint", now + Duration::seconds(59))
                .is_ok()
        );
        assert_eq!(
            session.consume("fingerprint", now + Duration::seconds(59)),
            Err(RemoteError::Reused)
        );
        let mut expired = RemoteSession::new("fingerprint".into(), now);
        assert_eq!(
            expired.consume("fingerprint", now + Duration::seconds(60)),
            Err(RemoteError::Expired)
        );
    }
}
