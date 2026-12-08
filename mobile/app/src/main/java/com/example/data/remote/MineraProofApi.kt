package com.example.data.remote

import com.squareup.moshi.Json
import com.squareup.moshi.JsonClass
import com.squareup.moshi.Moshi
import com.squareup.moshi.kotlin.reflect.KotlinJsonAdapterFactory
import okhttp3.OkHttpClient
import retrofit2.Response
import retrofit2.Retrofit
import retrofit2.converter.moshi.MoshiConverterFactory
import retrofit2.http.Body
import retrofit2.http.DELETE
import retrofit2.http.GET
import retrofit2.http.Header
import retrofit2.http.POST
import retrofit2.http.Path
import retrofit2.http.Query
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.TimeZone
import java.util.concurrent.TimeUnit

object UtcTimestampCodec {
    fun formatIsoUtc(epochMs: Long): String {
        val sdf = SimpleDateFormat("yyyy-MM-dd'T'HH:mm:ss.SSS'Z'", Locale.US).apply {
            timeZone = TimeZone.getTimeZone("UTC")
        }
        return sdf.format(Date(epochMs))
    }

    fun parseToEpochMs(raw: String): Long? {
        val s = raw.trim()
        if (s.isEmpty()) return null
        s.toLongOrNull()?.let { n ->
            return if (n in 1_000_000_000L..9_999_999_999L) n * 1000L else n
        }
        val normalized = normalizeIso8601(s)
        val patterns = listOf(
            "yyyy-MM-dd'T'HH:mm:ss.SSSX",
            "yyyy-MM-dd'T'HH:mm:ssX"
        )
        for (pattern in patterns) {
            try {
                val sdf = SimpleDateFormat(pattern, Locale.US).apply {
                    timeZone = TimeZone.getTimeZone("UTC")
                    isLenient = false
                }
                val parsed = sdf.parse(normalized)
                if (parsed != null) return parsed.time
            } catch (_: Exception) {
                // try next pattern
            }
        }
        return null
    }

    private fun normalizeIso8601(iso: String): String {
        val dotIdx = iso.indexOf('.')
        if (dotIdx == -1) return iso.replace("z", "Z")
        var tzIdx = iso.length
        for (i in (dotIdx + 1) until iso.length) {
            val ch = iso[i]
            if (ch == 'Z' || ch == 'z' || ch == '+' || ch == '-') {
                tzIdx = i
                break
            }
        }
        val frac = iso.substring(dotIdx + 1, tzIdx).filter { it.isDigit() }
        val millis = frac.padEnd(3, '0').take(3)
        val tzPart = iso.substring(tzIdx).let { if (it == "z") "Z" else it }
        return iso.substring(0, dotIdx) + "." + millis + tzPart
    }
}

@JsonClass(generateAdapter = true)
data class HealthResponse(
    val status: String = "ok",
    @Json(name = "server_utc") val serverUtc: String? = null,
    @Json(name = "db_ready") val dbReady: Boolean = true,
    @Json(name = "kms_ready") val kmsReady: Boolean = true
) {
    val serverUtcMs: Long
        get() = serverUtc?.let { UtcTimestampCodec.parseToEpochMs(it) } ?: System.currentTimeMillis()
}

@JsonClass(generateAdapter = true)
data class BindRequest(
    @Json(name = "invite_token") val inviteToken: String,
    @Json(name = "full_name") val fullName: String,
    @Json(name = "contract_no") val contractNo: String,
    val role: String,
    @Json(name = "device_pubkey") val devicePubkey: String,
    @Json(name = "nfc_uid") val nfcUid: String?,
    @Json(name = "proof_of_possession") val proofOfPossession: String
)

@JsonClass(generateAdapter = true)
data class BindResponse(
    @Json(name = "passport_id") val passportId: String,
    @Json(name = "org_pubkey") val orgPubkey: String,
    @Json(name = "cert_cbor") val certCbor: String,
    @Json(name = "access_token") val accessToken: String,
    val status: String = "ACTIVE"
)

@JsonClass(generateAdapter = true)
data class NfcVerifyRequest(
    val uid: String,
    val ctr: String,
    val cmac: String
)

@JsonClass(generateAdapter = true)
data class NfcVerifyResponse(
    val verified: Boolean,
    @Json(name = "passport_id") val passportId: String? = null,
    @Json(name = "full_name") val fullName: String? = null,
    val role: String? = null,
    @Json(name = "nfc_last_ctr") val nfcLastCtr: Int = 0,
    val error: String? = null
)

