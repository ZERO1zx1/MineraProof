package com.example.data

import com.example.core.config.AppConfig
import com.example.core.crypto.CosePassportCodec
import com.example.core.crypto.JcsCanonicalizer
import com.example.core.crypto.StrongBoxKeyManager
import com.example.core.crypto.UuidV7
import com.example.core.nfc.Ntag424Parser
import com.example.core.nfc.Ntag424SunPayload
import com.example.core.nfc.PassportHceService
import com.example.core.security.ClockDriftStatus
import com.example.data.local.AppPreferences
import com.example.data.local.GpsCheckpointEntity
import com.example.data.local.LocalPassportEntity
import com.example.data.local.MineraProofDao
import com.example.data.local.OutboxEventEntity
import com.example.data.local.OutboxState
import com.example.data.local.RevocationEntryEntity
import com.example.data.remote.AuthApproveRequest
import com.example.data.remote.AuthWebSocketClient
import com.example.data.remote.BindRequest
import com.example.data.remote.MineraProofApiFactory
import com.example.data.remote.NfcVerifyRequest
import com.example.data.remote.RemoteLoginChallenge
import com.example.data.sync.SyncEngine
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.withContext

sealed class NfcVerificationResult {
    data class VerifiedOnline(
        val uidHex: String,
        val counter: Int,
        val holderName: String?,
        val role: String?
    ) : NfcVerificationResult()

    data class VerifiedOffline(
        val summary: String,
        val passportId: String?,
        val contractNo: String?,
        val counter: Int?
    ) : NfcVerificationResult()

    data class ClonedChipDetected(val uidHex: String, val counter: Int, val detail: String) : NfcVerificationResult()
    data class RevokedPassport(val passportId: String, val reason: String) : NfcVerificationResult()
    data class InvalidInput(val message: String) : NfcVerificationResult()
}

sealed class LoginApprovalOutcome {
    data class Approved(val ticketPreview: String, val message: String) : LoginApprovalOutcome()
    data class ReplayRejected(val message: String) : LoginApprovalOutcome()
    data class QueuedOrFailed(val message: String) : LoginApprovalOutcome()
}

