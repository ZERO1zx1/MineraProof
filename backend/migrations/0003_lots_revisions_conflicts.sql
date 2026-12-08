-- 0003_lots_revisions_conflicts.sql
-- Export lots, append-only revision history, conflict inbox and the
-- irreversible VOIDED guards. Business rules are enforced in PostgreSQL so a
-- buggy handler cannot silently rewrite history.

CREATE TABLE IF NOT EXISTS lots (
    id UUID PRIMARY KEY,
    lot_code TEXT NOT NULL UNIQUE,
    effective_revision INT NOT NULL DEFAULT -1 CHECK (effective_revision >= -1),
    status TEXT NOT NULL DEFAULT 'DRAFT' CHECK (status IN ('DRAFT','ACTIVE','HOLD','APPROVED','BLOCKED','VOIDED')),
    curr_hash CHAR(64) NOT NULL DEFAULT repeat('0', 64),
    net_wmt NUMERIC(12,3),
    truck_plate TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    voided_at TIMESTAMPTZ,
    voided_reason TEXT,
    CONSTRAINT lots_curr_hash_hex CHECK (curr_hash ~ '^[0-9a-f]{64}$')
);

CREATE INDEX IF NOT EXISTS idx_lots_status ON lots(status);
CREATE INDEX IF NOT EXISTS idx_lots_updated_at ON lots(updated_at);

CREATE OR REPLACE FUNCTION enforce_lot_transition()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    IF TG_OP = 'UPDATE' THEN
        -- VOIDED is terminal: no field may move it back to a live state.
        IF OLD.status = 'VOIDED' AND (
            NEW.status <> OLD.status
            OR NEW.curr_hash <> OLD.curr_hash
            OR NEW.effective_revision <> OLD.effective_revision
        ) THEN
            RAISE EXCEPTION 'LOT_VOIDED_IRREVERSIBLE';
        END IF;

        -- An approved lot can never be silently made ACTIVE again.
        IF OLD.status = 'APPROVED' AND NEW.status = 'ACTIVE' THEN
            RAISE EXCEPTION 'LOT_APPROVED_CANNOT_REACTIVATE';
        END IF;

        IF NEW.status <> OLD.status AND NOT (
            (OLD.status = 'DRAFT'    AND NEW.status IN ('ACTIVE','HOLD','BLOCKED','VOIDED')) OR
            (OLD.status = 'ACTIVE'   AND NEW.status IN ('HOLD','APPROVED','BLOCKED','VOIDED')) OR
            (OLD.status = 'HOLD'     AND NEW.status IN ('ACTIVE','APPROVED','BLOCKED','VOIDED')) OR
            (OLD.status = 'APPROVED' AND NEW.status IN ('HOLD','BLOCKED','VOIDED')) OR
            (OLD.status = 'BLOCKED'  AND NEW.status IN ('HOLD','VOIDED'))
        ) THEN
            RAISE EXCEPTION 'LOT_INVALID_TRANSITION % -> %', OLD.status, NEW.status;
        END IF;
    END IF;
    RETURN NEW;
END;
$$;

DROP TRIGGER IF EXISTS lots_enforce_transition ON lots;
CREATE TRIGGER lots_enforce_transition
BEFORE UPDATE ON lots
FOR EACH ROW EXECUTE FUNCTION enforce_lot_transition();

DROP TRIGGER IF EXISTS lots_touch_updated_at ON lots;
CREATE TRIGGER lots_touch_updated_at
BEFORE UPDATE ON lots
FOR EACH ROW EXECUTE FUNCTION touch_updated_at();

