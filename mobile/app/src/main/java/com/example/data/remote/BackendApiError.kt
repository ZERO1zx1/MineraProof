package com.example.data.remote

import com.squareup.moshi.Moshi
import com.squareup.moshi.Types

object BackendErrorCode {
    const val SYNC_CONFLICT = "SYNC_CONFLICT"
    const val LOT_VOIDED_IRREVERSIBLE = "LOT_VOIDED_IRREVERSIBLE"
    const val CLONED_CHIP_DETECTED = "CLONED_CHIP_DETECTED"
    const val CHALLENGE_ALREADY_USED = "CHALLENGE_ALREADY_USED"
}

data class ParsedBackendError(
    val httpStatus: Int,
    val code: String?,
    val message: String?,
    val serverHeadHash: String?
) {
    val isLotVoidedIrreversible: Boolean
        get() = httpStatus == 409 && code.equals(BackendErrorCode.LOT_VOIDED_IRREVERSIBLE, ignoreCase = true)

    val isSyncConflict: Boolean
        get() = httpStatus == 409 && !isLotVoidedIrreversible

    val isClonedChipDetected: Boolean
        get() = httpStatus == 422 && (
            code == null || code.equals(BackendErrorCode.CLONED_CHIP_DETECTED, ignoreCase = true)
            )
}

object BackendErrorParser {
    private val mapAdapter = Moshi.Builder().build().adapter<Map<String, Any?>>(
        Types.newParameterizedType(Map::class.java, String::class.java, Any::class.java)
    )

    fun parse(httpStatus: Int, rawBody: String?): ParsedBackendError {
        if (rawBody.isNullOrBlank()) {
            return ParsedBackendError(httpStatus, null, null, null)
        }
        return try {
            val map = mapAdapter.fromJson(rawBody) ?: emptyMap()
            val code = listOf("code", "error_code", "error")
                .firstNotNullOfOrNull { key -> (map[key] as? String)?.takeIf { it.isNotBlank() } }
            val message = listOf("message", "detail", "reason")
                .firstNotNullOfOrNull { key -> (map[key] as? String)?.takeIf { it.isNotBlank() } }
            val serverHead = (map["server_head_hash"] as? String)?.takeIf { it.isNotBlank() }
            ParsedBackendError(
                httpStatus = httpStatus,
                code = code,
                message = message,
                serverHeadHash = serverHead
            )
        } catch (_: Exception) {
            val inferredCode = when {
                rawBody.contains(BackendErrorCode.LOT_VOIDED_IRREVERSIBLE, ignoreCase = true) ->
                    BackendErrorCode.LOT_VOIDED_IRREVERSIBLE
                rawBody.contains(BackendErrorCode.CLONED_CHIP_DETECTED, ignoreCase = true) ->
                    BackendErrorCode.CLONED_CHIP_DETECTED
                rawBody.contains(BackendErrorCode.SYNC_CONFLICT, ignoreCase = true) ->
                    BackendErrorCode.SYNC_CONFLICT
                else -> null
            }
            ParsedBackendError(httpStatus, inferredCode, rawBody.take(180), null)
        }
    }
}

/**
 * Validates that Bearer JWT headers strictly declare Algorithm::EdDSA (never HS256 or none).
 */
object EdDsaJwtGuard {
    private val mapAdapter = Moshi.Builder().build().adapter<Map<String, Any?>>(
        Types.newParameterizedType(Map::class.java, String::class.java, Any::class.java)
    )

    fun isEdDsaHeader(jwt: String): Boolean {
        val parts = jwt.trim().split('.')
        if (parts.size != 3) return false
        return try {
            val headerBytes = decodeBase64Url(parts[0])
            val headerMap = mapAdapter.fromJson(String(headerBytes, Charsets.UTF_8)) ?: return false
            headerMap["alg"] == "EdDSA"
        } catch (_: Exception) {
            false
        }
    }

    private fun decodeBase64Url(segment: String): ByteArray {
        val padded = when (segment.length % 4) {
            2 -> "$segment=="
            3 -> "$segment="
            else -> segment
        }.replace('-', '+').replace('_', '/')
        return try {
            android.util.Base64.decode(padded, android.util.Base64.DEFAULT)
        } catch (_: Throwable) {
            java.util.Base64.getDecoder().decode(padded)
        }
    }
}