class MineraProofRepository(
    private val dao: MineraProofDao,
    private val prefs: AppPreferences,
    private val keyManager: StrongBoxKeyManager,
    private val syncEngine: SyncEngine,
    private val authWsClient: AuthWebSocketClient
) {
    val passport: Flow<LocalPassportEntity?> = dao.observePassport()
    val outboxEvents: Flow<List<OutboxEventEntity>> = dao.observeAllOutboxEvents()
    val pendingCount: Flow<Int> = dao.observePendingCount()
    val conflictCount: Flow<Int> = dao.observeConflictCount()
    val recentGpsCheckpoints: Flow<List<GpsCheckpointEntity>> = dao.observeRecentGpsCheckpoints()
    val revocations: Flow<List<RevocationEntryEntity>> = dao.observeRevocationCache()
    val settings: Flow<com.example.data.local.AppSettingsData> = prefs.settings
    val apiBaseUrl: Flow<String> = prefs.apiBaseUrl
    val hceEnabled: Flow<Boolean> = prefs.hceEnabled
    val clockDrift: Flow<ClockDriftStatus> = prefs.clockDrift
    val activeGpsLot: Flow<String> = prefs.activeGpsLot

    val wsConnected: StateFlow<Boolean> = authWsClient.connected
    val activeLoginChallenge: StateFlow<RemoteLoginChallenge?> = authWsClient.activeChallenge

    suspend fun initializeHardwareAndHce(): StrongBoxKeyManager.KeyHardwareStatus = withContext(Dispatchers.IO) {
        val hw = keyManager.ensureHardwareKeys()
        val existingPassport = dao.getPassportOnce()
        val hceOn = prefs.hceEnabled.first()
        PassportHceService.updateHceState(hceOn, existingPassport?.passportId)
        hw
    }

    suspend fun setHceEnabled(enabled: Boolean) = withContext(Dispatchers.IO) {
        prefs.setHceEnabled(enabled)
        val currentPassport = dao.getPassportOnce()
        PassportHceService.updateHceState(enabled, currentPassport?.passportId)
    }

    suspend fun setBiometricLockEnabled(enabled: Boolean) = prefs.setBiometricLockEnabled(enabled)
    suspend fun setAutoLockMinutes(minutes: Int) = prefs.setAutoLockMinutes(minutes)
    suspend fun setBackgroundSyncEnabled(enabled: Boolean) = prefs.setBackgroundSyncEnabled(enabled)
    suspend fun setLanguageCode(code: String) = prefs.setLanguageCode(code)

    suspend fun fetchActiveSessions(): Result<List<com.example.data.remote.ActiveSessionDto>> =
        withContext(Dispatchers.IO) {
            try {
                val baseUrl = prefs.getApiBaseUrlOnce()
                val token = prefs.getAccessToken()
                val bearer = if (!token.isNullOrBlank()) "Bearer $token" else ""
                val api = MineraProofApiFactory.create(baseUrl)
                val resp = api.getActiveSessions(bearer)
                if (resp.isSuccessful && resp.body() != null) {
                    Result.success(resp.body()!!.sessions)
                } else {
                    Result.failure(IllegalStateException("HTTP ${resp.code()}"))
                }
            } catch (e: Exception) {
                Result.failure(e)
            }
        }

    suspend fun revokeRemoteSession(sessionId: String): Result<Unit> = withContext(Dispatchers.IO) {
        try {
            val baseUrl = prefs.getApiBaseUrlOnce()
            val token = prefs.getAccessToken()
            val bearer = if (!token.isNullOrBlank()) "Bearer $token" else ""
            val api = MineraProofApiFactory.create(baseUrl)
            val resp = api.revokeSession(bearer, sessionId)
            if (resp.isSuccessful) {
                Result.success(Unit)
            } else {
                Result.failure(IllegalStateException("HTTP ${resp.code()}"))
            }
        } catch (e: Exception) {
            Result.failure(e)
        }
    }

    suspend fun updateServerUrlAndPing(rawUrl: String): Result<ClockDriftStatus> = withContext(Dispatchers.IO) {
        val normalized = AppConfig.normalizeAndValidateBaseUrl(rawUrl)
            ?: return@withContext Result.failure(
                IllegalArgumentException("Зөвхөн https:// эсвэл 127.0.0.1 / 10.0.2.2 хаяг оруулна уу")
            )
        prefs.setApiBaseUrl(normalized)
        val token = prefs.getAccessToken()
        authWsClient.connect(normalized, token)
        syncEngine.checkHealthAndClockDrift()
    }

    suspend fun connectAuthStream() = withContext(Dispatchers.IO) {
        val baseUrl = prefs.getApiBaseUrlOnce()
        val token = prefs.getAccessToken()
        authWsClient.connect(baseUrl, token)
    }

    fun disconnectAuthStream() {
        authWsClient.disconnect()
    }

    fun clearActiveLoginChallenge() {
        authWsClient.clearActiveChallenge()
    }

    fun loadChallengeFromRawInput(raw: String): RemoteLoginChallenge? {
        return authWsClient.setChallengeFromUriOrJson(raw)
    }

    /**
     * Binds device hardware key + employee contract to Private Local Backend (/api/v1/mobile/bind).
     * If the private LAN server is unreachable in remote field conditions, safely creates a locally
     * signed offline passport certificate and enqueues the binding event in outbox_queue.
     */
    suspend fun bindPassport(
        fullName: String,
        contractNo: String,
        role: String,
        inviteToken: String,
        nfcUidHex: String?
    ): Result<LocalPassportEntity> = withContext(Dispatchers.IO) {
        val cleanName = fullName.trim()
        val cleanContract = contractNo.trim().uppercase()
        val cleanToken = inviteToken.trim()
        if (cleanName.length < 2) {
            return@withContext Result.failure(IllegalArgumentException("Овог, нэрээ оруулна уу"))
        }
        if (cleanContract.length < 3) {
            return@withContext Result.failure(IllegalArgumentException("Гэрээний дугаараа оруулна уу"))
        }

        val hw = keyManager.ensureHardwareKeys()
        val nowMs = System.currentTimeMillis()
        val popPayload = JcsCanonicalizer.canonicalize(
            mapOf(
                "contract_no" to cleanContract,
                "device_pubkey" to hw.publicKeyBase64,
                "invite_token" to cleanToken,
                "ts" to nowMs
            )
        )
        val popSig = keyManager.signPayloadBase64(popPayload)
        val baseUrl = prefs.getApiBaseUrlOnce()

        // Try online Private Local Backend bind first
        try {
            val api = MineraProofApiFactory.create(baseUrl)
            val resp = api.bindPassport(
                idempotencyKey = UuidV7.generate(nowMs),
                request = BindRequest(
                    inviteToken = cleanToken.ifBlank { "LOCAL-FIELD" },
                    fullName = cleanName,
                    contractNo = cleanContract,
                    role = role,
                    devicePubkey = hw.publicKeyBase64,
                    nfcUid = nfcUidHex?.uppercase()?.takeIf { it.length == 14 },
                    proofOfPossession = popSig
                )
            )
            if (resp.isSuccessful && resp.body() != null) {
                val body = resp.body()!!
                if (com.example.data.remote.EdDsaJwtGuard.isEdDsaHeader(body.accessToken)) {
                    prefs.saveAccessToken(body.accessToken)
                }
                val entity = LocalPassportEntity(
                    passportId = body.passportId,
                    fullName = cleanName,
                    orgPubkey = body.orgPubkey,
                    role = role,
                    contractNo = cleanContract,
                    nfcUidHex = nfcUidHex?.uppercase().orEmpty(),
                    nfcLastCtr = 0,
                    certCbor = body.certCbor,
                    status = body.status,
                    syncedAtUtcMs = nowMs,
                    isOfflineBound = false
                )
                dao.clearPassports()
                dao.upsertPassport(entity)
                PassportHceService.updateHceState(prefs.hceEnabled.first(), entity.passportId)
                authWsClient.connect(baseUrl, body.accessToken)
                return@withContext Result.success(entity)
            }
        } catch (_: Exception) {
            // Private LAN backend unreachable -> proceed with local device-bound offline certificate
        }

        // Offline hardware-bound passport issuance (queued in outbox for LAN sync)
        val passportId = UuidV7.generate(nowMs)
        val sigDigestHex = JcsCanonicalizer.sha256Hex(popSig)
        val offlineQr = CosePassportCodec.packCredentialQr(
            CosePassportCodec.OfflineCredential(
                passportId = passportId,
                contractNo = cleanContract,
                role = role,
                issuedAtEpochSec = nowMs / 1000L,
                signatureHex = sigDigestHex
            )
        )
        val entity = LocalPassportEntity(
            passportId = passportId,
            fullName = cleanName,
            orgPubkey = hw.publicKeyFingerprint,
            role = role,
            contractNo = cleanContract,
            nfcUidHex = nfcUidHex?.uppercase().orEmpty(),
            nfcLastCtr = 0,
            certCbor = offlineQr,
            status = "ACTIVE",
            syncedAtUtcMs = nowMs,
            isOfflineBound = true
        )
        dao.clearPassports()
        dao.upsertPassport(entity)
        PassportHceService.updateHceState(prefs.hceEnabled.first(), entity.passportId)

        // Enqueue bind event into outbox_queue for automatic sync when LAN returns
        enqueueSignedFieldEvent(
            entityId = passportId,
            lotCode = cleanContract,
            eventType = "PASSPORT_BIND",
            payloadMap = mapOf(
                "contract_no" to cleanContract,
                "full_name" to cleanName,
                "role" to role,
                "device_pubkey" to hw.publicKeyBase64,
                "recorded_at_utc" to nowMs
            )
        )

        Result.success(entity)
    }

    /**
     * Atomic signed write for field operations (Lot Dispatch, Inspection Verification, etc.).
     * Canonicalizes via RFC 8785 JCS, computes SHA-256 chain hash, signs with Keystore key,
     * and inserts into outbox_queue with monotonic UUIDv7 idempotency_key.
     */
    suspend fun enqueueSignedFieldEvent(
        entityId: String,
        lotCode: String,
        eventType: String,
        payloadMap: Map<String, Any?>
    ): OutboxEventEntity = withContext(Dispatchers.IO) {
        val nowMs = System.currentTimeMillis()
        val drift = prefs.clockDrift.first()
        val passport = dao.getPassportOnce()

        val fullPayload = payloadMap.toMutableMap().apply {
            put("event_type", eventType)
            put("lot_code", lotCode)
            put("passport_id", passport?.passportId ?: "UNBOUND")
            put("recorded_at_utc", drift.adjustedUtcMs(nowMs))
        }
        val payloadJcs = JcsCanonicalizer.canonicalize(fullPayload)
        val parentHash = dao.getLatestHashForEntity(entityId) ?: "0".repeat(64)
        val currHash = JcsCanonicalizer.computeEventHash(parentHash, payloadJcs)
        val deviceSig = keyManager.signPayloadBase64("$parentHash|$payloadJcs")

        val event = OutboxEventEntity(
            idempotencyKey = UuidV7.generate(nowMs),
            entityId = entityId,
            lotCode = lotCode,
            parentHash = parentHash,
            currHash = currHash,
            eventType = eventType,
            payloadJcs = payloadJcs,
            deviceSig = deviceSig,
            state = OutboxState.PENDING,
            clockFlagged = drift.isTamperedFlag,
            createdAtMs = nowMs
        )
        dao.insertOutboxEvent(event)
        event
    }

    suspend fun setActiveGpsLot(lotCode: String) {
        prefs.setActiveGpsLot(lotCode.trim().uppercase().ifBlank { "LOT-001" })
    }

    /**
     * Verifies either an NXP NTAG 424 DNA SUN tap (online CMAC + atomic counter, or offline
     * monotonic counter check) or an offline COSE Base45 QR credential against local CRL cache.
     */
    suspend fun verifyNfcOrQrInput(rawInput: String): NfcVerificationResult = withContext(Dispatchers.IO) {
        val trimmed = rawInput.trim()
        if (trimmed.isEmpty()) {
            return@withContext NfcVerificationResult.InvalidInput("Өгөгдөл хоосон байна")
        }

        // 1. Check Offline COSE Base45 QR Credential (MP1:...)
        if (trimmed.startsWith(CosePassportCodec.QR_PREFIX)) {
            val cred = CosePassportCodec.unpackCredentialQr(trimmed)
                ?: return@withContext NfcVerificationResult.InvalidInput("COSE/Base45 гэрчилгээний формат буруу байна")
            val revoked = dao.findRevocation(cred.passportId)
            if (revoked != null) {
                return@withContext NfcVerificationResult.RevokedPassport(cred.passportId, revoked.reason)
            }
            enqueueSignedFieldEvent(
                entityId = cred.passportId,
                lotCode = cred.contractNo,
                eventType = "OFFLINE_QR_VERIFY",
                payloadMap = mapOf(
                    "verified_passport_id" to cred.passportId,
                    "contract_no" to cred.contractNo,
                    "role" to cred.role
                )
            )
            return@withContext NfcVerificationResult.VerifiedOffline(
                summary = "Оффлайн COSE гэрчилгээ хүчинтэй",
                passportId = cred.passportId,
                contractNo = cred.contractNo,
                counter = null
            )
        }

        // 2. Parse NXP NTAG 424 DNA SUN message
        val sun: Ntag424SunPayload = Ntag424Parser.parseSunMessage(trimmed)
            ?: return@withContext NfcVerificationResult.InvalidInput(
                "NTAG 424 DNA SUN эсвэл MP1: QR өгөгдөл танигдсангүй"
            )

        // Try Online Private Local Backend verification (or /api/v1/auth/nfc-login when unauthenticated)
        val baseUrl = prefs.getApiBaseUrlOnce()
        val token = prefs.getAccessToken()
        val bearer = if (!token.isNullOrBlank()) "Bearer $token" else ""
        try {
            val api = MineraProofApiFactory.create(baseUrl)
            if (bearer.isBlank()) {
                val loginResp = api.nfcLogin(
                    idempotencyKey = UuidV7.generate(),
                    request = com.example.data.remote.NfcLoginRequest(
                        uid = sun.uidHex,
                        ctr = sun.counterHex,
                        cmac = sun.cmacHex,
                        devicePubkey = keyManager.getDevicePublicKeyBase64()
                    )
                )
                val loginErr = if (!loginResp.isSuccessful) {
                    com.example.data.remote.BackendErrorParser.parse(
                        loginResp.code(),
                        loginResp.errorBody()?.string()
                    )
                } else null

                when {
                    loginErr?.isClonedChipDetected == true -> {
                        return@withContext NfcVerificationResult.ClonedChipDetected(
                            uidHex = sun.uidHex,
                            counter = sun.counterValue,
                            detail = loginErr.message
                                ?: "422 CLONED_CHIP_DETECTED: Хуучин эсвэл давхардсан SDM counter"
                        )
                    }
                    loginResp.isSuccessful && loginResp.body() != null -> {
                        val body = loginResp.body()!!
                        if (com.example.data.remote.EdDsaJwtGuard.isEdDsaHeader(body.accessToken)) {
                            prefs.saveAccessToken(body.accessToken)
                            authWsClient.connect(baseUrl, body.accessToken)
                        }
                        val localPassport = dao.getPassportOnce()
                        if (localPassport != null && localPassport.nfcUidHex.equals(sun.uidHex, ignoreCase = true)) {
                            dao.advanceNfcCounter(localPassport.passportId, sun.counterValue)
                        }
                        return@withContext NfcVerificationResult.VerifiedOnline(
                            uidHex = sun.uidHex,
                            counter = sun.counterValue,
                            holderName = body.fullName,
                            role = body.role
                        )
                    }
                }
            } else {
                val resp = api.verifyNfcSun(
                    bearer = bearer,
                    request = NfcVerifyRequest(
                        uid = sun.uidHex,
                        ctr = sun.counterHex,
                        cmac = sun.cmacHex
                    )
                )
                val parsedErr = if (!resp.isSuccessful) {
                    com.example.data.remote.BackendErrorParser.parse(
                        resp.code(),
                        resp.errorBody()?.string()
                    )
                } else null

                when {
                    parsedErr?.isClonedChipDetected == true -> {
                        return@withContext NfcVerificationResult.ClonedChipDetected(
                            uidHex = sun.uidHex,
                            counter = sun.counterValue,
                            detail = parsedErr.message
                                ?: "422 CLONED_CHIP_DETECTED: Хуучин эсвэл давхардсан SDM counter"
                        )
                    }
                    resp.isSuccessful && resp.body()?.verified == true -> {
                        val body = resp.body()!!
                        val localPassport = dao.getPassportOnce()
                        if (localPassport != null && localPassport.nfcUidHex.equals(sun.uidHex, ignoreCase = true)) {
                            dao.advanceNfcCounter(localPassport.passportId, sun.counterValue)
                        }
                        return@withContext NfcVerificationResult.VerifiedOnline(
                            uidHex = sun.uidHex,
                            counter = sun.counterValue,
                            holderName = body.fullName,
                            role = body.role
                        )
                    }
                }
            }
        } catch (_: Exception) {
            // Offline fallback below
        }

        // Offline monotonic counter anti-cloning check against local passport if UID matches
        val localPassport = dao.getPassportOnce()
        if (localPassport != null && localPassport.nfcUidHex.equals(sun.uidHex, ignoreCase = true)) {
            if (sun.counterValue <= localPassport.nfcLastCtr && localPassport.nfcLastCtr > 0) {
                return@withContext NfcVerificationResult.ClonedChipDetected(
                    uidHex = sun.uidHex,
                    counter = sun.counterValue,
                    detail = "Локал тоолуур (${localPassport.nfcLastCtr}) ≥ уншсан (${sun.counterValue})"
                )
            }
            dao.advanceNfcCounter(localPassport.passportId, sun.counterValue)
        }

        // Queue signed NFC tap verification event for server CMAC check once online
        enqueueSignedFieldEvent(
            entityId = sun.uidHex,
            lotCode = "NFC-${sun.uidHex.takeLast(6)}",
            eventType = "NFC_SUN_TAP",
            payloadMap = mapOf(
                "uid" to sun.uidHex,
                "ctr" to sun.counterHex,
                "ctr_int" to sun.counterValue,
                "cmac" to sun.cmacHex
            )
        )

        NfcVerificationResult.VerifiedOffline(
            summary = "SUN бүтэц баталгаажлаа (оффлайн дараалалд бичигдсэн)",
            passportId = sun.uidHex,
            contractNo = null,
            counter = sun.counterValue
        )
    }

    /**
     * Approves a 60-second remote login challenge by signing (jti || nonce) with hardware key
     * and posting to /api/v1/mobile/auth/approve. Handles 409 replay rejection explicitly.
     */
    suspend fun approveLoginChallenge(challenge: RemoteLoginChallenge): LoginApprovalOutcome =
        withContext(Dispatchers.IO) {
            if (System.currentTimeMillis() > challenge.expiresAtMs) {
                authWsClient.clearActiveChallenge()
                return@withContext LoginApprovalOutcome.ReplayRejected("60 секундийн хугацаа дууссан байна")
            }

            val passport = dao.getPassportOnce()
                ?: return@withContext LoginApprovalOutcome.QueuedOrFailed("Эхлээд паспортоо идэвхжүүлнэ үү")

            val signMaterial = "${challenge.jti}||${challenge.nonce}"
            val sig = keyManager.signPayloadBase64(signMaterial)
            val baseUrl = prefs.getApiBaseUrlOnce()
            val token = prefs.getAccessToken()
            val bearer = if (!token.isNullOrBlank()) "Bearer $token" else ""

            try {
                val api = MineraProofApiFactory.create(baseUrl)
                val resp = api.approveRemoteLogin(
                    bearer = bearer,
                    idempotencyKey = UuidV7.generate(),
                    request = AuthApproveRequest(
                        jti = challenge.jti,
                        nonce = challenge.nonce,
                        matchCode = challenge.matchCode,
                        signature = sig,
                        passportId = passport.passportId
                    )
                )
                when {
                    resp.isSuccessful && resp.body()?.approved == true -> {
                        authWsClient.clearActiveChallenge()
                        val ticket = resp.body()?.sessionTicket?.take(12) ?: "OK"
                        LoginApprovalOutcome.Approved(
                            ticketPreview = ticket,
                            message = "${challenge.targetClient} амжилттай нэвтэрлээ"
                        )
                    }
                    resp.code() == 409 -> {
                        authWsClient.clearActiveChallenge()
                        LoginApprovalOutcome.ReplayRejected("409: Энэ нэвтрэх хүсэлт аль хэдийн ашиглагдсан")
                    }
                    else -> {
                        LoginApprovalOutcome.QueuedOrFailed("Сервер баталгаажуулсангүй (${resp.code()})")
                    }
                }
            } catch (_: Exception) {
                // Record signed login attempt audit event locally and inform user server is offline
                enqueueSignedFieldEvent(
                    entityId = challenge.jti,
                    lotCode = "AUTH-${challenge.matchCode}",
                    eventType = "REMOTE_AUTH_SIGN",
                    payloadMap = mapOf(
                        "jti" to challenge.jti,
                        "match_code" to challenge.matchCode,
                        "target_client" to challenge.targetClient
                    )
                )
                authWsClient.clearActiveChallenge()
                LoginApprovalOutcome.QueuedOrFailed(
                    "Дотоод сервер холбогдоогүй тул гарын үсгийн бүртгэл оффлайн дараалалд хадгалагдлаа"
                )
            }
        }

    suspend fun runSync(): SyncEngine.SyncSummary = syncEngine.runSyncCycle()

    suspend fun rebaseConflict(event: OutboxEventEntity) = syncEngine.rebaseConflict(event)

    suspend fun flagConflictForAdmin(event: OutboxEventEntity) = syncEngine.flagConflictForAdmin(event)
}
