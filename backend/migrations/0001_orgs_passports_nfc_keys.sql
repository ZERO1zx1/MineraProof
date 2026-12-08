-- 0001_orgs_passports_nfc_keys.sql
-- Organizations, employee passports and NTAG 424 DNA SDM keys.
-- Only wrapped key material is ever stored; plaintext keys live in RAM only.

CREATE EXTENSION IF NOT EXISTS pgcrypto;

CREATE TABLE IF NOT EXISTS organizations (
    id UUID PRIMARY KEY,
    name TEXT NOT NULL,
    org_pubkey BYTEA NOT NULL,
    private_ca_fp TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT organizations_pubkey_len CHECK (octet_length(org_pubkey) = 32)
);

CREATE TABLE IF NOT EXISTS passports (
    id UUID PRIMARY KEY,
    org_id UUID NOT NULL REFERENCES organizations(id) ON DELETE RESTRICT,
    full_name TEXT NOT NULL,
    role TEXT NOT NULL CHECK (role IN (
        'ADMIN', 'SECURITY_ADMIN', 'LAB_AUDITOR', 'WEIGHBRIDGE', 'CUSTOMS_BUYER', 'OPERATOR'
    )),
    contract_no TEXT NOT NULL UNIQUE,
    nfc_uid BYTEA UNIQUE,
    nfc_last_ctr BIGINT NOT NULL DEFAULT 0 CHECK (nfc_last_ctr >= 0),
    device_pubkey BYTEA UNIQUE,
    status TEXT NOT NULL DEFAULT 'ACTIVE' CHECK (status IN ('ACTIVE', 'REVOKED')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT passports_nfc_uid_len CHECK (nfc_uid IS NULL OR octet_length(nfc_uid) = 7),
    CONSTRAINT passports_device_pubkey_len CHECK (device_pubkey IS NULL OR octet_length(device_pubkey) = 32)
);

CREATE INDEX IF NOT EXISTS idx_passports_org_id ON passports(org_id);
CREATE INDEX IF NOT EXISTS idx_passports_status ON passports(status);

CREATE OR REPLACE FUNCTION touch_updated_at()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    NEW.updated_at = NOW();
    RETURN NEW;
END;
$$;

DROP TRIGGER IF EXISTS passports_touch_updated_at ON passports;
CREATE TRIGGER passports_touch_updated_at
BEFORE UPDATE ON passports
FOR EACH ROW EXECUTE FUNCTION touch_updated_at();

-- K_sdm is AES-256-GCM envelope-wrapped with KMS_KEK_SECRET. The nonce is a
-- separate column so the wrapped blob is self-contained per passport.
CREATE TABLE IF NOT EXISTS nfc_keys (
    passport_id UUID PRIMARY KEY REFERENCES passports(id) ON DELETE CASCADE,
    k_sdm_enc BYTEA NOT NULL,
    nonce BYTEA NOT NULL,
    key_version INT NOT NULL DEFAULT 1 CHECK (key_version > 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT nfc_keys_nonce_len CHECK (octet_length(nonce) = 12),
    CONSTRAINT nfc_keys_ciphertext_min CHECK (octet_length(k_sdm_enc) >= 32)
);
