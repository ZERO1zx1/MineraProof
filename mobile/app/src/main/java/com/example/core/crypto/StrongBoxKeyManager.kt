package com.example.core.crypto

import android.content.Context
import android.os.Build
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.security.keystore.StrongBoxUnavailableException
import android.util.Base64
import java.security.KeyPairGenerator
import java.security.KeyStore
import java.security.MessageDigest
import java.security.Signature
import java.security.spec.ECGenParameterSpec
import java.util.Arrays
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * Hardware-backed Android Keystore (StrongBox / TEE) key manager.
 * - AES-256-GCM master key wraps sensitive local tokens & key material (zeroized after use).
 * - Hardware-backed EC P-256 signing keypair generates verifiable device signatures without
 *   ever exporting private key bytes from TEE/StrongBox.
 */
class StrongBoxKeyManager(private val context: Context) {

    companion object {
        private const val ANDROID_KEYSTORE = "AndroidKeyStore"
        private const val MASTER_AES_ALIAS = "mineraproof_master_aes256_v1"
        private const val DEVICE_SIGN_ALIAS = "mineraproof_device_sign_v1"
        private const val GCM_TAG_BITS = 128
        private const val GCM_IV_LEN = 12
    }

    data class KeyHardwareStatus(
        val isStrongBoxBacked: Boolean,
        val publicKeyFingerprint: String,
        val publicKeyBase64: String,
        val algorithm: String
    )

    private val keyStore: KeyStore by lazy {
        KeyStore.getInstance(ANDROID_KEYSTORE).apply { load(null) }
    }

    @Volatile
    private var strongBoxActive: Boolean = false

    fun ensureHardwareKeys(): KeyHardwareStatus {
        ensureMasterAesKey()
        ensureSigningKeyPair()
        val pubBytes = getDevicePublicKeyBytes()
        val pubB64 = Base64.encodeToString(pubBytes, Base64.NO_WRAP)
        val fingerprint = MessageDigest.getInstance("SHA-256")
            .digest(pubBytes)
            .take(8)
            .joinToString(":") { "%02X".format(it) }
        return KeyHardwareStatus(
            isStrongBoxBacked = strongBoxActive,
            publicKeyFingerprint = fingerprint,
            publicKeyBase64 = pubB64,
            algorithm = "ECDSA-P256-TEE"
        )
    }

    private fun ensureMasterAesKey(): SecretKey {
        val existing = keyStore.getKey(MASTER_AES_ALIAS, null) as? SecretKey
        if (existing != null) return existing

        return tryGenerateAesKey(useStrongBox = Build.VERSION.SDK_INT >= Build.VERSION_CODES.P)
    }

    private fun tryGenerateAesKey(useStrongBox: Boolean): SecretKey {
        val keyGenerator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, ANDROID_KEYSTORE)
        val builder = KeyGenParameterSpec.Builder(
            MASTER_AES_ALIAS,
            KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
        )
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
            .setRandomizedEncryptionRequired(true)

        if (useStrongBox && Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            builder.setIsStrongBoxBacked(true)
        }

