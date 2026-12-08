package com.example.data.local

import android.content.Context
import androidx.datastore.core.DataStore
import androidx.datastore.preferences.core.Preferences
import androidx.datastore.preferences.core.booleanPreferencesKey
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.intPreferencesKey
import androidx.datastore.preferences.core.longPreferencesKey
import androidx.datastore.preferences.core.stringPreferencesKey
import androidx.datastore.preferences.preferencesDataStore
import com.example.core.config.AppConfig
import com.example.core.crypto.StrongBoxKeyManager
import com.example.core.security.ClockDriftStatus
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.map

private val Context.mineraProofDataStore: DataStore<Preferences> by preferencesDataStore(
    name = "mineraproof_prefs"
)

data class AppSettingsData(
    val apiBaseUrl: String = AppConfig.DEFAULT_API_BASE_URL,
    val hceEnabled: Boolean = true,
    val biometricLockEnabled: Boolean = true,
    val autoLockMinutes: Int = 1,
    val backgroundFifoSyncEnabled: Boolean = true,
    val languageCode: String = "mn"
)

/**
 * Local DataStore preferences paired with StrongBox AES-256-GCM token encryption.
 * API_BASE_URL defaults to http://127.0.0.1:8080 for adb reverse on physical devices.
 */
class AppPreferences(
    private val context: Context,
    private val keyManager: StrongBoxKeyManager
) {
    private object Keys {
        val API_BASE_URL = stringPreferencesKey("api_base_url")
        val HCE_ENABLED = booleanPreferencesKey("hce_enabled")
        val BIOMETRIC_LOCK_ENABLED = booleanPreferencesKey("biometric_lock_enabled")
        val AUTO_LOCK_MINUTES = intPreferencesKey("auto_lock_minutes")
        val BACKGROUND_SYNC_ENABLED = booleanPreferencesKey("background_sync_enabled")
        val LANGUAGE_CODE = stringPreferencesKey("language_code")
        val SYNC_CURSOR = stringPreferencesKey("sync_cursor")
        val CLOCK_DRIFT_MS = longPreferencesKey("clock_drift_ms")
        val CLOCK_TAMPERED = booleanPreferencesKey("clock_tampered")
        val CLOCK_CHECKED_AT = longPreferencesKey("clock_checked_at")
        val ENCRYPTED_ACCESS_TOKEN = stringPreferencesKey("enc_access_token")
        val ACTIVE_GPS_LOT = stringPreferencesKey("active_gps_lot")
    }

    val settings: Flow<AppSettingsData> = context.mineraProofDataStore.data.map { prefs ->
        AppSettingsData(
            apiBaseUrl = prefs[Keys.API_BASE_URL] ?: AppConfig.DEFAULT_API_BASE_URL,
            hceEnabled = prefs[Keys.HCE_ENABLED] ?: true,
            biometricLockEnabled = prefs[Keys.BIOMETRIC_LOCK_ENABLED] ?: true,
            autoLockMinutes = prefs[Keys.AUTO_LOCK_MINUTES] ?: 1,
            backgroundFifoSyncEnabled = prefs[Keys.BACKGROUND_SYNC_ENABLED] ?: true,
            languageCode = prefs[Keys.LANGUAGE_CODE] ?: "mn"
        )
    }

    val apiBaseUrl: Flow<String> = settings.map { it.apiBaseUrl }
    val hceEnabled: Flow<Boolean> = settings.map { it.hceEnabled }

    val clockDrift: Flow<ClockDriftStatus> = context.mineraProofDataStore.data.map { prefs ->
        ClockDriftStatus(
            driftMs = prefs[Keys.CLOCK_DRIFT_MS] ?: 0L,
            isTamperedFlag = prefs[Keys.CLOCK_TAMPERED] ?: false,
            lastCheckedUtcMs = prefs[Keys.CLOCK_CHECKED_AT] ?: 0L
        )
    }

    val activeGpsLot: Flow<String> = context.mineraProofDataStore.data.map { prefs ->
        prefs[Keys.ACTIVE_GPS_LOT] ?: "MP-2026-0418"
    }

    suspend fun getApiBaseUrlOnce(): String = apiBaseUrl.first()

    suspend fun setApiBaseUrl(url: String) {
        context.mineraProofDataStore.edit { it[Keys.API_BASE_URL] = url }
    }

    suspend fun setHceEnabled(enabled: Boolean) {
        context.mineraProofDataStore.edit { it[Keys.HCE_ENABLED] = enabled }
    }

    suspend fun setBiometricLockEnabled(enabled: Boolean) {
        context.mineraProofDataStore.edit { it[Keys.BIOMETRIC_LOCK_ENABLED] = enabled }
    }

    suspend fun setAutoLockMinutes(minutes: Int) {
        context.mineraProofDataStore.edit { it[Keys.AUTO_LOCK_MINUTES] = minutes.coerceIn(0, 60) }
    }

    suspend fun setBackgroundSyncEnabled(enabled: Boolean) {
        context.mineraProofDataStore.edit { it[Keys.BACKGROUND_SYNC_ENABLED] = enabled }
    }

    suspend fun setLanguageCode(code: String) {
        val clean = if (code == "en") "en" else "mn"
        context.mineraProofDataStore.edit { it[Keys.LANGUAGE_CODE] = clean }
    }

    suspend fun getSyncCursor(): String? = context.mineraProofDataStore.data.first()[Keys.SYNC_CURSOR]

    suspend fun setSyncCursor(cursor: String) {
        context.mineraProofDataStore.edit { it[Keys.SYNC_CURSOR] = cursor }
    }

    suspend fun setClockDrift(status: ClockDriftStatus) {
        context.mineraProofDataStore.edit {
            it[Keys.CLOCK_DRIFT_MS] = status.driftMs
            it[Keys.CLOCK_TAMPERED] = status.isTamperedFlag
            it[Keys.CLOCK_CHECKED_AT] = status.lastCheckedUtcMs
        }
    }

    suspend fun setActiveGpsLot(lotCode: String) {
        context.mineraProofDataStore.edit { it[Keys.ACTIVE_GPS_LOT] = lotCode }
    }

    suspend fun saveAccessToken(token: String) {
        val encrypted = keyManager.encryptSecret(token)
        context.mineraProofDataStore.edit { it[Keys.ENCRYPTED_ACCESS_TOKEN] = encrypted }
    }

    suspend fun getAccessToken(): String? {
        val enc = context.mineraProofDataStore.data.first()[Keys.ENCRYPTED_ACCESS_TOKEN] ?: return null
        return keyManager.decryptSecret(enc)
    }
}
