-- 0002_sessions_and_challenges.sql
-- Active-device registry, refresh-token rotation history and the 60 second
-- anti-quishing remote-login challenge FSM.

CREATE TABLE IF NOT EXISTS sessions (
    id UUID PRIMARY KEY,
    passport_id UUID NOT NULL REFERENCES passports(id) ON DELETE CASCADE,
    client_type TEXT NOT NULL CHECK (client_type IN ('DESKTOP', 'MOBILE', 'WEB')),
    device_label TEXT NOT NULL DEFAULT '',
    refresh_hash BYTEA NOT NULL UNIQUE,
    expires_at TIMESTAMPTZ NOT NULL,
    revoked_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    last_seen_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_sessions_passport_id ON sessions(passport_id);
CREATE INDEX IF NOT EXISTS idx_sessions_expires_at ON sessions(expires_at);
CREATE INDEX IF NOT EXISTS idx_sessions_active ON sessions(passport_id) WHERE revoked_at IS NULL;

-- Every issued refresh token is retained (hashed) so that reuse of an already
-- rotated token can be detected and escalated to a full session revocation.
CREATE TABLE IF NOT EXISTS refresh_tokens (
    token_hash BYTEA PRIMARY KEY,
    session_id UUID NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    rotated_at TIMESTAMPTZ,
    revoked_at TIMESTAMPTZ,
    CONSTRAINT refresh_tokens_hash_len CHECK (octet_length(token_hash) = 32)
);

CREATE INDEX IF NOT EXISTS idx_refresh_tokens_session ON refresh_tokens(session_id);

CREATE TABLE IF NOT EXISTS login_challenges (
    jti UUID PRIMARY KEY,
    target_client TEXT NOT NULL DEFAULT 'DESKTOP' CHECK (target_client IN ('DESKTOP', 'WEB')),
    desktop_fp TEXT,
    match_code CHAR(3) NOT NULL CHECK (match_code ~ '^[0-9]{3}$'),
    nonce BYTEA NOT NULL,
    state TEXT NOT NULL DEFAULT 'PENDING' CHECK (state IN ('PENDING','APPROVED','CONSUMED','EXPIRED','DENIED')),
    ticket_hash BYTEA,
    passport_id UUID REFERENCES passports(id) ON DELETE SET NULL,
    expires_at TIMESTAMPTZ NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    approved_at TIMESTAMPTZ,
    consumed_at TIMESTAMPTZ,
    CONSTRAINT login_challenges_nonce_len CHECK (octet_length(nonce) = 16),
    CONSTRAINT login_challenges_ticket_hash_len CHECK (ticket_hash IS NULL OR octet_length(ticket_hash) = 32)
);

CREATE INDEX IF NOT EXISTS idx_login_challenges_state_expires ON login_challenges(state, expires_at);
CREATE INDEX IF NOT EXISTS idx_login_challenges_ticket_hash ON login_challenges(ticket_hash);

-- Invite tokens are the out-of-band bootstrap secret for mobile passport
-- binding. Only the SHA-256 hash is stored; the cleartext is returned once.
CREATE TABLE IF NOT EXISTS invite_tokens (
    id UUID PRIMARY KEY,
    org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE CASCADE,
    passport_id UUID NOT NULL REFERENCES passports(id) ON DELETE CASCADE,
    token_hash BYTEA NOT NULL UNIQUE,
    expires_at TIMESTAMPTZ NOT NULL,
    used_at TIMESTAMPTZ,
    created_by UUID REFERENCES passports(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT invite_tokens_hash_len CHECK (octet_length(token_hash) = 32)
);

CREATE INDEX IF NOT EXISTS idx_invite_tokens_passport ON invite_tokens(passport_id);
