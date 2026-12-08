package com.example.core.crypto

import java.math.BigDecimal
import java.security.MessageDigest
import java.security.SecureRandom
import java.util.UUID

/**
 * Deterministic RFC 8785 JSON Canonicalization Scheme (JCS), SHA-256 hash chaining,
 * and RFC 9562 monotonic UUIDv7 generator for offline-first idempotency keys.
 */
object JcsCanonicalizer {

    fun canonicalize(value: Any?): String = when (value) {
        null -> "null"
        is Boolean -> if (value) "true" else "false"
        is Number -> canonicalizeNumber(value)
        is String -> escapeJsonString(value)
        is Map<*, *> -> {
            // RFC 8785 Section 3.2.3: sort keys lexicographically by UTF-16 code units
            val sortedEntries = value.entries
                .map { (k, v) -> k.toString() to v }
                .sortedWith(Comparator { a, b -> compareUtf16(a.first, b.first) })
            sortedEntries.joinToString(separator = ",", prefix = "{", postfix = "}") { (k, v) ->
                "${escapeJsonString(k)}:${canonicalize(v)}"
            }
        }
        is Iterable<*> -> {
            value.joinToString(separator = ",", prefix = "[", postfix = "]") { canonicalize(it) }
        }
        is Array<*> -> {
            value.joinToString(separator = ",", prefix = "[", postfix = "]") { canonicalize(it) }
        }
        else -> escapeJsonString(value.toString())
    }

    private fun canonicalizeNumber(number: Number): String {
        return when (number) {
            is Byte, is Short, is Int, is Long -> number.toString()
            is Double -> {
                require(number.isFinite()) { "RFC 8785 forbids NaN and Infinity" }
                if (number == 0.0) "0"
                else BigDecimal.valueOf(number).stripTrailingZeros().toPlainString()
            }
            is Float -> {
                require(number.isFinite()) { "RFC 8785 forbids NaN and Infinity" }
                if (number == 0f) "0"
                else BigDecimal.valueOf(number.toDouble()).stripTrailingZeros().toPlainString()
            }
            is BigDecimal -> {
                if (number.compareTo(BigDecimal.ZERO) == 0) "0"
                else number.stripTrailingZeros().toPlainString()
            }
            else -> number.toString()
        }
    }

    private fun escapeJsonString(input: String): String {
        val sb = StringBuilder(input.length + 2)
        sb.append('"')
        for (ch in input) {
            when (ch) {
                '"' -> sb.append("\\\"")
                '\\' -> sb.append("\\\\")
                '\b' -> sb.append("\\b")
                '\u000C' -> sb.append("\\f")
                '\n' -> sb.append("\\n")
                '\r' -> sb.append("\\r")
                '\t' -> sb.append("\\t")
                else -> {
                    if (ch.code < 0x20) {
                        sb.append(String.format("\\u%04x", ch.code))
                    } else {
                        sb.append(ch)
                    }
                }
            }
        }
        sb.append('"')
        return sb.toString()
    }

    private fun compareUtf16(a: String, b: String): Int {
        val minLen = minOf(a.length, b.length)
        for (i in 0 until minLen) {
            val diff = a[i].code - b[i].code
            if (diff != 0) return diff
        }
        return a.length - b.length
    }

    fun sha256Hex(input: String): String = sha256Hex(input.toByteArray(Charsets.UTF_8))

    fun sha256Hex(bytes: ByteArray): String {
        val digest = MessageDigest.getInstance("SHA-256").digest(bytes)
        return digest.joinToString("") { "%02x".format(it) }
    }

    fun computeEventHash(parentHash: String, payloadJcs: String): String {
        return sha256Hex("$parentHash|$payloadJcs")
    }
}

/**
 * RFC 9562 UUIDv7 generator: 48-bit Unix epoch millisecond timestamp + version 7 + 74-bit CSPRNG.
 * Guarantees chronological FIFO ordering for offline outbox idempotency keys.
 */
object UuidV7 {
    private val secureRandom = SecureRandom()
    @Volatile
    private var lastTimestampMs = 0L

    @Synchronized
    fun generate(nowMs: Long = System.currentTimeMillis()): String {
        val ts = if (nowMs > lastTimestampMs) nowMs else lastTimestampMs + 1
        lastTimestampMs = ts

        val randBytes = ByteArray(10)
        secureRandom.nextBytes(randBytes)

        val msb = ((ts and 0xFFFFFFFFFFFFL) shl 16) or
            (0x7L shl 12) or
            (((randBytes[0].toLong() and 0x0FL) shl 8) or (randBytes[1].toLong() and 0xFFL))

        var lsb = 0L
        for (i in 2 until 10) {
            lsb = (lsb shl 8) or (randBytes[i].toLong() and 0xFFL)
        }
        // RFC 4122 variant (10xx)
        lsb = (lsb and 0x3FFFFFFFFFFFFFFFL) or Long.MIN_VALUE

        return UUID(msb, lsb).toString()
    }
}
