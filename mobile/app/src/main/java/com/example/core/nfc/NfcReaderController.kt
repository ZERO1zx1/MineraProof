package com.example.core.nfc

import android.app.Activity
import android.nfc.NdefMessage
import android.nfc.NfcAdapter
import android.nfc.Tag
import android.nfc.tech.Ndef
import java.nio.charset.Charset

/**
 * Hardware NFC Reader Mode controller supporting ISO/IEC 14443-4 / Type 4 Tags (NXP NTAG 424 DNA).
 * Reads dynamic NDEF SUN messages (uid, ctr, cmac) directly without waking background intents.
 */
class NfcReaderController(private val activity: Activity) {

    sealed class ScanEvent {
        data class SunTagRead(val payload: Ntag424SunPayload) : ScanEvent()
        data class OfflineQrOrTextRead(val content: String, val tagUidHex: String) : ScanEvent()
        data class StaticUidOnly(val uidHex: String) : ScanEvent()
        data class Error(val message: String) : ScanEvent()
    }

    private val adapter: NfcAdapter? = NfcAdapter.getDefaultAdapter(activity)

    fun isNfcHardwareAvailable(): Boolean = adapter != null

    fun isNfcEnabled(): Boolean = adapter?.isEnabled == true

    fun startReaderMode(onEvent: (ScanEvent) -> Unit) {
        val nfcAdapter = adapter ?: return
        val flags = NfcAdapter.FLAG_READER_NFC_A or
            NfcAdapter.FLAG_READER_NFC_B or
            NfcAdapter.FLAG_READER_NFC_V or
            NfcAdapter.FLAG_READER_SKIP_NDEF_CHECK.inv().and(0) // keep NDEF enabled

        nfcAdapter.enableReaderMode(
            activity,
            { tag -> handleTag(tag, onEvent) },
            NfcAdapter.FLAG_READER_NFC_A or NfcAdapter.FLAG_READER_NFC_B or NfcAdapter.FLAG_READER_NFC_V,
            null
        )
    }

    fun stopReaderMode() {
        try {
            adapter?.disableReaderMode(activity)
        } catch (_: Exception) {
            // Activity may already be finishing
        }
    }

    private fun handleTag(tag: Tag, onEvent: (ScanEvent) -> Unit) {
        val uidHex = tag.id?.joinToString("") { "%02X".format(it) }.orEmpty()
        try {
            val ndef = Ndef.get(tag)
            if (ndef != null) {
                ndef.use { tech ->
                    tech.connect()
                    val msg: NdefMessage? = tech.ndefMessage ?: tech.cachedNdefMessage
                    val extractedText = msg?.records?.firstNotNullOfOrNull { record ->
                        extractRecordTextOrUri(record)
                    }
                    if (!extractedText.isNullOrBlank()) {
                        val sun = Ntag424Parser.parseSunMessage(extractedText)
                        if (sun != null) {
                            onEvent(ScanEvent.SunTagRead(sun))
                            return
                        }
                        onEvent(ScanEvent.OfflineQrOrTextRead(extractedText, uidHex))
                        return
                    }
                }
            }
            if (uidHex.isNotEmpty()) {
                onEvent(ScanEvent.StaticUidOnly(uidHex))
            } else {
                onEvent(ScanEvent.Error("NFC картнаас өгөгдөл уншиж чадсангүй"))
            }
        } catch (e: Exception) {
            onEvent(ScanEvent.Error(e.localizedMessage ?: "NFC уншилтын алдаа"))
        }
    }

    private fun extractRecordTextOrUri(record: android.nfc.NdefRecord): String? {
        val uri = record.toUri()
        if (uri != null) return uri.toString()

        val payload = record.payload ?: return null
        if (payload.isEmpty()) return null

        // Well-known Text Record (RTD_TEXT)
        if (record.tnf == android.nfc.NdefRecord.TNF_WELL_KNOWN &&
            record.type.contentEquals(android.nfc.NdefRecord.RTD_TEXT)
        ) {
            val status = payload[0].toInt()
            val encoding = if ((status and 0x80) == 0) Charset.forName("UTF-8") else Charset.forName("UTF-16")
            val langLen = status and 0x3F
            if (1 + langLen < payload.size) {
                return String(payload, 1 + langLen, payload.size - 1 - langLen, encoding)
            }
        }
        return String(payload, Charsets.UTF_8)
    }
}
