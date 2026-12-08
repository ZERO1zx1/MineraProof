-- 0004_immutable_audit_chain.sql
-- Append-only SHA-256 audit chain. UPDATE/DELETE/TRUNCATE are blocked at the
-- database level by triggers; the application additionally serialises writers
-- with pg_advisory_xact_lock(hashtext(chain_id)).

CREATE TABLE IF NOT EXISTS audit_logs (
    chain_id TEXT NOT NULL,
    seq BIGINT NOT NULL CHECK (seq > 0),
    actor_passport_id UUID REFERENCES passports(id) ON DELETE SET NULL,
    actor_role TEXT,
    event_type TEXT NOT NULL,
    entity_ref TEXT,
    payload_hash CHAR(64) NOT NULL,
    prev_hash CHAR(64) NOT NULL,
    curr_hash CHAR(64) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (chain_id, seq),
    CONSTRAINT audit_logs_payload_hash_hex CHECK (payload_hash ~ '^[0-9a-f]{64}$'),
    CONSTRAINT audit_logs_prev_hash_hex CHECK (prev_hash ~ '^[0-9a-f]{64}$'),
    CONSTRAINT audit_logs_curr_hash_hex CHECK (curr_hash ~ '^[0-9a-f]{64}$')
);

CREATE INDEX IF NOT EXISTS idx_audit_logs_entity_ref ON audit_logs(entity_ref);
CREATE INDEX IF NOT EXISTS idx_audit_logs_created_at ON audit_logs(created_at);
CREATE INDEX IF NOT EXISTS idx_audit_logs_event_type ON audit_logs(event_type);

CREATE OR REPLACE FUNCTION prevent_audit_mutation()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    RAISE EXCEPTION 'audit_logs is append-only: % is forbidden', TG_OP;
END;
$$;

DROP TRIGGER IF EXISTS audit_logs_no_update ON audit_logs;
CREATE TRIGGER audit_logs_no_update
BEFORE UPDATE ON audit_logs
FOR EACH ROW EXECUTE FUNCTION prevent_audit_mutation();

DROP TRIGGER IF EXISTS audit_logs_no_delete ON audit_logs;
CREATE TRIGGER audit_logs_no_delete
BEFORE DELETE ON audit_logs
FOR EACH ROW EXECUTE FUNCTION prevent_audit_mutation();

DROP TRIGGER IF EXISTS audit_logs_no_truncate ON audit_logs;
CREATE TRIGGER audit_logs_no_truncate
BEFORE TRUNCATE ON audit_logs
FOR EACH STATEMENT EXECUTE FUNCTION prevent_audit_mutation();

-- Privilege hardening (best effort; table owner can still be blocked by the
-- triggers above). The application role only needs INSERT + SELECT.
REVOKE UPDATE, DELETE, TRUNCATE ON audit_logs FROM PUBLIC;

-- Serialise writers on a chain for the duration of the transaction. This is
-- called by the application before computing seq/prev_hash.
CREATE OR REPLACE FUNCTION audit_chain_lock(p_chain_id TEXT)
RETURNS VOID
LANGUAGE plpgsql
AS $$
BEGIN
    PERFORM pg_advisory_xact_lock(hashtext(p_chain_id)::bigint);
END;
$$;

CREATE OR REPLACE FUNCTION audit_chain_head(p_chain_id TEXT)
RETURNS TABLE (seq BIGINT, curr_hash CHAR(64))
LANGUAGE sql
STABLE
AS $$
    SELECT a.seq, a.curr_hash
    FROM audit_logs a
    WHERE a.chain_id = p_chain_id
    ORDER BY a.seq DESC
    LIMIT 1;
$$;
