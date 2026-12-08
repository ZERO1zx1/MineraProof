package com.example.ui

import android.app.Application
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.example.core.crypto.StrongBoxKeyManager
import com.example.core.security.ClockDriftStatus
import com.example.data.LoginApprovalOutcome
import com.example.data.MineraProofRepository
import com.example.data.NfcVerificationResult
import com.example.data.local.AppPreferences
import com.example.data.local.AppSettingsData
import com.example.data.local.GpsCheckpointEntity
import com.example.data.local.LocalPassportEntity
import com.example.data.local.MineraProofDatabase
import com.example.data.local.OutboxEventEntity
import com.example.data.local.PassportRole
import com.example.data.remote.ActiveSessionDto
import com.example.data.remote.AuthWebSocketClient
import com.example.data.remote.RemoteLoginChallenge
import com.example.data.sync.GpsForegroundService
import com.example.data.sync.SyncEngine
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch

enum class AppDestination {
    PASSPORT,
    FIELD_OPS,
    SYNC_QUEUE,
    PROFILE
}

enum class FieldWorkTab {
    LOT_DISPATCH,
    GPS_ROUTE,
    VERIFY_SCAN
}

data class MineraProofUiState(
    val passport: LocalPassportEntity? = null,
    val hardwareStatus: StrongBoxKeyManager.KeyHardwareStatus? = null,
    val outboxEvents: List<OutboxEventEntity> = emptyList(),
    val pendingCount: Int = 0,
    val conflictCount: Int = 0,
    val recentGpsCheckpoints: List<GpsCheckpointEntity> = emptyList(),
    val settings: AppSettingsData = AppSettingsData(),
    val clockDrift: ClockDriftStatus = ClockDriftStatus(),
    val activeGpsLot: String = "MP-2026-0418",
    val isGpsTracking: Boolean = false,
    val isBackendOnline: Boolean = false,
    val isSyncing: Boolean = false,
    val wsConnected: Boolean = false,
    val activeLoginChallenge: RemoteLoginChallenge? = null,
    val activeSessions: List<ActiveSessionDto> = emptyList(),
    val isLoadingSessions: Boolean = false,
    val lastNfcResult: NfcVerificationResult? = null,
    val isAppLocked: Boolean = false,
    val statusBanner: String? = null
) {
    val apiBaseUrl: String get() = settings.apiBaseUrl
    val hceEnabled: Boolean get() = settings.hceEnabled
    val copy: LocalizedCopy get() = LocalizedCopy(isEn = settings.languageCode == "en")
}

class MineraProofViewModel(application: Application) : AndroidViewModel(application) {

    private val keyManager = StrongBoxKeyManager(application)
    private val database = MineraProofDatabase.getInstance(application)
    private val preferences = AppPreferences(application, keyManager)
    private val syncEngine = SyncEngine(database.dao(), preferences, keyManager)
    private val authWsClient = AuthWebSocketClient()

    private val repository = MineraProofRepository(
        dao = database.dao(),
        prefs = preferences,
        keyManager = keyManager,
        syncEngine = syncEngine,
        authWsClient = authWsClient
    )

    private val _hardwareStatus = MutableStateFlow<StrongBoxKeyManager.KeyHardwareStatus?>(null)
    private val _isBackendOnline = MutableStateFlow(false)
    private val _isSyncing = MutableStateFlow(false)
    private val _activeSessions = MutableStateFlow<List<ActiveSessionDto>>(emptyList())
    private val _isLoadingSessions = MutableStateFlow(false)
    private val _lastNfcResult = MutableStateFlow<NfcVerificationResult?>(null)
    private val _isAppLocked = MutableStateFlow(false)
    private val _statusBanner = MutableStateFlow<String?>(null)

    private val _selectedDestination = MutableStateFlow(AppDestination.PASSPORT)
    val selectedDestination: StateFlow<AppDestination> = _selectedDestination.asStateFlow()

    private val _selectedFieldTab = MutableStateFlow(FieldWorkTab.LOT_DISPATCH)
    val selectedFieldTab: StateFlow<FieldWorkTab> = _selectedFieldTab.asStateFlow()

