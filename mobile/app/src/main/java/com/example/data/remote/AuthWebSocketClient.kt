package com.example.data.remote

import com.example.core.config.AppConfig
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import com.squareup.moshi.Json
import com.squareup.moshi.JsonClass
import java.net.URI

@JsonClass(generateAdapter = true)
internal data class WsChallengePayloadDto(
    val jti: String? = null,
    @Json(name = "match_code") val matchCode: String? = null,
    val nonce: String? = null,
    @Json(name = "target_client") val targetClient: String? = null,
    @Json(name = "device_label") val deviceLabel: String? = null,
    @Json(name = "expires_at_ms") val expiresAtMs: Long? = null,
    @Json(name = "expires_at") val expiresAt: String? = null
)

data class RemoteLoginChallenge(
    val jti: String,
    val targetClient: String,
    val matchCode: String,
    val nonce: String,
    val expiresAtMs: Long
)

/**
 * WebSocket client for WS /api/v1/mobile/auth/stream with 30s OkHttp ping heartbeat.
 * Receives real-time 60-second anti-quishing remote login challenges from Desktop/Web terminals.
 */
class AuthWebSocketClient(
    private val okHttpClient: OkHttpClient = MineraProofApiFactory.buildOkHttpClient()
) {
    private val _connected = MutableStateFlow(false)
    val connected: StateFlow<Boolean> = _connected.asStateFlow()

    private val _activeChallenge = MutableStateFlow<RemoteLoginChallenge?>(null)
    val activeChallenge: StateFlow<RemoteLoginChallenge?> = _activeChallenge.asStateFlow()

    private var webSocket: WebSocket? = null

    fun connect(baseUrl: String, bearerToken: String?) {
        disconnect()
        val wsUrl = AppConfig.toWebSocketUrl(baseUrl)
        val reqBuilder = Request.Builder().url(wsUrl)
        if (!bearerToken.isNullOrBlank()) {
            reqBuilder.header("Authorization", "Bearer $bearerToken")
        }
        webSocket = okHttpClient.newWebSocket(reqBuilder.build(), object : WebSocketListener() {
            override fun onOpen(webSocket: WebSocket, response: Response) {
                _connected.value = true
            }

            override fun onMessage(webSocket: WebSocket, text: String) {
                parseChallengeJson(text)?.let { challenge ->
                    _activeChallenge.value = challenge
                }
            }

            override fun onClosed(webSocket: WebSocket, code: Int, reason: String) {
                _connected.value = false
            }

            override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) {
                _connected.value = false
            }
        })
    }

    fun disconnect() {
        webSocket?.close(1000, "Client disconnecting")
        webSocket = null
        _connected.value = false
    }

    fun clearActiveChallenge() {
        _activeChallenge.value = null
    }

    fun setChallengeFromUriOrJson(raw: String): RemoteLoginChallenge? {
        val parsed = parseChallengeUri(raw) ?: parseChallengeJson(raw)
        if (parsed != null) {
            _activeChallenge.value = parsed
        }
        return parsed
    }

    companion object {
        private val wsAdapter by lazy {
            MineraProofApiFactory.moshi.adapter(WsChallengePayloadDto::class.java)
        }

        fun parseChallengeJson(json: String): RemoteLoginChallenge? {
            return try {
                val dto = wsAdapter.fromJson(json) ?: return null
                val jti = dto.jti?.takeIf { it.isNotBlank() } ?: return null
                val matchCode = dto.matchCode?.takeIf { it.length == 3 && it.all(Char::isDigit) } ?: return null
                val nonce = dto.nonce?.takeIf { it.isNotBlank() } ?: return null
                val targetClient = dto.targetClient?.takeIf { it.isNotBlank() }
                    ?: dto.deviceLabel?.takeIf { it.isNotBlank() }
                    ?: "Desktop Terminal"
                val defaultExpiry = System.currentTimeMillis() + AppConfig.LOGIN_CHALLENGE_TTL_SEC * 1000L
                val expiresAtMs = dto.expiresAtMs
                    ?: dto.expiresAt?.let { UtcTimestampCodec.parseToEpochMs(it) }
                    ?: defaultExpiry
                RemoteLoginChallenge(
                    jti = jti,
                    targetClient = targetClient,
                    matchCode = matchCode,
                    nonce = nonce,
                    expiresAtMs = expiresAtMs
                )
            } catch (_: Exception) {
                null
            }
        }

        fun parseChallengeUri(raw: String): RemoteLoginChallenge? {
            val trimmed = raw.trim()
            if (!trimmed.startsWith("mineraproof://auth", ignoreCase = true)) return null
            return try {
                val uri = URI(trimmed)
                val query = uri.rawQuery ?: return null
                val params = query.split("&").mapNotNull { part ->
                    val idx = part.indexOf('=')
                    if (idx <= 0) null
                    else part.substring(0, idx).lowercase() to part.substring(idx + 1)
                }.toMap()
                val jti = params["jti"] ?: return null
                val code = params["code"] ?: params["match_code"] ?: return null
                val nonce = params["nonce"] ?: return null
                if (code.length != 3 || !code.all { it.isDigit() }) return null
                val client = params["client"] ?: "Desktop Terminal"
                val ttlSec = params["ttl"]?.toLongOrNull()?.coerceIn(10, 60)
                    ?: AppConfig.LOGIN_CHALLENGE_TTL_SEC.toLong()
                RemoteLoginChallenge(
                    jti = jti,
                    targetClient = client,
                    matchCode = code,
                    nonce = nonce,
                    expiresAtMs = System.currentTimeMillis() + ttlSec * 1000L
                )
            } catch (_: Exception) {
                null
            }
        }
    }
}
