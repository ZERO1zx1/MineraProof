package com.example.core.crypto

import java.io.ByteArrayOutputStream
import java.nio.ByteBuffer

/**
 * Compact offline credential codec implementing RFC 9285 Base45 encoding and a
 * minimal COSE_Sign1-aligned binary envelope (<200B) for QR and offline NTAG 424 verification.
 */
object CosePassportCodec {

    private const val BASE45_CHARSET = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:"
    const val QR_PREFIX = "MP1:"

    data class OfflineCredential(
        val passportId: String,
        val contractNo: String,
        val role: String,
        val issuedAtEpochSec: Long,
        val signatureHex: String
    )

    fun encodeBase45(input: ByteArray): String {
        val sb = StringBuilder((input.size * 3 + 1) / 2)
        var i = 0
        while (i < input.size) {
            if (i + 1 < input.size) {
                val x = ((input[i].toInt() and 0xFF) shl 8) or (input[i + 1].toInt() and 0xFF)
                val e = x / (45 * 45)
                val rem = x % (45 * 45)
                val d = rem / 45
                val c = rem % 45
                sb.append(BASE45_CHARSET[c])
                sb.append(BASE45_CHARSET[d])
                sb.append(BASE45_CHARSET[e])
                i += 2
            } else {
                val x = input[i].toInt() and 0xFF
                val d = x / 45
                val c = x % 45
                sb.append(BASE45_CHARSET[c])
                sb.append(BASE45_CHARSET[d])
                i += 1
            }
        }
        return sb.toString()
    }

    fun decodeBase45(encoded: String): ByteArray? {
        if (encoded.isEmpty()) return ByteArray(0)
        val out = ByteArrayOutputStream()
        var i = 0
        while (i < encoded.length) {
            val remaining = encoded.length - i
            if (remaining < 2) return null
            val c = BASE45_CHARSET.indexOf(encoded[i])
            val d = BASE45_CHARSET.indexOf(encoded[i + 1])
            if (c < 0 || d < 0) return null

            if (remaining >= 3) {
                val e = BASE45_CHARSET.indexOf(encoded[i + 2])
                if (e < 0) return null
                val v = c + d * 45 + e * 45 * 45
                if (v > 0xFFFF) return null
                out.write((v shr 8) and 0xFF)
                out.write(v and 0xFF)
                i += 3
            } else {
                val v = c + d * 45
                if (v > 0xFF) return null
                out.write(v)
                i += 2
            }
        }
        return out.toByteArray()
    }

    /**
     * Packs an offline credential into a compact binary envelope (~90-140 bytes)
     * prefixed with COSE_Sign1 tag byte 0xD2 and RFC 9285 Base45 encoded for QR display.
     */
    fun packCredentialQr(credential: OfflineCredential): String {
        val raw = packBinaryEnvelope(credential)
        return QR_PREFIX + encodeBase45(raw)
    }

    fun packBinaryEnvelope(credential: OfflineCredential): ByteArray {
        val out = ByteArrayOutputStream()
        // CBOR Tag 18 (COSE_Sign1) + alg header marker (-19 Ed25519 / -7 ES256)
        out.write(0xD2)
        out.write(0x84) // 4-element COSE_Sign1 array marker
        writeLengthPrefixed(out, credential.passportId.toByteArray(Charsets.UTF_8))
        writeLengthPrefixed(out, credential.contractNo.toByteArray(Charsets.UTF_8))
        writeLengthPrefixed(out, credential.role.toByteArray(Charsets.UTF_8))
        val tsBytes = ByteBuffer.allocate(8).putLong(credential.issuedAtEpochSec).array()
        out.write(tsBytes)
        val sigBytes = hexToBytes(credential.signatureHex).take(64).toByteArray()
        writeLengthPrefixed(out, sigBytes)
        return out.toByteArray()
    }

    fun unpackCredentialQr(qrPayload: String): OfflineCredential? {
        val trimmed = qrPayload.trim()
        if (!trimmed.startsWith(QR_PREFIX)) return null
        val bytes = decodeBase45(trimmed.removePrefix(QR_PREFIX)) ?: return null
        return unpackBinaryEnvelope(bytes)
    }

    fun unpackBinaryEnvelope(bytes: ByteArray): OfflineCredential? {
        return try {
            if (bytes.size < 14 || (bytes[0].toInt() and 0xFF) != 0xD2 || (bytes[1].toInt() and 0xFF) != 0x84) {
                return null
            }
            var offset = 2
            val (passportBytes, next1) = readLengthPrefixed(bytes, offset) ?: return null
            offset = next1
            val (contractBytes, next2) = readLengthPrefixed(bytes, offset) ?: return null
            offset = next2
            val (roleBytes, next3) = readLengthPrefixed(bytes, offset) ?: return null
            offset = next3
            if (offset + 8 > bytes.size) return null
            val issuedAt = ByteBuffer.wrap(bytes, offset, 8).long
            offset += 8
            val (sigBytes, _) = readLengthPrefixed(bytes, offset) ?: return null

            OfflineCredential(
                passportId = String(passportBytes, Charsets.UTF_8),
                contractNo = String(contractBytes, Charsets.UTF_8),
                role = String(roleBytes, Charsets.UTF_8),
                issuedAtEpochSec = issuedAt,
                signatureHex = sigBytes.joinToString("") { "%02x".format(it) }
            )
        } catch (_: Exception) {
            null
        }
    }

    private fun writeLengthPrefixed(out: ByteArrayOutputStream, data: ByteArray) {
        require(data.size <= 255) { "Field exceeds compact COSE limit" }
        out.write(data.size and 0xFF)
        out.write(data)
    }

    private fun readLengthPrefixed(bytes: ByteArray, offset: Int): Pair<ByteArray, Int>? {
        if (offset >= bytes.size) return null
        val len = bytes[offset].toInt() and 0xFF
        val start = offset + 1
        if (start + len > bytes.size) return null
        return bytes.copyOfRange(start, start + len) to (start + len)
    }

    private fun hexToBytes(hex: String): ByteArray {
        val clean = hex.trim().lowercase().filter { it in '0'..'9' || it in 'a'..'f' }
        val even = if (clean.length % 2 == 0) clean else "0$clean"
        return ByteArray(even.length / 2) { idx ->
            even.substring(idx * 2, idx * 2 + 2).toInt(16).toByte()
        }
    }
}
