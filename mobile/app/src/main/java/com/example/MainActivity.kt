package com.example

import android.graphics.Color as AndroidColor
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Badge
import androidx.compose.material.icons.filled.Construction
import androidx.compose.material.icons.filled.Notifications
import androidx.compose.material.icons.filled.Person
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material.icons.filled.Sync
import androidx.compose.material.icons.outlined.Badge
import androidx.compose.material.icons.outlined.Construction
import androidx.compose.material.icons.outlined.Notifications
import androidx.compose.material.icons.outlined.Person
import androidx.compose.material.icons.outlined.Sync
import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationBarItemDefaults
import androidx.compose.material3.NavigationRail
import androidx.compose.material3.NavigationRailItem
import androidx.compose.material3.NavigationRailItemDefaults
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.example.core.nfc.NfcReaderController
import com.example.ui.AppDestination
import com.example.ui.MineraProofViewModel
import com.example.ui.components.AutoLockOverlay
import com.example.ui.components.SyncStatusPill
import com.example.ui.features.authsync.LoginApprovalSheet
import com.example.ui.features.authsync.SyncAndLoginScreen
import com.example.ui.features.fieldops.FieldWorkScreen
import com.example.ui.features.passport.ActivationBottomSheet
import com.example.ui.features.passport.NfcScanBottomSheet
import com.example.ui.features.passport.Passport3DScreen
import com.example.ui.features.profile.ProfileScreen
import com.example.ui.features.profile.SettingsScreen
import com.example.ui.theme.CopperPrimary
import com.example.ui.theme.MineraProofTheme
import com.example.ui.theme.OledVoid
import com.example.ui.theme.SpaceGroteskFamily

class MainActivity : ComponentActivity() {

    private val viewModel: MineraProofViewModel by viewModels()
    private lateinit var nfcReaderController: NfcReaderController

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge(
            statusBarStyle = SystemBarStyle.dark(AndroidColor.TRANSPARENT),
            navigationBarStyle = SystemBarStyle.dark(AndroidColor.TRANSPARENT)
        )
        nfcReaderController = NfcReaderController(this)

        setContent {
            MineraProofTheme {
                MineraProofAppShell(
                    viewModel = viewModel,
                    nfcReaderController = nfcReaderController
                )
            }
        }
    }

    override fun onPause() {
        super.onPause()
        nfcReaderController.stopReaderMode()
        viewModel.onAppBackgrounded()
    }

    override fun onResume() {
        super.onResume()
        viewModel.onAppForegrounded()
    }
}