    private val _isSettingsOpen = MutableStateFlow(false)
    val isSettingsOpen: StateFlow<Boolean> = _isSettingsOpen.asStateFlow()

    @Volatile
    private var lastBackgroundedAtMs: Long = 0L

    val uiState: StateFlow<MineraProofUiState> = combine(
        combine(
            repository.passport,
            _hardwareStatus,
            repository.outboxEvents,
            repository.pendingCount,
            repository.conflictCount
        ) { passport, hw, outbox, pending, conflicts ->
            CoreTuple(passport, hw, outbox, pending, conflicts)
        },
        combine(
            repository.recentGpsCheckpoints,
            repository.settings,
            repository.clockDrift,
            repository.activeGpsLot,
            _activeSessions
        ) { gps, settings, drift, gpsLot, sessions ->
            SettingsTuple(gps, settings, drift, gpsLot, sessions)
        },
        combine(
            GpsForegroundService.isTracking,
            _isBackendOnline,
            _isSyncing,
            repository.wsConnected,
            repository.activeLoginChallenge
        ) { tracking, online, syncing, ws, challenge ->
            RuntimeTuple(tracking, online, syncing, ws, challenge)
        },
        combine(
            _isLoadingSessions,
            _lastNfcResult,
            _isAppLocked,
            _statusBanner
        ) { loadingSessions, nfcRes, locked, banner ->
            OverlayTuple(loadingSessions, nfcRes, locked, banner)
        }
    ) { core, cfg, rt, ov ->
        MineraProofUiState(
            passport = core.passport,
            hardwareStatus = core.hw,
            outboxEvents = core.outbox,
            pendingCount = core.pending,
            conflictCount = core.conflicts,
            recentGpsCheckpoints = cfg.gps,
            settings = cfg.settings,
            clockDrift = cfg.drift,
            activeGpsLot = cfg.gpsLot,
            isGpsTracking = rt.tracking,
            isBackendOnline = rt.online || rt.ws,
            isSyncing = rt.syncing,
            wsConnected = rt.ws,
            activeLoginChallenge = rt.challenge,
            activeSessions = cfg.sessions,
            isLoadingSessions = ov.loadingSessions,
            lastNfcResult = ov.nfcRes,
            isAppLocked = ov.locked,
            statusBanner = ov.banner
        )
    }.stateIn(
        scope = viewModelScope,
        started = SharingStarted.WhileSubscribed(5_000L),
        initialValue = MineraProofUiState()
    )

    init {
        viewModelScope.launch {
            val hw = repository.initializeHardwareAndHce()
            _hardwareStatus.value = hw
            repository.connectAuthStream()
            syncEngine.checkHealthAndClockDrift().onSuccess {
                _isBackendOnline.value = true
                refreshActiveSessions()
            }
        }
    }

    fun selectDestination(destination: AppDestination) {
        _isSettingsOpen.value = false
        _selectedDestination.value = destination
        if (destination == AppDestination.PROFILE) {
            refreshActiveSessions()
        }
    }

    fun openSettings() {
        _isSettingsOpen.value = true
    }

    fun closeSettings() {
        _isSettingsOpen.value = false
    }

    fun openQrScannerFromPassport() {
        _isSettingsOpen.value = false
        _selectedFieldTab.value = FieldWorkTab.VERIFY_SCAN
        _selectedDestination.value = AppDestination.FIELD_OPS
    }

    fun selectFieldTab(tab: FieldWorkTab) {
        _selectedFieldTab.value = tab
    }

    fun onAppBackgrounded() {
        lastBackgroundedAtMs = System.currentTimeMillis()
    }

    fun onAppForegrounded() {
        val bgAt = lastBackgroundedAtMs
        if (bgAt == 0L) return
        val currentSettings = uiState.value.settings
        if (currentSettings.biometricLockEnabled && currentSettings.autoLockMinutes > 0) {
            val elapsedMs = System.currentTimeMillis() - bgAt
            if (elapsedMs >= currentSettings.autoLockMinutes * 60_000L) {
                _isAppLocked.value = true
            }
        }
    }

    fun unlockApp() {
        _isAppLocked.value = false
        lastBackgroundedAtMs = 0L
    }

