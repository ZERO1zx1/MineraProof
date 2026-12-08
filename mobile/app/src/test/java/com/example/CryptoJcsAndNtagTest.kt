package com.example

import com.example.core.config.AppConfig
import com.example.core.crypto.CosePassportCodec
import com.example.core.crypto.JcsCanonicalizer
import com.example.core.crypto.UuidV7
import com.example.core.nfc.Ntag424Parser
import com.example.core.security.ClockDriftGuard
import com.example.data.remote.ActiveSessionDto
import com.example.data.remote.AuthApproveRequest
import com.example.data.remote.AuthWebSocketClient
import com.example.data.remote.BackendErrorCode
import com.example.data.remote.BackendErrorParser
import com.example.data.remote.BindRequest
import com.example.data.remote.EdDsaJwtGuard
import com.example.data.remote.HealthResponse
import com.example.data.remote.MineraProofApiFactory
import com.example.data.remote.NfcVerifyRequest
import com.example.data.remote.SyncEventDto
import com.example.data.remote.SyncPullResponse
import com.example.data.remote.UtcTimestampCodec
import com.example.data.sync.SyncEngine
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.Base64

class CryptoJcsAndNtagTest {

    @Test
    fun jcsCanonicalizerSortsKeysDeterministically() {
        val mapA = mapOf("z" to 1, "a" to "hello\nworld", "m" to listOf(true, null, 2.50))
        val mapB = mapOf("m" to listOf(true, null, 2.5), "a" to "hello\nworld", "z" to 1)
        val canonA = JcsCanonicalizer.canonicalize(mapA)
        val canonB = JcsCanonicalizer.canonicalize(mapB)

        assertEquals("""{"a":"hello\nworld","m":[true,null,2.5],"z":1}""", canonA)
        assertEquals(canonA, canonB)
        assertEquals(JcsCanonicalizer.sha256Hex(canonA), JcsCanonicalizer.sha256Hex(canonB))
    }

    @Test
    fun uuidV7IsStrictlyMonotonicAndValidFormat() {
        val u1 = UuidV7.generate(1_735_000_000_000L)
        val u2 = UuidV7.generate(1_735_000_000_000L)
        val u3 = UuidV7.generate(1_735_000_000_001L)
        assertTrue(u1 < u2)
        assertTrue(u2 < u3)
        assertEquals(36, u1.length)
        assertEquals('7', u1[14])
        assertTrue(u1[19] in listOf('8', '9', 'a', 'b'))
    }

    @Test
    fun coseBase45RoundTripIsCompactAndExact() {
        val cred = CosePassportCodec.OfflineCredential(
            passportId = "01941f10-8a12-7000-8000-000000000001",
            contractNo = "MP-2026-0412",
            role = "OPERATOR",
            issuedAtEpochSec = 1_764_590_000L,
            signatureHex = "a1b2c3d4e5f60718293a4b5c6d7e8f90"
        )
        val binary = CosePassportCodec.packBinaryEnvelope(cred)
        assertTrue("Compact COSE envelope must stay under 200 bytes", binary.size < 200)

        val qr = CosePassportCodec.packCredentialQr(cred)
        assertTrue(qr.startsWith(CosePassportCodec.QR_PREFIX))
        val decoded = CosePassportCodec.unpackCredentialQr(qr)
        assertEquals(cred, decoded)
    }

    @Test
    fun ntag424SunParserHandlesUriAndColonVectors() {
        val uri = "https://mp.local/tap?uid=04A1B2C3D4E5F6&ctr=00002A&cmac=8F1E2D3C4B5A6978"
        val parsed = Ntag424Parser.parseSunMessage(uri)
        assertNotNull(parsed)
        assertEquals("04A1B2C3D4E5F6", parsed!!.uidHex)
        assertEquals(0x2A, parsed.counterValue)
        assertEquals("8F1E2D3C4B5A6978", parsed.cmacHex)

        val compact = Ntag424Parser.parseSunMessage("04A1B2C3D4E5F6:000100:0123456789ABCDEF")
        assertNotNull(compact)
        assertEquals(256, compact!!.counterValue)

        assertNull(Ntag424Parser.parseSunMessage("04A1B2:0001:INVALID"))
    }

    @Test
    fun syncBackoffCapsAt60Seconds() {
        assertEquals(1_000L, SyncEngine.computeBackoffDelayMs(0, 0.0))
        assertEquals(2_000L, SyncEngine.computeBackoffDelayMs(1, 0.0))
        assertEquals(4_000L, SyncEngine.computeBackoffDelayMs(2, 0.0))
        assertEquals(8_000L, SyncEngine.computeBackoffDelayMs(3, 0.0))
        assertEquals(60_000L, SyncEngine.computeBackoffDelayMs(6, 0.0))
        assertEquals(60_000L, SyncEngine.computeBackoffDelayMs(12, 0.0))
    }