CREATE TABLE IF NOT EXISTS lot_revisions (
    id UUID PRIMARY KEY,
    lot_id UUID NOT NULL REFERENCES lots(id) ON DELETE RESTRICT,
    rev_no INT NOT NULL CHECK (rev_no >= 0),
    parent_hash CHAR(64) NOT NULL DEFAULT repeat('0', 64),
    rev_hash CHAR(64) NOT NULL,
    pdf_sha256 CHAR(64) NOT NULL,
    pdf_bytes BIGINT NOT NULL DEFAULT 0 CHECK (pdf_bytes >= 0),
    eof_clean BOOLEAN NOT NULL DEFAULT TRUE,
    payload_jcs JSONB NOT NULL DEFAULT '{}'::jsonb,
    signer_passport_id UUID REFERENCES passports(id) ON DELETE SET NULL,
    device_sig BYTEA,
    idempotency_key UUID UNIQUE,
    recorded_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(lot_id, rev_no),
    CONSTRAINT lot_revisions_sha_hex CHECK (pdf_sha256 ~ '^[0-9a-f]{64}$'),
    CONSTRAINT lot_revisions_rev_hash_hex CHECK (rev_hash ~ '^[0-9a-f]{64}$'),
    CONSTRAINT lot_revisions_parent_hash_hex CHECK (parent_hash ~ '^[0-9a-f]{64}$')
);

CREATE INDEX IF NOT EXISTS idx_lot_revisions_lot_id ON lot_revisions(lot_id);
CREATE INDEX IF NOT EXISTS idx_lot_revisions_sha256 ON lot_revisions(pdf_sha256);
CREATE INDEX IF NOT EXISTS idx_lot_revisions_rev_hash ON lot_revisions(rev_hash);

-- Revision rows are an append-only ledger.
CREATE OR REPLACE FUNCTION reject_lot_revision_mutation()
RETURNS trigger
LANGUAGE plpgsql
AS $$
BEGIN
    RAISE EXCEPTION 'lot_revisions is append-only: % is forbidden', TG_OP;
END;
$$;

DROP TRIGGER IF EXISTS lot_revisions_no_update ON lot_revisions;
CREATE TRIGGER lot_revisions_no_update
BEFORE UPDATE ON lot_revisions
FOR EACH ROW EXECUTE FUNCTION reject_lot_revision_mutation();

DROP TRIGGER IF EXISTS lot_revisions_no_delete ON lot_revisions;
CREATE TRIGGER lot_revisions_no_delete
BEFORE DELETE ON lot_revisions
FOR EACH ROW EXECUTE FUNCTION reject_lot_revision_mutation();

-- A VOIDED lot cannot receive new revisions either.
CREATE OR REPLACE FUNCTION reject_revision_for_voided_lot()
RETURNS trigger
LANGUAGE plpgsql
AS $$
DECLARE
    lot_status TEXT;
BEGIN
    SELECT status INTO lot_status FROM lots WHERE id = NEW.lot_id;
    IF lot_status = 'VOIDED' THEN
        RAISE EXCEPTION 'LOT_VOIDED_IRREVERSIBLE';
    END IF;
    RETURN NEW;
END;
$$;

DROP TRIGGER IF EXISTS lot_revisions_void_guard ON lot_revisions;
CREATE TRIGGER lot_revisions_void_guard
BEFORE INSERT ON lot_revisions
FOR EACH ROW EXECUTE FUNCTION reject_revision_for_voided_lot();

CREATE TABLE IF NOT EXISTS sync_conflicts (
    id UUID PRIMARY KEY,
    lot_code TEXT NOT NULL,
    passport_id UUID REFERENCES passports(id) ON DELETE SET NULL,
    expected_parent_hash CHAR(64),
    server_head_hash CHAR(64),
    rejected_payload JSONB NOT NULL DEFAULT '{}'::jsonb,
    resolution TEXT,
    resolution_note TEXT,
    resolved_by UUID REFERENCES passports(id) ON DELETE SET NULL,
    resolved_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_sync_conflicts_lot_code ON sync_conflicts(lot_code);
CREATE INDEX IF NOT EXISTS idx_sync_conflicts_unresolved ON sync_conflicts(created_at) WHERE resolved_at IS NULL;