    fun clearBanner() {
        _statusBanner.value = null
    }

    fun clearNfcResult() {
        _lastNfcResult.value = null
    }

    fun toggleHce(enabled: Boolean) {
        viewModelScope.launch {
            repository.setHceEnabled(enabled)
            _statusBanner.value = if (uiState.value.copy.isEn) {
                if (enabled) "HCE Card Emulation enabled" else "HCE Card Emulation disabled"
            } else {
                if (enabled) "HCE карт горим идэвхжлээ" else "HCE карт горим унтарлаа"
            }
        }
    }

    fun setBiometricLockEnabled(enabled: Boolean) {
        viewModelScope.launch { repository.setBiometricLockEnabled(enabled) }
    }

    fun setAutoLockMinutes(minutes: Int) {
        viewModelScope.launch { repository.setAutoLockMinutes(minutes) }
    }

    fun setBackgroundSyncEnabled(enabled: Boolean) {
        viewModelScope.launch { repository.setBackgroundSyncEnabled(enabled) }
    }

    fun setLanguageCode(code: String) {
        viewModelScope.launch { repository.setLanguageCode(code) }
    }

    fun bindPassport(
        fullName: String,
        contractNo: String,
        role: String,
        inviteToken: String,
        nfcUidHex: String?,
        onComplete: () -> Unit
    ) {
        viewModelScope.launch {
            val result = repository.bindPassport(fullName, contractNo, role, inviteToken, nfcUidHex)
            result.onSuccess { entity ->
                _selectedFieldTab.value = when (entity.role) {
                    PassportRole.DRIVER -> FieldWorkTab.GPS_ROUTE
                    PassportRole.INSPECTOR -> FieldWorkTab.VERIFY_SCAN
                    else -> FieldWorkTab.LOT_DISPATCH
                }
                _statusBanner.value = if (entity.isOfflineBound) {
                    "Паспорт оффлайн түлхүүрээр баталгаажлаа"
                } else {
                    "Паспорт сервертэй амжилттай холбогдлоо"
                }
                onComplete()
            }.onFailure { err ->
                _statusBanner.value = err.message ?: "Холболт амжилтгүй"
            }
        }
    }

    fun recordLotDispatch(
        lotCode: String,
        netWeightTonnes: String,
        truckPlate: String,
        gate: String
    ) {
        val cleanLot = lotCode.trim().uppercase()
        val weight = netWeightTonnes.trim().toDoubleOrNull()
        val cleanPlate = truckPlate.trim().uppercase()
        val cleanGate = gate.trim().uppercase()
        if (cleanLot.length < 3) {
            _statusBanner.value = "Багцын кодоо зөв оруулна уу (ж.нь MP-2026-0418)"
            return
        }
        if (weight == null || weight <= 0.0) {
            _statusBanner.value = "Цэвэр жин (тонн) эерэг тоо байх ёстой"
            return
        }
        viewModelScope.launch {
            repository.enqueueSignedFieldEvent(
                entityId = cleanLot,
                lotCode = cleanLot,
                eventType = "LOT_DISPATCH",
                payloadMap = mapOf(
                    "net_weight_tonnes" to weight,
                    "truck_plate" to cleanPlate.ifBlank { "UNSPECIFIED" },
                    "gate" to cleanGate.ifBlank { "GATE-1" }
                )
            )
            _statusBanner.value = "$cleanLot гарын үсэгтэйгээр хадгалагдлаа"
        }
    }

    fun updateActiveGpsLot(lotCode: String) {
        viewModelScope.launch { repository.setActiveGpsLot(lotCode) }
    }

    fun verifyNfcOrQr(rawPayload: String) {
        viewModelScope.launch {
            _lastNfcResult.value = repository.verifyNfcOrQrInput(rawPayload)
        }
    }

    fun parseAndLoadLoginChallenge(rawInput: String) {
        val parsed = repository.loadChallengeFromRawInput(rawInput)
        if (parsed == null) {
            _statusBanner.value = "Нэвтрэх хүсэлтийн формат буруу байна"
        }
    }