    @Test
    fun appConfigDefaultsToLoopback127AndEnforcesTlsElsewhere() {
        assertEquals("http://127.0.0.1:8080", AppConfig.DEFAULT_API_BASE_URL)
        assertEquals("http://127.0.0.1:8080", AppConfig.normalizeAndValidateBaseUrl("http://127.0.0.1:8080/"))
        assertEquals("https://192.168.10.5:8443", AppConfig.normalizeAndValidateBaseUrl("https://192.168.10.5:8443"))
        assertNull(AppConfig.normalizeAndValidateBaseUrl("http://192.168.10.5:8080"))
        assertNull(AppConfig.normalizeAndValidateBaseUrl("javascript:alert(1)"))
    }

    @Test
    fun clockDriftGuardFlagsTamperedDeviceClock() {
        val now = 1_764_590_000_000L
        assertFalse(ClockDriftGuard.evaluate(now + 10_000L, now).isTamperedFlag)
        assertTrue(ClockDriftGuard.evaluate(now + 180_000L, now).isTamperedFlag)
    }

    @Test
    fun authChallengeUriParserValidatesThreeDigitMatchCode() {
        val valid = AuthWebSocketClient.parseChallengeUri(
            "mineraproof://auth?jti=req-99&code=482&nonce=abcdef123456&client=Dispatch-PC"
        )
        assertNotNull(valid)
        assertEquals("482", valid!!.matchCode)
        assertEquals("Dispatch-PC", valid.targetClient)

        assertNull(
            AuthWebSocketClient.parseChallengeUri("mineraproof://auth?jti=req-99&code=99&nonce=abc")
        )
    }

    @Test
    fun backendErrorParserDistinguishesSyncConflictVoidedLotAndClonedChip() {
        val conflict = BackendErrorParser.parse(
            409,
            """{"code":"SYNC_CONFLICT","server_head_hash":"abcdef1234567890","message":"parent_hash mismatch"}"""
        )
        assertTrue(conflict.isSyncConflict)
        assertFalse(conflict.isLotVoidedIrreversible)
        assertEquals("abcdef1234567890", conflict.serverHeadHash)

        val voided = BackendErrorParser.parse(
            409,
            """{"code":"LOT_VOIDED_IRREVERSIBLE","message":"Lot permanently voided"}"""
        )
        assertTrue(voided.isLotVoidedIrreversible)
        assertFalse(voided.isSyncConflict)
        assertEquals(BackendErrorCode.LOT_VOIDED_IRREVERSIBLE, voided.code)

        val cloned = BackendErrorParser.parse(
            422,
            """{"code":"CLONED_CHIP_DETECTED","message":"SDMReadCtr replay"}"""
        )
        assertTrue(cloned.isClonedChipDetected)
    }

    @Test
    fun edDsaJwtGuardAcceptsEdDsaAndRejectsHs256OrNone() {
        fun fakeJwt(headerJson: String): String {
            val h = Base64.getUrlEncoder().withoutPadding().encodeToString(headerJson.toByteArray())
            val p = Base64.getUrlEncoder().withoutPadding().encodeToString("""{"sub":"123"}""".toByteArray())
            return "$h.$p.sig"
        }

        assertTrue(EdDsaJwtGuard.isEdDsaHeader(fakeJwt("""{"alg":"EdDSA","typ":"JWT"}""")))
        assertFalse(EdDsaJwtGuard.isEdDsaHeader(fakeJwt("""{"alg":"HS256","typ":"JWT"}""")))
        assertFalse(EdDsaJwtGuard.isEdDsaHeader(fakeJwt("""{"alg":"none"}""")))
    }

