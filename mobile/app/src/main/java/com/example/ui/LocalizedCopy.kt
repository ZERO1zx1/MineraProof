package com.example.ui

/**
 * Live bilingual copy provider (Монгол / EN) driven by Settings -> Preferences -> Language.
 */
data class LocalizedCopy(
    val isEn: Boolean
) {
    val navPassport get() = if (isEn) "Passport" else "Паспорт"
    val navField get() = if (isEn) "Field" else "Талбай"
    val navSync get() = if (isEn) "Sync" else "Синк"
    val navProfile get() = if (isEn) "Profile" else "Профайл"

    val statusLan get() = if (isEn) "LAN" else "LAN"
    val statusOffline get() = if (isEn) "OFFLINE" else "ОФФЛАЙН"
    val statusSyncing get() = if (isEn) "Syncing…" else "Синк…"
    fun statusQueued(n: Int) = if (isEn) "$n Queued" else "$n Хүлээгдэж буй"
    fun statusConflict(n: Int) = if (isEn) "$n Conflict" else "$n Зөрүүтэй"

    // Tab 1: Passport
    val quickNfcTap get() = if (isEn) "NFC Tap" else "NFC Унших"
    val quickApproveLogin get() = if (isEn) "Approve Login" else "Нэвтрэлт"
    val quickScanQr get() = if (isEn) "Scan QR" else "QR Унших"
    val recentActivity get() = if (isEn) "Recent Activity" else "Сүүлийн үйлдлүүд"
    val noRecentActivity get() = if (isEn) "No signed activity yet" else "Одоогоор баталгаажсан үйлдэл алга"
    val activatePassport get() = if (isEn) "Bind Employee Passport" else "Паспорт идэвхжүүлэх"

    // Tab 2: Field Ops
    val fieldTitle get() = if (isEn) "Field Operations" else "Талбайн ажиллагаа"
    val activeLotCard get() = if (isEn) "Active Lot Dispatch" else "Идэвхтэй багцын бүртгэл"
    val lotCodeLabel get() = if (isEn) "Lot Code" else "Багцын код"
    val netWeightLabel get() = if (isEn) "Net Weight (t)" else "Цэвэр жин (тн)"
    val truckPlateLabel get() = if (isEn) "Truck Plate" else "Машины дугаар"
    val gateLabel get() = if (isEn) "Gate" else "Хаалга / Пост"
    val signAndSaveCta get() = if (isEn) "Sign & Save to Vault" else "Гарын үсэг зурж хадгалах"
    val gpsTrackerTitle get() = if (isEn) "GPS Route Tracker" else "GPS Маршрут бичигч"
    val gpsStartCta get() = if (isEn) "Start GPS Route (10s / 25m)" else "GPS маршрут эхлүүлэх"
    val gpsStopCta get() = if (isEn) "Stop GPS Tracker" else "GPS бичлэг зогсоох"
    val gpsRunningNote get() = if (isEn) "Signed checkpoints active (10s / 25m)" else "Гарын үсэгтэй бичлэг идэвхтэй (10с / 25м)"
    val gpsIdleNote get() = if (isEn) "Tracker paused" else "GPS бичлэг зогссон"
    val qrNfcVerifyTitle get() = if (isEn) "QR & NFC Verification" else "QR & NFC Шалгах"

    // Tab 3: Sync Queue
    val syncTitle get() = if (isEn) "Offline Sync Queue" else "Оффлайн синк дараалал"
    val syncNowCta get() = if (isEn) "Sync Now" else "Одоо синк хийх"
    val pendingSyncHeader get() = if (isEn) "Pending Sync" else "Синк хүлээгдэж буй"
    val conflictHeader get() = if (isEn) "409 Sync Conflicts" else "409 Синкийн зөрчил"
    val compareResolveCta get() = if (isEn) "Compare & Resolve" else "Харьцуулж шийдэх"
    val localColumnTitle get() = if (isEn) "Local Device" else "Утасны хувилбар"
    val serverColumnTitle get() = if (isEn) "Server Head" else "Серверийн толгой"
    val rebaseCta get() = if (isEn) "Rebase & Re-Sign" else "Шинэчлэн гарын үсэг зурах"
    val flagAdminCta get() = if (isEn) "Flag for Admin" else "Админд үлдээх"
    val queueEmpty get() = if (isEn) "Outbox empty — all records synced" else "Оффлайн дараалал хоосон — бүгд синк хийгдсэн"

    // Tab 4: Profile
    val profileTitle get() = if (isEn) "Employee Profile" else "Ажилтны профайл"
    val contractStatus get() = if (isEn) "Contract Status" else "Гэрээний төлөв"
    val statusActive get() = if (isEn) "Active" else "Идэвхтэй"
    val statusUnbound get() = if (isEn) "Unbound" else "Холбогдоогүй"
    val boundHardwareTitle get() = if (isEn) "Bound Hardware & Keys" else "Холбогдсон техник & түлхүүр"
    val hceEmulationTitle get() = if (isEn) "HCE Card Emulation" else "HCE Карт эмуляци"
    val hceEmulationDesc get() = if (isEn) "Emulate ISO-DEP passport on AID F04D494E45524101" else "Утас өөрөө ISO-DEP смарт карт болж ажиллана"
    val activeSessionsTitle get() = if (isEn) "Active Sessions" else "Идэвхтэй холболтууд"
    val signOutCta get() = if (isEn) "Sign Out" else "Гарах"
    val refreshSessions get() = if (isEn) "Refresh" else "Шинэчлэх"
    val noActiveSessions get() = if (isEn) "No remote sessions loaded from LAN server" else "Дотоод серверээс идэвхтэй холболт олдсонгүй"

    // Settings
    val settingsTitle get() = if (isEn) "Settings" else "Тохиргоо"
    val sectionConnection get() = if (isEn) "Connection" else "Холболт"
    val sectionSecurity get() = if (isEn) "Security" else "Аюулгүй байдал"
    val sectionOfflineField get() = if (isEn) "Offline & Field" else "Оффлайн & Талбай"
    val sectionPreferences get() = if (isEn) "Preferences" else "Тохируулга"
    val serverUrlLabel get() = if (isEn) "Private Server URL (adb reverse / LAN)" else "Дотоод серверийн хаяг (adb reverse / LAN)"
    val saveAndPingCta get() = if (isEn) "Save & Verify" else "Хадгалах & Шалгах"
    val tlsPinningLabel get() = if (isEn) "TLS 1.3 & Private CA Pinning" else "TLS 1.3 & Private CA Pinning"
    val biometricLockLabel get() = if (isEn) "StrongBox Biometric Lock" else "StrongBox Биометр түгжээ"
    val autoLockTimerLabel get() = if (isEn) "Auto-Lock Timer" else "Автомат түгжих хугацаа"
    val encryptedVaultLabel get() = if (isEn) "Encrypted Local Vault (AES-256-GCM)" else "Шифрлэгдсэн локал сан (AES-256-GCM)"
    val backgroundSyncLabel get() = if (isEn) "Background FIFO Sync" else "Арын FIFO синк"
    val gpsIntervalLabel get() = if (isEn) "GPS Interval" else "GPS бичлэгийн давтамж"
    val batteryExemptLabel get() = if (isEn) "Battery Optimization Exempt" else "Батарей хэмнэлтээс чөлөөлсөн"
    val languageLabel get() = if (isEn) "Language" else "Хэл"
    val unlockVaultTitle get() = if (isEn) "MineraProof Locked" else "MineraProof түгжигдсэн"
    val unlockVaultCta get() = if (isEn) "Unlock with Biometrics" else "Биометрээр нээх"
}
