package com.example.data.local

import androidx.room.Dao
import androidx.room.Insert
import androidx.room.OnConflictStrategy
import androidx.room.Query
import androidx.room.Transaction
import kotlinx.coroutines.flow.Flow

@Dao
interface MineraProofDao {

    // --- Local Passport ---
    @Query("SELECT * FROM local_passport LIMIT 1")
    fun observePassport(): Flow<LocalPassportEntity?>

    @Query("SELECT * FROM local_passport LIMIT 1")
    suspend fun getPassportOnce(): LocalPassportEntity?

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun upsertPassport(passport: LocalPassportEntity)

    @Query("UPDATE local_passport SET nfc_last_ctr = :newCounter WHERE passport_id = :passportId AND nfc_last_ctr < :newCounter")
    suspend fun advanceNfcCounter(passportId: String, newCounter: Int): Int

    @Query("DELETE FROM local_passport")
    suspend fun clearPassports()

    // --- Outbox Queue ---
    @Query("SELECT * FROM outbox_queue ORDER BY created_at_ms DESC")
    fun observeAllOutboxEvents(): Flow<List<OutboxEventEntity>>

    @Query("SELECT COUNT(*) FROM outbox_queue WHERE state IN ('PENDING', 'IN_FLIGHT')")
    fun observePendingCount(): Flow<Int>

    @Query("SELECT COUNT(*) FROM outbox_queue WHERE state = 'CONFLICT'")
    fun observeConflictCount(): Flow<Int>

    @Query("SELECT * FROM outbox_queue WHERE state = 'PENDING' AND next_retry_at <= :nowMs ORDER BY idempotency_key ASC LIMIT :limit")
    suspend fun getDuePendingBatch(nowMs: Long, limit: Int): List<OutboxEventEntity>

    @Query("SELECT curr_hash FROM outbox_queue WHERE entity_id = :entityId ORDER BY created_at_ms DESC LIMIT 1")
    suspend fun getLatestHashForEntity(entityId: String): String?

    @Insert(onConflict = OnConflictStrategy.ABORT)
    suspend fun insertOutboxEvent(event: OutboxEventEntity)

    @Query("UPDATE outbox_queue SET state = :state WHERE idempotency_key = :key")
    suspend fun updateOutboxState(key: String, state: String)

    @Query("UPDATE outbox_queue SET state = 'PENDING', retry_count = :retryCount, next_retry_at = :nextRetryAtMs WHERE idempotency_key = :key")
    suspend fun scheduleRetry(key: String, retryCount: Int, nextRetryAtMs: Long)

    @Query("UPDATE outbox_queue SET state = 'CONFLICT', server_head_hash = :serverHeadHash, conflict_reason = :reason WHERE idempotency_key = :key")
    suspend fun markConflict(key: String, serverHeadHash: String?, reason: String)

    @Query("UPDATE outbox_queue SET parent_hash = :newParentHash, curr_hash = :newCurrHash, device_sig = :newSig, state = 'PENDING', retry_count = 0, next_retry_at = 0, server_head_hash = NULL, conflict_reason = NULL WHERE idempotency_key = :key")
    suspend fun rebaseConflictEvent(key: String, newParentHash: String, newCurrHash: String, newSig: String)

    @Query("UPDATE outbox_queue SET state = 'DEAD_LETTER', conflict_reason = :reason WHERE idempotency_key = :key")
    suspend fun markDeadLetter(key: String, reason: String)

    // --- GPS Checkpoints ---
    @Query("SELECT * FROM gps_checkpoints ORDER BY seq DESC LIMIT 30")
    fun observeRecentGpsCheckpoints(): Flow<List<GpsCheckpointEntity>>

    @Query("SELECT COUNT(*) FROM gps_checkpoints")
    fun observeGpsCount(): Flow<Int>

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun insertGpsCheckpoint(checkpoint: GpsCheckpointEntity): Long

    @Query("UPDATE gps_checkpoints SET synced = 1 WHERE seq <= :maxSeq")
    suspend fun markGpsSyncedUpTo(maxSeq: Long)

    // --- Atomic Transaction: GPS Checkpoint + Signed Outbox Event ---
    @Transaction
    suspend fun recordGpsAndEnqueueOutbox(
        checkpoint: GpsCheckpointEntity,
        outboxEvent: OutboxEventEntity
    ) {
        insertGpsCheckpoint(checkpoint)
        insertOutboxEvent(outboxEvent)
    }

    // --- Offline CRL Revocation Cache ---
    @Query("SELECT * FROM revocation_cache ORDER BY revoked_at DESC")
    fun observeRevocationCache(): Flow<List<RevocationEntryEntity>>

    @Query("SELECT * FROM revocation_cache WHERE passport_id = :passportId LIMIT 1")
    suspend fun findRevocation(passportId: String): RevocationEntryEntity?

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun upsertRevocations(entries: List<RevocationEntryEntity>)
}
