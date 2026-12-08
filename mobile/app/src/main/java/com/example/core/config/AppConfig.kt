package com.example.core.config

import java.net.URI

/**
 * Runtime configuration for MineraProof Android client.
 * Zero-Secret APK Policy: no server KMS, DB, or NFC SDM keys ever exist in this APK.
 */
object AppConfig {
    const val DEFAULT_API_BASE_URL = "http://127.0.0.1:8080"
    const val HCE_AID_HEX = "F04D494E45524101"
    const val SYNC_BATCH_SIZE = 50
    const val WS_HEARTBEAT_INTERVAL_MS = 30_000L
    const val LOGIN_CHALLENGE_TTL_SEC = 60
    const val CLOCK_DRIFT_FLAG_THRESHOLD_MS = 120_000L
    const val GPS_INTERVAL_MS = 10_000L
    const val GPS_MIN_DISTANCE_M = 25f

    /**
     * Validates and normalizes the private LAN / USB adb reverse backend URL.
     * Enforces http/https schemes only and rejects control characters or credentials in URL.
     */
    fun normalizeAndValidateBaseUrl(raw: String): String? {
        val trimmed = raw.trim().trimEnd('/')
        if (trimmed.isEmpty() || trimmed.any { it.isISOControl() || it.isWhitespace() }) {
            return null
        }
        return try {
            val uri = URI(trimmed)
            val scheme = uri.scheme?.lowercase() ?: return null
            if (scheme != "http" && scheme != "https") return null
            val host = uri.host ?: return null
            if (host.isBlank() || uri.userInfo != null) return null
            // Enforce HTTPS unless targeting local adb reverse / emulator loopback
            val isLoopback = host == "127.0.0.1" || host == "localhost" || host == "10.0.2.2"
            if (scheme == "http" && !isLoopback) {
                return null
            }
            val portPart = if (uri.port != -1) ":${uri.port}" else ""
            "$scheme://$host$portPart"
        } catch (_: Exception) {
            null
        }
    }

    fun toWebSocketUrl(baseUrl: String): String {
        val normalized = baseUrl.trimEnd('/')
        val wsBase = when {
            normalized.startsWith("https://") -> "wss://" + normalized.removePrefix("https://")
            normalized.startsWith("http://") -> "ws://" + normalized.removePrefix("http://")
            else -> normalized
        }
        return "$wsBase/api/v1/mobile/auth/stream"
    }
}