@JsonClass(generateAdapter = true)
data class NfcLoginRequest(
    val uid: String,
    val ctr: String,
    val cmac: String,
    @Json(name = "device_pubkey") val devicePubkey: String? = null
)

@JsonClass(generateAdapter = true)
data class NfcLoginResponse(
    @Json(name = "access_token") val accessToken: String,
    @Json(name = "refresh_token") val refreshToken: String? = null,
    @Json(name = "session_id") val sessionId: String? = null,
    @Json(name = "passport_id") val passportId: String? = null,
    @Json(name = "full_name") val fullName: String? = null,
    val role: String? = null,
    @Json(name = "nfc_last_ctr") val nfcLastCtr: Int = 0
)

@JsonClass(generateAdapter = true)
data class AuthApproveRequest(
    val jti: String,
    val nonce: String,
    @Json(name = "match_code") val matchCode: String,
    val signature: String,
    @Json(name = "passport_id") val passportId: String
)

@JsonClass(generateAdapter = true)
data class AuthApproveResponse(
    val approved: Boolean,
    @Json(name = "session_ticket") val sessionTicket: String? = null
)

@JsonClass(generateAdapter = true)
data class SyncEventDto(
    @Json(name = "idempotency_key") val idempotencyKey: String,
    @Json(name = "entity_id") val entityId: String,
    @Json(name = "lot_code") val lotCode: String,
    @Json(name = "parent_hash") val parentHash: String,
    @Json(name = "curr_hash") val currHash: String,
    @Json(name = "event_type") val eventType: String,
    @Json(name = "payload_jcs") val payloadJcs: String,
    @Json(name = "device_sig") val deviceSig: String,
    @Json(name = "recorded_at") val recordedAt: String,
    @Json(name = "clock_flagged") val clockFlagged: Boolean
)

@JsonClass(generateAdapter = true)
data class SyncPushRequest(
    val events: List<SyncEventDto>
)

@JsonClass(generateAdapter = true)
data class SyncConflictDetail(
    @Json(name = "idempotency_key") val idempotencyKey: String,
    @Json(name = "error_code") val errorCode: String? = BackendErrorCode.SYNC_CONFLICT,
    @Json(name = "server_head_hash") val serverHeadHash: String?,
    val reason: String?
)

@JsonClass(generateAdapter = true)
data class SyncPushResponse(
    val accepted: List<String> = emptyList(),
    val conflicts: List<SyncConflictDetail> = emptyList()
)

@JsonClass(generateAdapter = true)
data class SyncDeltaItemDto(
    @Json(name = "idempotency_key") val idempotencyKey: String? = null,
    @Json(name = "entity_id") val entityId: String? = null,
    @Json(name = "lot_code") val lotCode: String? = null,
    @Json(name = "parent_hash") val parentHash: String? = null,
    @Json(name = "curr_hash") val currHash: String? = null,
    @Json(name = "event_type") val eventType: String? = null,
    @Json(name = "payload_jcs") val payloadJcs: String? = null,
    @Json(name = "recorded_at") val recordedAt: String? = null
)

@JsonClass(generateAdapter = true)
data class RevocationItemDto(
    @Json(name = "passport_id") val passportId: String,
    @Json(name = "revoked_at") val revokedAt: String? = null,
    @Json(name = "crl_version") val crlVersion: Long = 0L,
    val reason: String = "REVOKED"
) {
    val revokedAtUtcMs: Long
        get() = revokedAt?.let { UtcTimestampCodec.parseToEpochMs(it) } ?: 0L
}

@JsonClass(generateAdapter = true)
data class SyncPullResponse(
    @Json(name = "next_cursor") val nextCursor: String? = null,
    val items: List<SyncDeltaItemDto> = emptyList(),
    val revocations: List<RevocationItemDto> = emptyList(),
    val crl: List<RevocationItemDto> = emptyList()
)

@JsonClass(generateAdapter = true)
data class AuditVerifyResponse(
    val valid: Boolean,
    @Json(name = "checked_entries") val checkedEntries: Long = 0L
)

