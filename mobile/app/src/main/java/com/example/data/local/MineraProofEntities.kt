package com.example.data.local

import androidx.room.ColumnInfo
import androidx.room.Entity
import androidx.room.PrimaryKey

object OutboxState {
    const val PENDING = "PENDING"
    const val IN_FLIGHT = "IN_FLIGHT"
    const val SYNCED = "SYNCED"
    const val CONFLICT = "CONFLICT"
    const val DEAD_LETTER = "DEAD_LETTER"
}

object PassportRole {
    const val OPERATOR = "OPERATOR"
    const val DRIVER = "DRIVER"
    const val INSPECTOR = "INSPECTOR"
}

/**
 * Local verified passport cache backing the 3D Employee Card, offline QR, and HCE.
 */
@Entity(tableName = "local_passport")
data class LocalPassportEntity(
    @PrimaryKey
    @ColumnInfo(name = "passport_id")
    val passportId: String,
    @ColumnInfo(name = "full_name")
    val fullName: String,
    @ColumnInfo(name = "org_pubkey")
    val orgPubkey: String,
    @ColumnInfo(name = "role")
    val role: String,
    @ColumnInfo(name = "contract_no")
    val contractNo: String,
    @ColumnInfo(name = "nfc_uid_hex")
    val nfcUidHex: String,
    @ColumnInfo(name = "nfc_last_ctr")
    val nfcLastCtr: Int,
    @ColumnInfo(name = "cert_cbor")
    val certCbor: String,
    @ColumnInfo(name = "status")
    val status: String,
    @ColumnInfo(name = "synced_at")
    val syncedAtUtcMs: Long,
    @ColumnInfo(name = "is_offline_bound")
    val isOfflineBound: Boolean = false
)

/**
 * FIFO Offline Outbox Queue ensuring zero data loss and zero silent overwrite.
 * Transitions: PENDING -> IN_FLIGHT -> SYNCED / CONFLICT / DEAD_LETTER
 */
@Entity(tableName = "outbox_queue")
data class OutboxEventEntity(
    @PrimaryKey
    @ColumnInfo(name = "idempotency_key")
    val idempotencyKey: String,
    @ColumnInfo(name = "entity_id")
    val entityId: String,
    @ColumnInfo(name = "lot_code")
    val lotCode: String,
    @ColumnInfo(name = "parent_hash")
    val parentHash: String,
    @ColumnInfo(name = "curr_hash")
    val currHash: String,
    @ColumnInfo(name = "event_type")
    val eventType: String,
    @ColumnInfo(name = "payload_jcs")
    val payloadJcs: String,
    @ColumnInfo(name = "device_sig")
    val deviceSig: String,
    @ColumnInfo(name = "state")
    val state: String,
    @ColumnInfo(name = "retry_count")
    val retryCount: Int = 0,
    @ColumnInfo(name = "next_retry_at")
    val nextRetryAtMs: Long = 0L,
    @ColumnInfo(name = "server_head_hash")
    val serverHeadHash: String? = null,
    @ColumnInfo(name = "conflict_reason")
    val conflictReason: String? = null,
    @ColumnInfo(name = "clock_flagged")
    val clockFlagged: Boolean = false,
    @ColumnInfo(name = "created_at_ms")
    val createdAtMs: Long
)

/**
 * Signed GPS route checkpoints written by GpsForegroundService (10s / 25m).
 */
@Entity(tableName = "gps_checkpoints")
data class GpsCheckpointEntity(
    @PrimaryKey(autoGenerate = true)
    @ColumnInfo(name = "seq")
    val seq: Long = 0L,
    @ColumnInfo(name = "lot_code")
    val lotCode: String,
    @ColumnInfo(name = "lat")
    val lat: Double,
    @ColumnInfo(name = "lon")
    val lon: Double,
    @ColumnInfo(name = "accuracy_m")
    val accuracyM: Float,
    @ColumnInfo(name = "speed_mps")
    val speedMps: Float,
    @ColumnInfo(name = "recorded_at_utc")
    val recordedAtUtcMs: Long,
    @ColumnInfo(name = "device_sig")
    val deviceSig: String,
    @ColumnInfo(name = "synced")
    val synced: Boolean = false
)

/**
 * Local Certificate Revocation List (CRL) cache for offline verification in remote mine zones.
 */
@Entity(tableName = "revocation_cache")
data class RevocationEntryEntity(
    @PrimaryKey
    @ColumnInfo(name = "passport_id")
    val passportId: String,
    @ColumnInfo(name = "revoked_at")
    val revokedAtUtcMs: Long,
    @ColumnInfo(name = "crl_version")
    val crlVersion: Long,
    @ColumnInfo(name = "reason")
    val reason: String = "REVOKED"
)
