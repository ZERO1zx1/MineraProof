package com.example.core.nfc

import java.net.URI

/**
 * NXP NTAG 424 DNA SUN (Secure Unique NFC) NDEF/URI and raw ISO-DEP payload parser.
 * Extracts:
 *  - uid: 7-byte (14 hex chars) chip unique identifier
 *  - ctr: 3-byte (6 hex chars) 24-bit monotonic SDMReadCtr
 *  - cmac: 8-byte (16 hex chars) truncated AES-128-CMAC authentication tag
 */
data class Ntag424SunPayload(
    val uidHex: String,
    val counterHex: String,
    val counterValue: Int,
    val cmacHex: String,
    val rawSource: String
)

object Ntag424Parser {
    private val HEX_REGEX = Regex("^[0-9A-Fa-f]+$")

    /**
     * Parses either:
     * 1. Standard SUN URI: https://mp.local/tap?uid=04A1B2C3D4E5F6&ctr=00001A&cmac=8F1E2D3C4B5A6978
     * 2. Compact pipe/colon format: 04A1B2C3D4E5F6:00001A:8F1E2D3C4B5A6978
     * 3. Combined SDM picc/e parameter query: ?picc_data=...&cmac=...
     */
    fun parseSunMessage(raw: String): Ntag424SunPayload? {
        val cleaned = raw.trim()
        if (cleaned.isEmpty()) return null

        // Case 1: URI with query parameters (uid, ctr, cmac)
        if (cleaned.startsWith("http://", ignoreCase = true) ||
            cleaned.startsWith("https://", ignoreCase = true) ||
            cleaned.startsWith("mineraproof://", ignoreCase = true)
        ) {
            return parseFromUri(cleaned)
        }

        // Case 2: Delimited hex triple uid:ctr:cmac or uid|ctr|cmac
        val parts = cleaned.split(":", "|", ",").map { it.trim() }
        if (parts.size == 3) {
            return buildValidated(parts[0], parts[1], parts[2], cleaned)
        }

        // Case 3: Raw concatenated 36 hex chars (14 uid + 6 ctr + 16 cmac)
        if (cleaned.length == 36 && HEX_REGEX.matches(cleaned)) {
            return buildValidated(
                uid = cleaned.substring(0, 14),
                ctr = cleaned.substring(14, 20),
                cmac = cleaned.substring(20, 36),
                rawSource = cleaned
            )
        }

        return null
    }

    /**
     * Parses raw NTAG 424 DNA SUN byte array (7B UID + 3B Big-Endian Counter + 8B CMAC = 18 bytes).
     */
    fun parseRawBytes(bytes: ByteArray): Ntag424SunPayload? {
        if (bytes.size < 18) return null
        val hex = bytes.take(18).joinToString("") { "%02X".format(it) }
        return buildValidated(
            uid = hex.substring(0, 14),
            ctr = hex.substring(14, 20),
            cmac = hex.substring(20, 36),
            rawSource = hex
        )
    }

    private fun parseFromUri(uriStr: String): Ntag424SunPayload? {
        return try {
            val uri = URI(uriStr)
            val query = uri.rawQuery ?: return null
            val params = query.split("&").mapNotNull { pair ->
                val idx = pair.indexOf('=')
                if (idx <= 0) null
                else pair.substring(0, idx).lowercase() to pair.substring(idx + 1)
            }.toMap()

            val uid = params["uid"] ?: params["u"] ?: return null
            val ctr = params["ctr"] ?: params["c"] ?: return null
            val cmac = params["cmac"] ?: params["m"] ?: return null
            buildValidated(uid, ctr, cmac, uriStr)
        } catch (_: Exception) {
            null
        }
    }

    private fun buildValidated(
        uid: String,
        ctr: String,
        cmac: String,
        rawSource: String
    ): Ntag424SunPayload? {
        val u = uid.uppercase()
        val c = ctr.uppercase()
        val m = cmac.uppercase()

        if (u.length != 14 || !HEX_REGEX.matches(u)) return null
        if (c.length != 6 || !HEX_REGEX.matches(c)) return null
        if (m.length != 16 || !HEX_REGEX.matches(m)) return null

        val counterInt = c.toIntOrNull(16) ?: return null
        if (counterInt < 0 || counterInt > 0xFFFFFF) return null

        return Ntag424SunPayload(
            uidHex = u,
            counterHex = c,
            counterValue = counterInt,
            cmacHex = m,
            rawSource = rawSource
        )
    }
}