@Composable
private fun MineraProofAppShell(
    viewModel: MineraProofViewModel,
    nfcReaderController: NfcReaderController
) {
    val state by viewModel.uiState.collectAsStateWithLifecycle()
    val destination by viewModel.selectedDestination.collectAsStateWithLifecycle()
    val fieldTab by viewModel.selectedFieldTab.collectAsStateWithLifecycle()
    val isSettingsOpen by viewModel.isSettingsOpen.collectAsStateWithLifecycle()
    val copy = state.copy

    var showActivationSheet by remember { mutableStateOf(false) }
    var showNfcSheet by remember { mutableStateOf(false) }
    var showLoginSheet by remember { mutableStateOf(false) }

    val snackbarHostState = remember { SnackbarHostState() }

    // System back closes Settings first, otherwise returns to Tab 1 (Passport)
    BackHandler(enabled = isSettingsOpen || destination != AppDestination.PASSPORT) {
        if (isSettingsOpen) {
            viewModel.closeSettings()
        } else {
            viewModel.selectDestination(AppDestination.PASSPORT)
        }
    }

    LaunchedEffect(state.activeLoginChallenge?.jti) {
        if (state.activeLoginChallenge != null) {
            showLoginSheet = true
        }
    }

    LaunchedEffect(state.statusBanner) {
        val msg = state.statusBanner
        if (!msg.isNullOrBlank()) {
            snackbarHostState.showSnackbar(msg)
            viewModel.clearBanner()
        }
    }

    DisposableEffect(showNfcSheet) {
        if (showNfcSheet && nfcReaderController.isNfcHardwareAvailable()) {
            nfcReaderController.startReaderMode { event ->
                when (event) {
                    is NfcReaderController.ScanEvent.SunTagRead -> {
                        viewModel.verifyNfcOrQr(event.payload.rawSource)
                    }
                    is NfcReaderController.ScanEvent.OfflineQrOrTextRead -> {
                        viewModel.verifyNfcOrQr(event.content)
                    }
                    is NfcReaderController.ScanEvent.StaticUidOnly -> {
                        viewModel.verifyNfcOrQr(event.uidHex)
                    }
                    is NfcReaderController.ScanEvent.Error -> {
                        viewModel.verifyNfcOrQr("")
                    }
                }
            }
        }
        onDispose {
            nfcReaderController.stopReaderMode()
        }
    }

    val syncBadgeCount = state.pendingCount + state.conflictCount
    val hasAlertNotification = state.activeLoginChallenge != null || state.conflictCount > 0

    Box(modifier = Modifier.fillMaxSize()) {
        BoxWithConstraints(modifier = Modifier.fillMaxSize()) {
            val useNavigationRail = maxWidth >= 600.dp

            val navItems = listOf(
                NavSpec(
                    dest = AppDestination.PASSPORT,
                    label = copy.navPassport,
                    selectedIcon = Icons.Filled.Badge,
                    unselectedIcon = Icons.Outlined.Badge,
                    badgeCount = 0,
                    tag = "nav_passport"
                ),
                NavSpec(
                    dest = AppDestination.FIELD_OPS,
                    label = copy.navField,
                    selectedIcon = Icons.Filled.Construction,
                    unselectedIcon = Icons.Outlined.Construction,
                    badgeCount = 0,
                    tag = "nav_field_ops"
                ),
                NavSpec(
                    dest = AppDestination.SYNC_QUEUE,
                    label = copy.navSync,
                    selectedIcon = Icons.Filled.Sync,
                    unselectedIcon = Icons.Outlined.Sync,
                    badgeCount = syncBadgeCount,
                    tag = "nav_sync_queue"
                ),
                NavSpec(
                    dest = AppDestination.PROFILE,
                    label = copy.navProfile,
                    selectedIcon = Icons.Filled.Person,
                    unselectedIcon = Icons.Outlined.Person,
                    badgeCount = 0,
                    tag = "nav_profile"
                )
            )

            Scaffold(
                containerColor = MaterialTheme.colorScheme.background,
                contentWindowInsets = WindowInsets.safeDrawing,
                snackbarHost = { SnackbarHost(hostState = snackbarHostState) },
                topBar = {
                    if (!isSettingsOpen) {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .statusBarsPadding()
                                .padding(start = 20.dp, end = 8.dp, top = 10.dp, bottom = 8.dp),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Text(
                                text = stringResource(R.string.app_name),
                                fontFamily = SpaceGroteskFamily,
                                fontWeight = FontWeight.Bold,
                                fontSize = 20.sp,
                                letterSpacing = 0.4.sp,
                                color = MaterialTheme.colorScheme.onBackground
                            )

                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(2.dp)
                            ) {
                                SyncStatusPill(
                                    copy = copy,
                                    isOnline = state.isBackendOnline,
                                    isSyncing = state.isSyncing,
                                    pendingCount = state.pendingCount,
                                    conflictCount = state.conflictCount,
                                    onClick = { viewModel.selectDestination(AppDestination.SYNC_QUEUE) }
                                )

                                // Notification Bell (Login Challenge / Conflict Alert)
                                IconButton(
                                    onClick = {
                                        if (state.activeLoginChallenge != null) {
                                            showLoginSheet = true
                                        } else if (state.conflictCount > 0) {
                                            viewModel.selectDestination(AppDestination.SYNC_QUEUE)
                                        } else {
                                            showLoginSheet = true
                                        }
                                    },
                                    modifier = Modifier.testTag("top_bell_button")
                                ) {
                                    BadgedBox(
                                        badge = {
                                            if (hasAlertNotification) {
                                                Badge(containerColor = CopperPrimary)
                                            }
                                        }
                                    ) {
                                        Icon(
                                            imageVector = if (hasAlertNotification) {
                                                Icons.Filled.Notifications
                                            } else {
                                                Icons.Outlined.Notifications
                                            },
                                            contentDescription = "Notifications",
                                            tint = if (hasAlertNotification) {
                                                CopperPrimary
                                            } else {
                                                MaterialTheme.colorScheme.onSurfaceVariant
                                            }
                                        )
                                    }
                                }

                                // Settings Gear Button
                                IconButton(
                                    onClick = viewModel::openSettings,
                                    modifier = Modifier.testTag("top_settings_button")
                                ) {
                                    Icon(
                                        imageVector = Icons.Filled.Settings,
                                        contentDescription = stringResource(R.string.cd_settings),
                                        tint = MaterialTheme.colorScheme.onSurfaceVariant
                                    )
                                }
                            }
                        }
                    }
                },
                bottomBar = {
                    if (!useNavigationRail && !isSettingsOpen) {
                        NavigationBar(
                            containerColor = MaterialTheme.colorScheme.surface,
                            tonalElevation = 0.dp
                        ) {
                            navItems.forEach { item ->
                                val selected = destination == item.dest
                                NavigationBarItem(
                                    selected = selected,
                                    onClick = { viewModel.selectDestination(item.dest) },
                                    icon = {
                                        NavIconWithBadge(item = item, selected = selected)
                                    },
                                    label = { Text(item.label, style = MaterialTheme.typography.labelMedium) },
                                    colors = NavigationBarItemDefaults.colors(
                                        selectedIconColor = OledVoid,
                                        selectedTextColor = CopperPrimary,
                                        indicatorColor = CopperPrimary,
                                        unselectedIconColor = MaterialTheme.colorScheme.onSurfaceVariant,
                                        unselectedTextColor = MaterialTheme.colorScheme.onSurfaceVariant
                                    ),
                                    modifier = Modifier.testTag(item.tag)
                                )
                            }
                        }
                    }
                }
            ) { innerPadding ->
                Row(
                    modifier = Modifier
                        .fillMaxSize()
                        .padding(innerPadding)
                ) {
                    if (useNavigationRail && !isSettingsOpen) {
                        NavigationRail(
                            containerColor = MaterialTheme.colorScheme.surface,
                            modifier = Modifier.fillMaxHeight()
                        ) {
                            navItems.forEach { item ->
                                val selected = destination == item.dest
                                NavigationRailItem(
                                    selected = selected,
                                    onClick = { viewModel.selectDestination(item.dest) },
                                    icon = {
                                        NavIconWithBadge(item = item, selected = selected)
                                    },
                                    label = { Text(item.label) },
                                    colors = NavigationRailItemDefaults.colors(
                                        selectedIconColor = OledVoid,
                                        selectedTextColor = CopperPrimary,
                                        indicatorColor = CopperPrimary
                                    ),
                                    modifier = Modifier.testTag(item.tag)
                                )
                            }
                        }
                    }

                    Box(modifier = Modifier.weight(1f)) {
                        if (isSettingsOpen) {
                            SettingsScreen(
                                state = state,
                                onNavigateBack = viewModel::closeSettings,
                                onUpdateServerUrl = viewModel::updateServerUrl,
                                onToggleBiometricLock = viewModel::setBiometricLockEnabled,
                                onSelectAutoLockMinutes = viewModel::setAutoLockMinutes,
                                onToggleBackgroundSync = viewModel::setBackgroundSyncEnabled,
                                onSelectLanguage = viewModel::setLanguageCode
                            )
                        } else {
                            when (destination) {
                                AppDestination.PASSPORT -> Passport3DScreen(
                                    state = state,
                                    onToggleHce = viewModel::toggleHce,
                                    onOpenNfcScan = {
                                        viewModel.clearNfcResult()
                                        showNfcSheet = true
                                    },
                                    onOpenRemoteLogin = { showLoginSheet = true },
                                    onOpenQrScan = viewModel::openQrScannerFromPassport,
                                    onOpenActivation = { showActivationSheet = true }
                                )
                                AppDestination.FIELD_OPS -> FieldWorkScreen(
                                    state = state,
                                    selectedTab = fieldTab,
                                    onSelectTab = viewModel::selectFieldTab,
                                    onRecordLot = viewModel::recordLotDispatch,
                                    onUpdateGpsLot = viewModel::updateActiveGpsLot,
                                    onVerifyPayload = viewModel::verifyNfcOrQr,
                                    onOpenNfcSheet = {
                                        viewModel.clearNfcResult()
                                        showNfcSheet = true
                                    }
                                )
                                AppDestination.SYNC_QUEUE -> SyncAndLoginScreen(
                                    state = state,
                                    onSyncNow = viewModel::triggerSyncNow,
                                    onOpenLoginSheet = { showLoginSheet = true },
                                    onRebaseConflict = viewModel::rebaseConflict,
                                    onFlagConflictForAdmin = viewModel::flagConflictForAdmin
                                )
                                AppDestination.PROFILE -> ProfileScreen(
                                    state = state,
                                    onToggleHce = viewModel::toggleHce,
                                    onOpenActivation = { showActivationSheet = true },
                                    onRefreshSessions = viewModel::refreshActiveSessions,
                                    onSignOutSession = viewModel::revokeRemoteSession
                                )
                            }
                        }
                    }
                }
            }
        }

        if (state.isAppLocked) {
            AutoLockOverlay(
                copy = copy,
                onUnlocked = viewModel::unlockApp
            )
        }
    }

    if (showActivationSheet) {
        ActivationBottomSheet(
            existingPassport = state.passport,
            onDismiss = { showActivationSheet = false },
            onSubmitBind = { name, contract, role, token, uid ->
                viewModel.bindPassport(name, contract, role, token, uid) {
                    showActivationSheet = false
                }
            }
        )
    }

    if (showNfcSheet) {
        NfcScanBottomSheet(
            nfcHardwareAvailable = nfcReaderController.isNfcHardwareAvailable(),
            nfcEnabled = nfcReaderController.isNfcEnabled(),
            lastResult = state.lastNfcResult,
            onVerifyRawSun = viewModel::verifyNfcOrQr,
            onDismiss = { showNfcSheet = false }
        )
    }

    if (showLoginSheet) {
        LoginApprovalSheet(
            challenge = state.activeLoginChallenge,
            wsConnected = state.wsConnected,
            onLoadChallengeRaw = viewModel::parseAndLoadLoginChallenge,
            onApprove = {
                viewModel.approveActiveChallenge()
                showLoginSheet = false
            },
            onReject = {
                viewModel.rejectActiveChallenge()
                showLoginSheet = false
            },
            onDismiss = { showLoginSheet = false }
        )
    }
}

@Composable
private fun NavIconWithBadge(item: NavSpec, selected: Boolean) {
    if (item.badgeCount > 0) {
        BadgedBox(
            badge = {
                Badge(
                    containerColor = MaterialTheme.colorScheme.error,
                    contentColor = MaterialTheme.colorScheme.onError
                ) {
                    Text(if (item.badgeCount > 99) "99+" else item.badgeCount.toString())
                }
            }
        ) {
            Icon(
                imageVector = if (selected) item.selectedIcon else item.unselectedIcon,
                contentDescription = item.label
            )
        }
    } else {
        Icon(
            imageVector = if (selected) item.selectedIcon else item.unselectedIcon,
            contentDescription = item.label
        )
    }
}

private data class NavSpec(
    val dest: AppDestination,
    val label: String,
    val selectedIcon: androidx.compose.ui.graphics.vector.ImageVector,
    val unselectedIcon: androidx.compose.ui.graphics.vector.ImageVector,
    val badgeCount: Int,
    val tag: String
)