    @Test
    fun dtoJsonFieldParityMatchesBackendSpec() {
        val moshi = MineraProofApiFactory.moshi

        // 1. POST /api/v1/mobile/bind -> invite_token, device_pubkey, nfc_uid
        val bindJson = moshi.adapter(BindRequest::class.java).toJson(
            BindRequest(
                inviteToken = "INV-2026",
                fullName = "B. Bat-Erdene",
                contractNo = "MP-2026-0412",
                role = "OPERATOR",
                devicePubkey = "MCowBQYDK2VwAyEAtest",
                nfcUid = "04A1B2C3D4E5F6",
                proofOfPossession = "sig-pop"
            )
        )
        assertTrue(bindJson.contains("\"invite_token\":\"INV-2026\""))
        assertTrue(bindJson.contains("\"device_pubkey\":\"MCowBQYDK2VwAyEAtest\""))
        assertTrue(bindJson.contains("\"nfc_uid\":\"04A1B2C3D4E5F6\""))

        // 2. POST /api/v1/mobile/nfc/verify -> uid, ctr, cmac
        val nfcJson = moshi.adapter(NfcVerifyRequest::class.java).toJson(
            NfcVerifyRequest(uid = "04A1B2C3D4E5F6", ctr = "00002A", cmac = "8F1E2D3C4B5A6978")
        )
        assertTrue(nfcJson.contains("\"uid\":\"04A1B2C3D4E5F6\""))
        assertTrue(nfcJson.contains("\"ctr\":\"00002A\""))
        assertTrue(nfcJson.contains("\"cmac\":\"8F1E2D3C4B5A6978\""))

        // 3. WS /api/v1/mobile/auth/stream & POST /api/v1/mobile/auth/approve -> jti, nonce, match_code, signature
        assertEquals(
            "ws://127.0.0.1:8080/api/v1/mobile/auth/stream",
            AppConfig.toWebSocketUrl(AppConfig.DEFAULT_API_BASE_URL)
        )
        val wsChallenge = AuthWebSocketClient.parseChallengeJson(
            """{"jti":"jti-1","nonce":"n-abc","match_code":"482","device_label":"Dispatch-PC","expires_at":"2026-12-01T14:00:00Z"}"""
        )
        assertNotNull(wsChallenge)
        assertEquals("jti-1", wsChallenge!!.jti)
        assertEquals("n-abc", wsChallenge.nonce)
        assertEquals("482", wsChallenge.matchCode)
        assertEquals("Dispatch-PC", wsChallenge.targetClient)

        val approveJson = moshi.adapter(AuthApproveRequest::class.java).toJson(
            AuthApproveRequest(
                jti = "jti-1",
                nonce = "n-abc",
                matchCode = "482",
                signature = "sig-base64",
                passportId = "pass-1"
            )
        )
        assertTrue(approveJson.contains("\"jti\":\"jti-1\""))
        assertTrue(approveJson.contains("\"nonce\":\"n-abc\""))
        assertTrue(approveJson.contains("\"match_code\":\"482\""))
        assertTrue(approveJson.contains("\"signature\":\"sig-base64\""))

        // 4. GET /api/v1/sessions -> id, client_type, device_label, expires_at, revoked_at
        val session = moshi.adapter(ActiveSessionDto::class.java).fromJson(
            """{"id":"sess-42","client_type":"DESKTOP","device_label":"Weighbridge #2","expires_at":"2026-12-02T00:00:00Z","revoked_at":null}"""
        )
        assertNotNull(session)
        assertEquals("sess-42", session!!.id)
        assertEquals("DESKTOP", session.clientType)
        assertEquals("Weighbridge #2", session.deviceLabel)
        assertEquals("2026-12-02T00:00:00Z", session.expiresAt)
        assertNull(session.revokedAt)

        // 5. POST /api/v1/sync/push (max 50/batch) -> idempotency_key, lot_code, parent_hash, payload_jcs, device_sig, recorded_at
        assertEquals(50, AppConfig.SYNC_BATCH_SIZE)
        val pushItemJson = moshi.adapter(SyncEventDto::class.java).toJson(
            SyncEventDto(
                idempotencyKey = "01941f10-8a12-7000-8000-000000000001",
                entityId = "ent-1",
                lotCode = "LOT-99",
                parentHash = "0".repeat(64),
                currHash = "a".repeat(64),
                eventType = "LOT_DISPATCH",
                payloadJcs = """{"lot_code":"LOT-99"}""",
                deviceSig = "sig-hw",
                recordedAt = UtcTimestampCodec.formatIsoUtc(1_764_597_000_000L),
                clockFlagged = false
            )
        )
        assertTrue(pushItemJson.contains("\"idempotency_key\":\"01941f10-8a12-7000-8000-000000000001\""))
        assertTrue(pushItemJson.contains("\"lot_code\":\"LOT-99\""))
        assertTrue(pushItemJson.contains("\"parent_hash\":"))
        assertTrue(pushItemJson.contains("\"payload_jcs\":"))
        assertTrue(pushItemJson.contains("\"device_sig\":\"sig-hw\""))
        assertTrue(pushItemJson.contains("\"recorded_at\":"))
        assertFalse(pushItemJson.contains("\"recorded_at_ms\":"))

        // 6. GET /api/v1/sync/pull?cursor= -> delta items + revocation CRL
        val pullResp = moshi.adapter(SyncPullResponse::class.java).fromJson(
            """{"next_cursor":"cur-7","items":[{"idempotency_key":"k1","lot_code":"LOT-99","curr_hash":"abc"}],"crl":[{"passport_id":"p-rev","revoked_at":"2026-12-01T12:00:00Z","crl_version":4,"reason":"LOST"}]}"""
        )
        assertNotNull(pullResp)
        assertEquals("cur-7", pullResp!!.nextCursor)
        assertEquals(1, pullResp.items.size)
        assertEquals("LOT-99", pullResp.items.first().lotCode)
        assertEquals(1, pullResp.crl.size)
        assertEquals("p-rev", pullResp.crl.first().passportId)
        assertTrue(pullResp.crl.first().revokedAtUtcMs > 0L)

        // 7. GET /api/v1/health -> server_utc (accepts both RFC 3339 string and epoch millis)
        val healthIso = moshi.adapter(HealthResponse::class.java).fromJson(
            """{"status":"ok","server_utc":"2026-12-01T13:50:00.123456Z"}"""
        )
        assertNotNull(healthIso)
        assertTrue(healthIso!!.serverUtcMs > 1_700_000_000_000L)

        val healthEpoch = moshi.adapter(HealthResponse::class.java).fromJson(
            """{"status":"ok","server_utc":1764597000000}"""
        )
        assertNotNull(healthEpoch)
        assertEquals(1_764_597_000_000L, healthEpoch!!.serverUtcMs)
    }
}
