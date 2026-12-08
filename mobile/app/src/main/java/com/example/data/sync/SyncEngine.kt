package com.example.data.sync

import com.example.core.config.AppConfig
import com.example.core.crypto.JcsCanonicalizer
import com.example.core.crypto.StrongBoxKeyManager
import com.example.core.crypto.UuidV7
import com.example.core.security.ClockDriftGuard
import com.example.core.security.ClockDriftStatus
import com.example.data.local.AppPreferences
import com.example.data.local.MineraProofDao
import com.example.data.local.OutboxEventEntity
import com.example.data.local.OutboxState
import com.example.data.local.RevocationEntryEntity
import com.example.data.remote.MineraProofApiFactory
import com.example.data.remote.SyncEventDto
import com.example.data.remote.SyncPushRequest
import com.example.data.remote.UtcTimestampCodec
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlin.math.min
import kotlin.random.Random

/**
 * Offline-First Outbox Sync State Machine:
 * - FIFO batch push (max 50 items per request) with Idempotency-Key
 * - Exponential backoff with jitter (1s -> 2s -> 4s -> 8s -> 16s -> 32s -> max 60s)
 * - Strict 409 SYNC_CONFLICT handling (never silent Last-Write-Wins)
 * - Delta & offline CRL pull + /health server_utc clock-drift check
 */
