package com.example.core.nfc

import android.nfc.cardemulation.HostApduService
import android.os.Bundle
import com.example.core.config.AppConfig
import com.example.core.crypto.StrongBoxKeyManager
import java.io.ByteArrayOutputStream
import java.nio.ByteBuffer
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicReference

/**
 * Android Host Card Emulation (HCE) ISO-DEP Smart Passport Service.
 * Emulates an ISO/IEC 14443-4 smart card on AID F04D494E45524101 when a physical card
 * is unavailable or lost.
 *
 * Protocol:
 *  1. Terminal sends SELECT AID: 00 A4 04 00 08 F04D494E45524101
 *     -> Responds with protocol version (0x01) + SW 90 00
 *  2. Terminal sends SIGN CHALLENGE: 80 32 00 00 10 <16-byte nonce>
 *     -> Signs (nonce || passport_id || timestamp_epoch_sec) using hardware-backed key
 *     -> Responds with signed payload + SW 90 00 (or 69 85 if HCE disabled/unbound)
 */
class PassportHceService : HostApduService() {

    companion object {
        private val SW_OK = byteArrayOf(0x90.toByte(), 0x00.toByte())
        private val SW_CONDITIONS_NOT_SATISFIED = byteArrayOf(0x69.toByte(), 0x85.toByte())
        private val SW_INS_NOT_SUPPORTED = byteArrayOf(0x6D.toByte(), 0x00.toByte())
        private val SW_WRONG_LENGTH = byteArrayOf(0x67.toByte(), 0x00.toByte())

        private val SELECT_APDU_HEADER = byteArrayOf(0x00, 0xA4.toByte(), 0x04, 0x00)
        private const val CLA_MINERAPROOF = 0x80.toByte()
        private const val INS_SIGN_CHALLENGE = 0x32.toByte()

        private val hceEnabled = AtomicBoolean(false)
        private val activePassportId = AtomicReference<String?>(null)
        private val lastTapTimestampMs = AtomicReference(0L)

        fun updateHceState(enabled: Boolean, passportId: String?) {
            hceEnabled.set(enabled)
            activePassportId.set(passportId)
        }

        fun isHceActive(): Boolean = hceEnabled.get() && !activePassportId.get().isNullOrBlank()
    }

    private lateinit var keyManager: StrongBoxKeyManager

    override fun onCreate() {
        super.onCreate()
        keyManager = StrongBoxKeyManager(applicationContext)
    }

    override fun processCommandApdu(commandApdu: ByteArray?, extras: Bundle?): ByteArray {
        if (commandApdu == null || commandApdu.size < 4) {
            return SW_WRONG_LENGTH
        }

        // 1. SELECT AID (00 A4 04 00 Lc AID)
        if (isSelectAidCommand(commandApdu)) {
            if (!isHceActive()) {
                return SW_CONDITIONS_NOT_SATISFIED
            }
            val aidBytes = hexToBytes(AppConfig.HCE_AID_HEX)
            val lc = commandApdu[4].toInt() and 0xFF
            if (commandApdu.size >= 5 + lc) {
                val requestedAid = commandApdu.copyOfRange(5, 5 + lc)
                if (requestedAid.contentEquals(aidBytes)) {
                    // Return protocol version 0x01 + status OK
                    return byteArrayOf(0x01, 0x90.toByte(), 0x00)
                }
            }
            return SW_CONDITIONS_NOT_SATISFIED
        }

        // 2. SIGN CHALLENGE (80 32 00 00 10 <16B nonce>)
        if (commandApdu[0] == CLA_MINERAPROOF && commandApdu[1] == INS_SIGN_CHALLENGE) {
            val passportId = activePassportId.get()
            if (!hceEnabled.get() || passportId.isNullOrBlank()) {
                return SW_CONDITIONS_NOT_SATISFIED
            }
            if (commandApdu.size < 5) return SW_WRONG_LENGTH
            val lc = commandApdu[4].toInt() and 0xFF
            if (lc != 16 || commandApdu.size < 5 + lc) {
                return SW_WRONG_LENGTH
            }
            val nonce = commandApdu.copyOfRange(5, 5 + lc)
            val nowSec = System.currentTimeMillis() / 1000L
            val passportBytes = passportId.toByteArray(Charsets.UTF_8)
            val tsBytes = ByteBuffer.allocate(8).putLong(nowSec).array()

            val toSign = ByteArrayOutputStream().apply {
                write(nonce)
                write(passportBytes)
                write(tsBytes)
            }.toByteArray()

            return try {
                val signature = keyManager.signBytes(toSign)
                lastTapTimestampMs.set(System.currentTimeMillis())

                // Response: [sigLen(1B)][sig][idLen(1B)][passportId][ts(8B)][90 00]
                ByteArrayOutputStream().apply {
                    write(signature.size and 0xFF)
                    write(signature)
                    write(passportBytes.size and 0xFF)
                    write(passportBytes)
                    write(tsBytes)
                    write(SW_OK)
                }.toByteArray()
            } catch (_: Exception) {
                SW_CONDITIONS_NOT_SATISFIED
            } finally {
                keyManager.zeroize(toSign)
            }
        }

        return SW_INS_NOT_SUPPORTED
    }

    override fun onDeactivated(reason: Int) {
        // RF link lost or another AID selected
    }

    private fun isSelectAidCommand(apdu: ByteArray): Boolean {
        if (apdu.size < 5) return false
        for (i in 0 until 4) {
            if (apdu[i] != SELECT_APDU_HEADER[i]) return false
        }
        return true
    }

    private fun hexToBytes(hex: String): ByteArray {
        return ByteArray(hex.length / 2) { i ->
            hex.substring(i * 2, i * 2 + 2).toInt(16).toByte()
        }
    }
}