    fun approveActiveChallenge() {
        val challenge = repository.activeLoginChallenge.value ?: return
        viewModelScope.launch {
            when (val outcome = repository.approveLoginChallenge(challenge)) {
                is LoginApprovalOutcome.Approved -> _statusBanner.value = outcome.message
                is LoginApprovalOutcome.ReplayRejected -> _statusBanner.value = outcome.message
                is LoginApprovalOutcome.QueuedOrFailed -> _statusBanner.value = outcome.message
            }
        }
    }

    fun rejectActiveChallenge() {
        repository.clearActiveLoginChallenge()
        _statusBanner.value = "Нэвтрэх хүсэлтээс татгалзлаа"
    }

    fun triggerSyncNow() {
        if (_isSyncing.value) return
        viewModelScope.launch {
            _isSyncing.value = true
            try {
                val summary = repository.runSync()
                _isBackendOnline.value = summary.backendReachable
                _statusBanner.value = summary.message
                if (summary.backendReachable) {
                    refreshActiveSessions()
                }
            } finally {
                _isSyncing.value = false
            }
        }
    }

    fun updateServerUrl(rawUrl: String) {
        viewModelScope.launch {
            _isSyncing.value = true
            try {
                val res = repository.updateServerUrlAndPing(rawUrl)
                res.onSuccess {
                    _isBackendOnline.value = true
                    _statusBanner.value = "Дотоод сервер амжилттай холбогдлоо"
                    refreshActiveSessions()
                }.onFailure { err ->
                    _isBackendOnline.value = false
                    _statusBanner.value = err.message ?: "Серверт холбогдож чадсангүй"
                }
            } finally {
                _isSyncing.value = false
            }
        }
    }

    fun refreshActiveSessions() {
        viewModelScope.launch {
            _isLoadingSessions.value = true
            try {
                repository.fetchActiveSessions()
                    .onSuccess { sessions ->
                        _activeSessions.value = sessions
                        _isBackendOnline.value = true
                    }
                    .onFailure {
                        _activeSessions.value = emptyList()
                    }
            } finally {
                _isLoadingSessions.value = false
            }
        }
    }

    fun revokeRemoteSession(sessionId: String) {
        viewModelScope.launch {
            repository.revokeRemoteSession(sessionId)
                .onSuccess {
                    _activeSessions.value = _activeSessions.value.filterNot { it.id == sessionId }
                    _statusBanner.value = if (uiState.value.copy.isEn) {
                        "Session signed out remotely"
                    } else {
                        "Холболтыг зайнаас салгалаа"
                    }
                }
                .onFailure { err ->
                    _statusBanner.value = err.message ?: "Холболт салгаж чадсангүй"
                }
        }
    }

    fun rebaseConflict(event: OutboxEventEntity) {
        viewModelScope.launch {
            repository.rebaseConflict(event)
            _statusBanner.value = "${event.lotCode} шинэчлэн гарын үсэг зурлаа"
        }
    }

    fun flagConflictForAdmin(event: OutboxEventEntity) {
        viewModelScope.launch {
            repository.flagConflictForAdmin(event)
            _statusBanner.value = "${event.lotCode} админы хяналтад шилжлээ"
        }
    }

    override fun onCleared() {
        super.onCleared()
        repository.disconnectAuthStream()
    }

    private data class CoreTuple(
        val passport: LocalPassportEntity?,
        val hw: StrongBoxKeyManager.KeyHardwareStatus?,
        val outbox: List<OutboxEventEntity>,
        val pending: Int,
        val conflicts: Int
    )

    private data class SettingsTuple(
        val gps: List<GpsCheckpointEntity>,
        val settings: AppSettingsData,
        val drift: ClockDriftStatus,
        val gpsLot: String,
        val sessions: List<ActiveSessionDto>
    )

    private data class RuntimeTuple(
        val tracking: Boolean,
        val online: Boolean,
        val syncing: Boolean,
        val ws: Boolean,
        val challenge: RemoteLoginChallenge?
    )

    private data class OverlayTuple(
        val loadingSessions: Boolean,
        val nfcRes: NfcVerificationResult?,
        val locked: Boolean,
        val banner: String?
    )
}