@JsonClass(generateAdapter = true)
data class ActiveSessionDto(
    val id: String,
    @Json(name = "client_type") val clientType: String = "DESKTOP",
    @Json(name = "device_label") val deviceLabel: String = "",
    @Json(name = "expires_at") val expiresAt: String? = null,
    @Json(name = "revoked_at") val revokedAt: String? = null,
    @Json(name = "ip_address") val ipAddress: String? = null,
    @Json(name = "is_current") val isCurrent: Boolean = false
)

@JsonClass(generateAdapter = true)
data class ActiveSessionsResponse(
    val sessions: List<ActiveSessionDto> = emptyList()
)

/**
 * Retrofit interface aligned 100% with MineraProof Private Local Backend:
 * - POST /api/v1/mobile/bind -> invite_token, device_pubkey, nfc_uid
 * - POST /api/v1/mobile/nfc/verify -> uid, ctr, cmac
 * - POST /api/v1/auth/nfc-login -> uid, ctr, cmac
 * - POST /api/v1/mobile/auth/approve -> jti, nonce, match_code, signature
 * - GET /api/v1/sessions & DELETE /api/v1/sessions/:id -> id, client_type, device_label, expires_at, revoked_at
 * - POST /api/v1/sync/push (max 50/batch) -> idempotency_key, lot_code, parent_hash, payload_jcs, device_sig, recorded_at
 * - GET /api/v1/sync/pull?cursor= -> delta items + revocation CRL
 * - GET /api/v1/health -> server_utc (for clock-drift guard)
 */
interface MineraProofApi {

    @GET("api/v1/health")
    suspend fun getHealth(): Response<HealthResponse>

    @POST("api/v1/mobile/bind")
    suspend fun bindPassport(
        @Header("Idempotency-Key") idempotencyKey: String,
        @Body request: BindRequest
    ): Response<BindResponse>

    @POST("api/v1/auth/nfc-login")
    suspend fun nfcLogin(
        @Header("Idempotency-Key") idempotencyKey: String,
        @Body request: NfcLoginRequest
    ): Response<NfcLoginResponse>

    @POST("api/v1/mobile/nfc/verify")
    suspend fun verifyNfcSun(
        @Header("Authorization") bearer: String,
        @Body request: NfcVerifyRequest
    ): Response<NfcVerifyResponse>

    @POST("api/v1/mobile/auth/approve")
    suspend fun approveRemoteLogin(
        @Header("Authorization") bearer: String,
        @Header("Idempotency-Key") idempotencyKey: String,
        @Body request: AuthApproveRequest
    ): Response<AuthApproveResponse>

    @POST("api/v1/sync/push")
    suspend fun pushSyncBatch(
        @Header("Authorization") bearer: String,
        @Header("Idempotency-Key") batchIdempotencyKey: String,
        @Body request: SyncPushRequest
    ): Response<SyncPushResponse>

    @GET("api/v1/sync/pull")
    suspend fun pullSyncDelta(
        @Header("Authorization") bearer: String,
        @Query("cursor") cursor: String?
    ): Response<SyncPullResponse>

    @GET("api/v1/sessions")
    suspend fun getActiveSessions(
        @Header("Authorization") bearer: String
    ): Response<ActiveSessionsResponse>

    @DELETE("api/v1/sessions/{id}")
    suspend fun revokeSession(
        @Header("Authorization") bearer: String,
        @Path("id") id: String
    ): Response<Unit>

    @GET("api/v1/mobile/audit/verify")
    suspend fun verifyAuditChain(
        @Header("Authorization") bearer: String
    ): Response<AuditVerifyResponse>
}

object MineraProofApiFactory {
    internal val moshi: Moshi = Moshi.Builder()
        .addLast(KotlinJsonAdapterFactory())
        .build()

    fun buildOkHttpClient(): OkHttpClient {
        return OkHttpClient.Builder()
            .connectTimeout(6, TimeUnit.SECONDS)
            .readTimeout(10, TimeUnit.SECONDS)
            .writeTimeout(10, TimeUnit.SECONDS)
            .pingInterval(30, TimeUnit.SECONDS)
            .build()
    }

    fun create(baseUrl: String, client: OkHttpClient = buildOkHttpClient()): MineraProofApi {
        val sanitized = if (baseUrl.endsWith("/")) baseUrl else "$baseUrl/"
        return Retrofit.Builder()
            .baseUrl(sanitized)
            .client(client)
            .addConverterFactory(MoshiConverterFactory.create(moshi))
            .build()
            .create(MineraProofApi::class.java)
    }
}