        return try {
            keyGenerator.init(builder.build())
            val key = keyGenerator.generateKey()
            strongBoxActive = useStrongBox
            key
        } catch (_: StrongBoxUnavailableException) {
            tryGenerateAesKey(useStrongBox = false)
        } catch (_: Exception) {
            if (useStrongBox) {
                tryGenerateAesKey(useStrongBox = false)
            } else {
                throw IllegalStateException("Unable to initialize Android Keystore master AES key")
            }
        }
    }

    private fun ensureSigningKeyPair() {
        if (keyStore.containsAlias(DEVICE_SIGN_ALIAS)) return
        generateSigningKeyPair(useStrongBox = Build.VERSION.SDK_INT >= Build.VERSION_CODES.P)
    }

    private fun generateSigningKeyPair(useStrongBox: Boolean) {
        val kpg = KeyPairGenerator.getInstance(KeyProperties.KEY_ALGORITHM_EC, ANDROID_KEYSTORE)
        val builder = KeyGenParameterSpec.Builder(
            DEVICE_SIGN_ALIAS,
            KeyProperties.PURPOSE_SIGN or KeyProperties.PURPOSE_VERIFY
        )
            .setAlgorithmParameterSpec(ECGenParameterSpec("secp256r1"))
            .setDigests(KeyProperties.DIGEST_SHA256)

        if (useStrongBox && Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            builder.setIsStrongBoxBacked(true)
        }

        try {
            kpg.initialize(builder.build())
            kpg.generateKeyPair()
            if (useStrongBox) strongBoxActive = true
        } catch (_: StrongBoxUnavailableException) {
            generateSigningKeyPair(useStrongBox = false)
        } catch (_: Exception) {
            if (useStrongBox) {
                generateSigningKeyPair(useStrongBox = false)
            } else {
                throw IllegalStateException("Unable to initialize device signing keypair")
            }
        }
    }

    fun getDevicePublicKeyBytes(): ByteArray {
        ensureSigningKeyPair()
        val cert = keyStore.getCertificate(DEVICE_SIGN_ALIAS)
            ?: error("Device signing certificate missing")
        return cert.publicKey.encoded
    }

    fun getDevicePublicKeyBase64(): String {
        return Base64.encodeToString(getDevicePublicKeyBytes(), Base64.NO_WRAP)
    }

    /**
     * Produces a deterministic hardware-backed signature over canonical payload bytes.
     */
    fun signBytes(payload: ByteArray): ByteArray {
        ensureSigningKeyPair()
        val entry = keyStore.getEntry(DEVICE_SIGN_ALIAS, null) as? KeyStore.PrivateKeyEntry
            ?: error("PrivateKeyEntry missing")
        val signer = Signature.getInstance("SHA256withECDSA")
        signer.initSign(entry.privateKey)
        signer.update(payload)
        return signer.sign()
    }

    fun signPayloadBase64(payload: String): String {
        val payloadBytes = payload.toByteArray(Charsets.UTF_8)
        return try {
            val sig = signBytes(payloadBytes)
            Base64.encodeToString(sig, Base64.NO_WRAP)
        } finally {
            zeroize(payloadBytes)
        }
    }

    fun verifySignature(payload: ByteArray, signatureBytes: ByteArray): Boolean {
        return try {
            ensureSigningKeyPair()
            val cert = keyStore.getCertificate(DEVICE_SIGN_ALIAS) ?: return false
            val verifier = Signature.getInstance("SHA256withECDSA")
            verifier.initVerify(cert.publicKey)
            verifier.update(payload)
            verifier.verify(signatureBytes)
        } catch (_: Exception) {
            false
        }
    }

    /**
     * Encrypts sensitive short-lived secrets (e.g., JWT refresh/access tokens) using AES-256-GCM
     * backed by the hardware master key. Output format: Base64(IV[12] || CIPHERTEXT+TAG).
     */
    fun encryptSecret(plaintext: String): String {
        val key = ensureMasterAesKey()
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, key)
        val iv = cipher.iv
        val plainBytes = plaintext.toByteArray(Charsets.UTF_8)
        return try {
            val encrypted = cipher.doFinal(plainBytes)
            val combined = ByteArray(iv.size + encrypted.size)
            System.arraycopy(iv, 0, combined, 0, iv.size)
            System.arraycopy(encrypted, 0, combined, iv.size, encrypted.size)
            Base64.encodeToString(combined, Base64.NO_WRAP)
        } finally {
            zeroize(plainBytes)
        }
    }

    fun decryptSecret(encoded: String): String? {
        return try {
            val combined = Base64.decode(encoded, Base64.NO_WRAP)
            if (combined.size <= GCM_IV_LEN) return null
            val iv = combined.copyOfRange(0, GCM_IV_LEN)
            val ciphertext = combined.copyOfRange(GCM_IV_LEN, combined.size)
            val key = ensureMasterAesKey()
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(GCM_TAG_BITS, iv))
            val plain = cipher.doFinal(ciphertext)
            try {
                String(plain, Charsets.UTF_8)
            } finally {
                zeroize(plain)
            }
        } catch (_: Exception) {
            null
        }
    }

    fun zeroize(buffer: ByteArray) {
        Arrays.fill(buffer, 0.toByte())
    }
}