class SyncEngine(
    private val dao: MineraProofDao,
    private val prefs: AppPreferences,
    private val keyManager: StrongBoxKeyManager
) {
    data class SyncSummary(
        val backendReachable: Boolean,
        val syncedCount: Int,
        val conflictCount: Int,
        val deferredCount: Int,
        val crlUpdatedCount: Int,
        val clockDriftStatus: ClockDriftStatus?,
        val message: String
    )

    companion object {
        private const val MAX_RETRY_ATTEMPTS = 8

        /**
         * Exponential backoff: 1s -> 2s -> 4s -> 8s -> 16s -> 32s -> 60s cap + up to 20% jitter.
         */
        fun computeBackoffDelayMs(retryCount: Int, jitterFraction: Double = Random.nextDouble(0.0, 0.2)): Long {
            val baseSec = min(60, 1 shl retryCount.coerceIn(0, 6))
            val baseMs = baseSec * 1000L
            return baseMs + (baseMs * jitterFraction).toLong()
        }
    }

    suspend fun checkHealthAndClockDrift(): Result<ClockDriftStatus> = withContext(Dispatchers.IO) {
        try {
            val baseUrl = prefs.getApiBaseUrlOnce()
            val api = MineraProofApiFactory.create(baseUrl)
            val response = api.getHealth()
            if (response.isSuccessful && response.body() != null) {
                val body = response.body()!!
                val drift = ClockDriftGuard.evaluate(body.serverUtcMs)
                prefs.setClockDrift(drift)
                Result.success(drift)
            } else {
                Result.failure(IllegalStateException("Сервер хариу өгсөнгүй (${response.code()})"))
            }
        } catch (e: Exception) {
            Result.failure(e)
        }
    }

    suspend fun runSyncCycle(): SyncSummary = withContext(Dispatchers.IO) {
        val baseUrl = prefs.getApiBaseUrlOnce()
        val api = MineraProofApiFactory.create(baseUrl)
        val nowMs = System.currentTimeMillis()

        // 1. Check /api/v1/health & clock drift first
        val clockStatus = try {
            val healthResp = api.getHealth()
            if (healthResp.isSuccessful && healthResp.body() != null) {
                ClockDriftGuard.evaluate(healthResp.body()!!.serverUtcMs).also {
                    prefs.setClockDrift(it)
                }
            } else null
        } catch (_: Exception) {
            null
        }

        if (clockStatus == null) {
            return@withContext SyncSummary(
                backendReachable = false,
                syncedCount = 0,
                conflictCount = 0,
                deferredCount = 0,
                crlUpdatedCount = 0,
                clockDriftStatus = null,
                message = "Дотоод сервер ($baseUrl) холбогдоогүй — оффлайн дараалалд хадгалагдсан"
            )
        }

        val token = prefs.getAccessToken()
        val bearer = if (!token.isNullOrBlank()) "Bearer $token" else ""

        // 2. Fetch FIFO batch (up to 50 due PENDING events)
        val batch = dao.getDuePendingBatch(nowMs = nowMs, limit = AppConfig.SYNC_BATCH_SIZE)
        var syncedCount = 0
        var conflictCount = 0
        var voidedCount = 0
        var deferredCount = 0

        if (batch.isNotEmpty()) {
            batch.forEach { dao.updateOutboxState(it.idempotencyKey, OutboxState.IN_FLIGHT) }
            try {
                val pushReq = SyncPushRequest(
                    events = batch.map { entity ->
                        SyncEventDto(
                            idempotencyKey = entity.idempotencyKey,
                            entityId = entity.entityId,
                            lotCode = entity.lotCode,
                            parentHash = entity.parentHash,
                            currHash = entity.currHash,
                            eventType = entity.eventType,
                            payloadJcs = entity.payloadJcs,
                            deviceSig = entity.deviceSig,
                            recordedAt = UtcTimestampCodec.formatIsoUtc(entity.createdAtMs),
                            clockFlagged = entity.clockFlagged
                        )
                    }
                )
                val resp = api.pushSyncBatch(
                    bearer = bearer,
                    batchIdempotencyKey = UuidV7.generate(),
                    request = pushReq
                )

                when {
                    resp.isSuccessful && resp.body() != null -> {
                        val body = resp.body()!!
                        val acceptedSet = body.accepted.toSet()
                        val conflictMap = body.conflicts.associateBy { it.idempotencyKey }

                        for (item in batch) {
                            when {
                                acceptedSet.contains(item.idempotencyKey) -> {
                                    dao.updateOutboxState(item.idempotencyKey, OutboxState.SYNCED)
                                    syncedCount++
                                }
                                conflictMap.containsKey(item.idempotencyKey) -> {
                                    val detail = conflictMap[item.idempotencyKey]!!
                                    if (detail.errorCode.equals(
                                            com.example.data.remote.BackendErrorCode.LOT_VOIDED_IRREVERSIBLE,
                                            ignoreCase = true
                                        )
                                    ) {
                                        dao.markDeadLetter(
                                            key = item.idempotencyKey,
                                            reason = detail.reason
                                                ?: "409 LOT_VOIDED_IRREVERSIBLE: Хүчингүй болсон багц — өөрчлөх боломжгүй"
                                        )
                                        voidedCount++
                                    } else {
                                        dao.markConflict(
                                            key = item.idempotencyKey,
                                            serverHeadHash = detail.serverHeadHash,
                                            reason = detail.reason ?: "409 SYNC_CONFLICT: parent_hash зөрүүтэй"
                                        )
                                        conflictCount++
                                    }
                                }
                                else -> {
                                    scheduleWithBackoff(item, nowMs)
                                    deferredCount++
                                }
                            }
                        }
                    }

                    resp.code() == 409 -> {
                        val parsedErr = com.example.data.remote.BackendErrorParser.parse(
                            httpStatus = 409,
                            rawBody = resp.errorBody()?.string()
                        )
                        for (item in batch) {
                            if (parsedErr.isLotVoidedIrreversible) {
                                dao.markDeadLetter(
                                    key = item.idempotencyKey,
                                    reason = parsedErr.message
                                        ?: "409 LOT_VOIDED_IRREVERSIBLE: Хүчингүй болсон багц — өөрчлөх боломжгүй"
                                )
                                voidedCount++
                            } else {
                                dao.markConflict(
                                    key = item.idempotencyKey,
                                    serverHeadHash = parsedErr.serverHeadHash,
                                    reason = parsedErr.message
                                        ?: "409 SYNC_CONFLICT: Сервер дээрх хэш өөрчлөгдсөн"
                                )
                                conflictCount++
                            }
                        }
                    }

                    else -> {
                        for (item in batch) {
                            scheduleWithBackoff(item, nowMs)
                            deferredCount++
                        }
                    }
                }
            } catch (_: Exception) {
                for (item in batch) {
                    scheduleWithBackoff(item, nowMs)
                    deferredCount++
                }
            }
        }

        // 3. Pull delta & CRL revocation cache
        var crlCount = 0
        try {
            val cursor = prefs.getSyncCursor()
            val pullResp = api.pullSyncDelta(bearer = bearer, cursor = cursor)
            if (pullResp.isSuccessful && pullResp.body() != null) {
                val pullBody = pullResp.body()!!
                if (!pullBody.nextCursor.isNullOrBlank()) {
                    prefs.setSyncCursor(pullBody.nextCursor)
                }
                val allRevocations = (pullBody.revocations + pullBody.crl).distinctBy { it.passportId }
                if (allRevocations.isNotEmpty()) {
                    dao.upsertRevocations(
                        allRevocations.map {
                            RevocationEntryEntity(
                                passportId = it.passportId,
                                revokedAtUtcMs = it.revokedAtUtcMs,
                                crlVersion = it.crlVersion,
                                reason = it.reason
                            )
                        }
                    )
                    crlCount = allRevocations.size
                }
            }
        } catch (_: Exception) {
            // Pull errors do not fail already-completed push updates
        }

        val summaryMsg = when {
            voidedCount > 0 -> "409 LOT_VOIDED_IRREVERSIBLE: $voidedCount багц хүчингүй болсон тул хаагдлаа"
            conflictCount > 0 -> "Синк дууслаа: $syncedCount амжилттай, $conflictCount зөрүүтэй (409)"
            syncedCount > 0 -> "$syncedCount бүртгэл амжилттай синк хийгдлээ"
            deferredCount > 0 -> "$deferredCount бүртгэл дахин оролдохоор хойшлогдлоо"
            else -> "Сервертэй холбогдсон — шинэ бичлэг алга"
        }

        SyncSummary(
            backendReachable = true,
            syncedCount = syncedCount,
            conflictCount = conflictCount,
            deferredCount = deferredCount,
            crlUpdatedCount = crlCount,
            clockDriftStatus = clockStatus,
            message = summaryMsg
        )
    }

    /**
     * Explicit user resolution of a 409 SYNC_CONFLICT: rebases onto the server's latest head hash
     * and re-signs the canonical payload with the hardware key before re-queuing as PENDING.
     */
    suspend fun rebaseConflict(event: OutboxEventEntity) = withContext(Dispatchers.IO) {
        val newParent = event.serverHeadHash ?: event.parentHash
        val newCurrHash = JcsCanonicalizer.computeEventHash(newParent, event.payloadJcs)
        val newSig = keyManager.signPayloadBase64("$newParent|${event.payloadJcs}")
        dao.rebaseConflictEvent(
            key = event.idempotencyKey,
            newParentHash = newParent,
            newCurrHash = newCurrHash,
            newSig = newSig
        )
    }

    suspend fun flagConflictForAdmin(event: OutboxEventEntity) = withContext(Dispatchers.IO) {
        dao.markDeadLetter(
            key = event.idempotencyKey,
            reason = "Админы хяналтад шилжүүлсэн (${event.conflictReason ?: "409"})"
        )
    }

    private suspend fun scheduleWithBackoff(item: OutboxEventEntity, nowMs: Long) {
        val nextRetryCount = item.retryCount + 1
        if (nextRetryCount >= MAX_RETRY_ATTEMPTS) {
            dao.markDeadLetter(item.idempotencyKey, "Дээд хязгаараас хэтэрсэн оролдлого")
        } else {
            val delayMs = computeBackoffDelayMs(nextRetryCount)
            dao.scheduleRetry(
                key = item.idempotencyKey,
                retryCount = nextRetryCount,
                nextRetryAtMs = nowMs + delayMs
            )
        }
    }
}
