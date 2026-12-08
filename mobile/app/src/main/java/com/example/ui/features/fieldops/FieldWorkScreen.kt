package com.example.ui.features.fieldops

import android.Manifest
import android.content.pm.PackageManager
import android.os.Build
import android.view.ViewGroup
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.camera.core.CameraSelector
import androidx.camera.core.Preview
import androidx.camera.lifecycle.ProcessCameraProvider
import androidx.camera.view.PreviewView
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.CameraAlt
import androidx.compose.material.icons.filled.CheckCircle
import androidx.compose.material.icons.filled.GpsFixed
import androidx.compose.material.icons.filled.Inventory2
import androidx.compose.material.icons.filled.MyLocation
import androidx.compose.material.icons.filled.Nfc
import androidx.compose.material.icons.filled.QrCodeScanner
import androidx.compose.material.icons.filled.StopCircle
import androidx.compose.material.icons.outlined.History
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.ContextCompat
import androidx.lifecycle.compose.LocalLifecycleOwner
import com.example.R
import com.example.data.local.GpsCheckpointEntity
import com.example.data.local.OutboxEventEntity
import com.example.data.local.OutboxState
import com.example.data.sync.GpsForegroundService
import com.example.ui.FieldWorkTab
import com.example.ui.LocalizedCopy
import com.example.ui.MineraProofUiState
import com.example.ui.features.passport.NfcResultBanner
import com.example.ui.theme.CopperPrimary
import com.example.ui.theme.EmeraldVerified
import com.example.ui.theme.JetBrainsMonoFamily
import com.example.ui.theme.OledVoid
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * Tab 2 · Field Operations:
 * Active Lot Card (Lot Code, Net Weight, Truck Plate, Gate) + GPS Route Tracker (10s/25m signed)
 * + Dual CameraX QR / NFC Verification + Sign & Save to Vault CTA.
 */
@Composable
fun FieldWorkScreen(
    state: MineraProofUiState,
    selectedTab: FieldWorkTab,
    onSelectTab: (FieldWorkTab) -> Unit,
    onRecordLot: (lotCode: String, netWeight: String, truckPlate: String, gate: String) -> Unit,
    onUpdateGpsLot: (String) -> Unit,
    onVerifyPayload: (String) -> Unit,
    onOpenNfcSheet: () -> Unit,
    modifier: Modifier = Modifier
) {
    val context = LocalContext.current
    val copy = state.copy

    Box(
        modifier = modifier.fillMaxSize(),
        contentAlignment = Alignment.TopCenter
    ) {
        LazyColumn(
            modifier = Modifier
                .fillMaxSize()
                .widthIn(max = 600.dp),
            contentPadding = PaddingValues(horizontal = 20.dp, vertical = 12.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp)
        ) {
            item {
                Text(
                    text = copy.fieldTitle,
                    style = MaterialTheme.typography.headlineSmall
                )
            }

            item {
                SingleChoiceSegmentedButtonRow(modifier = Modifier.fillMaxWidth()) {
                    val tabs = listOf(
                        FieldWorkTab.LOT_DISPATCH to if (copy.isEn) "Lot" else "Ачилт",
                        FieldWorkTab.GPS_ROUTE to "GPS",
                        FieldWorkTab.VERIFY_SCAN to if (copy.isEn) "Verify" else "Шалгах"
                    )
                    tabs.forEachIndexed { idx, (tab, label) ->
                        SegmentedButton(
                            selected = selectedTab == tab,
                            onClick = { onSelectTab(tab) },
                            shape = SegmentedButtonDefaults.itemShape(index = idx, count = tabs.size),
                            modifier = Modifier.testTag("field_tab_${tab.name.lowercase()}")
                        ) {
                            Text(label, style = MaterialTheme.typography.labelMedium)
                        }
                    }
                }
            }

            item {
                when (selectedTab) {
                    FieldWorkTab.LOT_DISPATCH -> ActiveLotDispatchCard(
                        copy = copy,
                        onRecordLot = onRecordLot
                    )
                    FieldWorkTab.GPS_ROUTE -> GpsTrackingCard(
                        copy = copy,
                        activeLotCode = state.activeGpsLot,
                        isTracking = state.isGpsTracking,
                        recentCheckpoints = state.recentGpsCheckpoints,
                        onLotCodeChanged = onUpdateGpsLot,
                        onStartGps = { lot -> GpsForegroundService.start(context, lot) },
                        onStopGps = { GpsForegroundService.stop(context) }
                    )
                    FieldWorkTab.VERIFY_SCAN -> DualVerifyScannerCard(
                        copy = copy,
                        state = state,
                        onVerifyPayload = onVerifyPayload,
                        onOpenNfcSheet = onOpenNfcSheet
                    )
                }
            }

            item {
                Text(
                    text = copy.recentActivity,
                    style = MaterialTheme.typography.titleSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.padding(top = 4.dp)
                )
            }

            if (state.outboxEvents.isEmpty()) {
                item {
                    EmptyFieldHistoryCard(copy = copy)
                }
            } else {
                items(state.outboxEvents.take(8), key = { it.idempotencyKey }) { event ->
                    CompactEventRow(event = event)
                }
            }

            item { Spacer(modifier = Modifier.height(12.dp)) }
        }
    }
}

@Composable
private fun ActiveLotDispatchCard(
    copy: LocalizedCopy,
    onRecordLot: (lotCode: String, netWeight: String, truckPlate: String, gate: String) -> Unit
) {
    var lotCode by remember { mutableStateOf("") }
    var netWeight by remember { mutableStateOf("") }
    var truckPlate by remember { mutableStateOf("") }
    var gate by remember { mutableStateOf("") }

    Card(
        shape = RoundedCornerShape(22.dp),
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline)
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(20.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp)
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                Icon(
                    imageVector = Icons.Filled.Inventory2,
                    contentDescription = null,
                    tint = MaterialTheme.colorScheme.primary
                )
                Text(
                    text = copy.activeLotCard,
                    style = MaterialTheme.typography.titleMedium
                )
            }

            OutlinedTextField(
                value = lotCode,
                onValueChange = { lotCode = it.uppercase() },
                label = { Text(copy.lotCodeLabel) },
                placeholder = { Text("MP-2026-0418") },
                singleLine = true,
                modifier = Modifier
                    .fillMaxWidth()
                    .testTag("input_lot_code")
            )

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                OutlinedTextField(
                    value = netWeight,
                    onValueChange = { netWeight = it },
                    label = { Text(copy.netWeightLabel) },
                    placeholder = { Text("42.5") },
                    singleLine = true,
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Decimal),
                    modifier = Modifier
                        .weight(1f)
                        .testTag("input_weight_tonnes")
                )

                OutlinedTextField(
                    value = truckPlate,
                    onValueChange = { truckPlate = it.uppercase() },
                    label = { Text(copy.truckPlateLabel) },
                    placeholder = { Text("8824 УБА") },
                    singleLine = true,
                    modifier = Modifier
                        .weight(1f)
                        .testTag("input_truck_plate")
                )
            }

            OutlinedTextField(
                value = gate,
                onValueChange = { gate = it.uppercase() },
                label = { Text(copy.gateLabel) },
                placeholder = { Text("WEIGHBRIDGE #2") },
                singleLine = true,
                modifier = Modifier
                    .fillMaxWidth()
                    .testTag("input_site_zone")
            )

            Spacer(modifier = Modifier.height(4.dp))

            Button(
                onClick = {
                    onRecordLot(lotCode, netWeight, truckPlate, gate)
                    if (lotCode.trim().length >= 3 && (netWeight.toDoubleOrNull() ?: 0.0) > 0.0) {
                        lotCode = ""
                        netWeight = ""
                        truckPlate = ""
                    }
                },
                shape = RoundedCornerShape(18.dp),
                colors = ButtonDefaults.buttonColors(
                    containerColor = MaterialTheme.colorScheme.primary,
                    contentColor = OledVoid
                ),
                modifier = Modifier
                    .fillMaxWidth()
                    .height(60.dp)
                    .testTag("cta_sign_save_lot")
            ) {
                Icon(
                    imageVector = Icons.Filled.CheckCircle,
                    contentDescription = null,
                    modifier = Modifier.size(20.dp)
                )
                Spacer(modifier = Modifier.width(10.dp))
                Text(
                    text = copy.signAndSaveCta,
                    style = MaterialTheme.typography.labelLarge
                )
            }
        }
    }
}

@Composable
private fun GpsTrackingCard(
    copy: LocalizedCopy,
    activeLotCode: String,
    isTracking: Boolean,
    recentCheckpoints: List<GpsCheckpointEntity>,
    onLotCodeChanged: (String) -> Unit,
    onStartGps: (String) -> Unit,
    onStopGps: () -> Unit
) {
    val context = LocalContext.current
    var lotInput by remember(activeLotCode) { mutableStateOf(activeLotCode) }
    var permissionDeniedNote by remember { mutableStateOf(false) }

    val locationPermissionLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.RequestMultiplePermissions()
    ) { grants ->
        val fine = grants[Manifest.permission.ACCESS_FINE_LOCATION] == true
        val coarse = grants[Manifest.permission.ACCESS_COARSE_LOCATION] == true
        if (fine || coarse) {
            permissionDeniedNote = false
            onLotCodeChanged(lotInput)
            onStartGps(lotInput.ifBlank { "MP-2026-0418" })
        } else {
            permissionDeniedNote = true
        }
    }

    Card(
        shape = RoundedCornerShape(22.dp),
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
        border = BorderStroke(
            width = 1.dp,
            color = if (isTracking) EmeraldVerified.copy(alpha = 0.65f) else MaterialTheme.colorScheme.outline
        )
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(20.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp)
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        Icon(
                            imageVector = Icons.Filled.GpsFixed,
                            contentDescription = null,
                            tint = if (isTracking) EmeraldVerified else MaterialTheme.colorScheme.primary
                        )
                        Text(
                            text = copy.gpsTrackerTitle,
                            style = MaterialTheme.typography.titleMedium
                        )
                    }
                    Text(
                        text = if (isTracking) copy.gpsRunningNote else copy.gpsIdleNote,
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }

                Box(
                    modifier = Modifier
                        .size(10.dp)
                        .clip(CircleShape)
                        .background(if (isTracking) EmeraldVerified else MaterialTheme.colorScheme.outline)
                )
            }

            OutlinedTextField(
                value = lotInput,
                onValueChange = {
                    lotInput = it.uppercase()
                    onLotCodeChanged(lotInput)
                },
                enabled = !isTracking,
                label = { Text(copy.lotCodeLabel) },
                singleLine = true,
                modifier = Modifier
                    .fillMaxWidth()
                    .testTag("input_gps_lot_code")
            )

            if (permissionDeniedNote) {
                Text(
                    text = if (copy.isEn) "Location permission required" else "Байршлын зөвшөөрөл шаардлагатай",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.error
                )
            }

            Button(
                onClick = {
                    if (isTracking) {
                        onStopGps()
                    } else {
                        val fineGranted = ContextCompat.checkSelfPermission(
                            context,
                            Manifest.permission.ACCESS_FINE_LOCATION
                        ) == PackageManager.PERMISSION_GRANTED
                        if (fineGranted) {
                            onLotCodeChanged(lotInput)
                            onStartGps(lotInput.ifBlank { "MP-2026-0418" })
                        } else {
                            val perms = buildList {
                                add(Manifest.permission.ACCESS_FINE_LOCATION)
                                add(Manifest.permission.ACCESS_COARSE_LOCATION)
                                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                                    add(Manifest.permission.POST_NOTIFICATIONS)
                                }
                            }.toTypedArray()
                            locationPermissionLauncher.launch(perms)
                        }
                    }
                },
                shape = RoundedCornerShape(18.dp),
                colors = ButtonDefaults.buttonColors(
                    containerColor = if (isTracking) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.primary,
                    contentColor = if (isTracking) Color.White else OledVoid
                ),
                modifier = Modifier
                    .fillMaxWidth()
                    .height(60.dp)
                    .testTag("cta_toggle_gps")
            ) {
                Icon(
                    imageVector = if (isTracking) Icons.Filled.StopCircle else Icons.Filled.MyLocation,
                    contentDescription = null,
                    modifier = Modifier.size(22.dp)
                )
                Spacer(modifier = Modifier.width(10.dp))
                Text(
                    text = if (isTracking) copy.gpsStopCta else copy.gpsStartCta,
                    style = MaterialTheme.typography.labelLarge
                )
            }

            if (recentCheckpoints.isNotEmpty()) {
                val latest = recentCheckpoints.first()
                Surface(
                    shape = RoundedCornerShape(12.dp),
                    color = MaterialTheme.colorScheme.surfaceContainerHigh,
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Row(
                        modifier = Modifier.padding(12.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically
                    ) {
                        Text(
                            text = String.format(Locale.US, "%.5f, %.5f", latest.lat, latest.lon),
                            fontFamily = JetBrainsMonoFamily,
                            style = MaterialTheme.typography.bodySmall,
                            color = EmeraldVerified
                        )
                        Text(
                            text = "±${latest.accuracyM.toInt()}m · #${recentCheckpoints.size}",
                            fontFamily = JetBrainsMonoFamily,
                            style = MaterialTheme.typography.labelSmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun DualVerifyScannerCard(
    copy: LocalizedCopy,
    state: MineraProofUiState,
    onVerifyPayload: (String) -> Unit,
    onOpenNfcSheet: () -> Unit
) {
    val context = LocalContext.current
    var cameraPermissionGranted by remember {
        mutableStateOf(
            ContextCompat.checkSelfPermission(context, Manifest.permission.CAMERA) ==
                PackageManager.PERMISSION_GRANTED
        )
    }
    var showCameraPreview by remember { mutableStateOf(false) }
    var payloadInput by remember { mutableStateOf("") }

    val cameraPermissionLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.RequestPermission()
    ) { granted ->
        cameraPermissionGranted = granted
        if (granted) showCameraPreview = true
    }

    Card(
        shape = RoundedCornerShape(22.dp),
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surface),
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline)
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(20.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp)
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                Icon(
                    imageVector = Icons.Filled.QrCodeScanner,
                    contentDescription = null,
                    tint = MaterialTheme.colorScheme.primary
                )
                Text(
                    text = copy.qrNfcVerifyTitle,
                    style = MaterialTheme.typography.titleMedium
                )
            }

            if (showCameraPreview && cameraPermissionGranted) {
                CameraXPreviewBox(
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(210.dp)
                        .clip(RoundedCornerShape(16.dp))
                )
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                FilledTonalButton(
                    onClick = {
                        if (cameraPermissionGranted) {
                            showCameraPreview = !showCameraPreview
                        } else {
                            cameraPermissionLauncher.launch(Manifest.permission.CAMERA)
                        }
                    },
                    shape = RoundedCornerShape(16.dp),
                    modifier = Modifier
                        .weight(1f)
                        .height(54.dp)
                        .testTag("cta_camera_qr")
                ) {
                    Icon(
                        imageVector = Icons.Filled.CameraAlt,
                        contentDescription = null,
                        modifier = Modifier.size(18.dp)
                    )
                    Spacer(modifier = Modifier.width(8.dp))
                    Text(if (showCameraPreview) (if (copy.isEn) "Close" else "Хаах") else "Camera QR")
                }

                FilledTonalButton(
                    onClick = onOpenNfcSheet,
                    shape = RoundedCornerShape(16.dp),
                    modifier = Modifier
                        .weight(1f)
                        .height(54.dp)
                        .testTag("cta_field_nfc")
                ) {
                    Icon(
                        imageVector = Icons.Filled.Nfc,
                        contentDescription = null,
                        modifier = Modifier.size(18.dp)
                    )
                    Spacer(modifier = Modifier.width(8.dp))
                    Text(copy.quickNfcTap)
                }
            }

            OutlinedTextField(
                value = payloadInput,
                onValueChange = { payloadInput = it },
                label = { Text("MP1: QR / NTAG 424 SUN") },
                singleLine = true,
                modifier = Modifier
                    .fillMaxWidth()
                    .testTag("input_verify_payload")
            )

            Button(
                onClick = { onVerifyPayload(payloadInput) },
                enabled = payloadInput.isNotBlank(),
                shape = RoundedCornerShape(18.dp),
                colors = ButtonDefaults.buttonColors(
                    containerColor = MaterialTheme.colorScheme.primary,
                    contentColor = OledVoid
                ),
                modifier = Modifier
                    .fillMaxWidth()
                    .height(54.dp)
                    .testTag("cta_verify_payload")
            ) {
                Text(
                    text = stringResource(R.string.nfc_verify_button),
                    style = MaterialTheme.typography.labelLarge
                )
            }

            if (state.lastNfcResult != null) {
                NfcResultBanner(result = state.lastNfcResult)
            }
        }
    }
}

@Composable
private fun CameraXPreviewBox(modifier: Modifier = Modifier) {
    val context = LocalContext.current
    val lifecycleOwner = LocalLifecycleOwner.current
    val cameraCd = stringResource(R.string.cd_camera_preview)

    val scanAnim = rememberInfiniteTransition(label = "qr_scan_line")
    val lineY by scanAnim.animateFloat(
        initialValue = 0.12f,
        targetValue = 0.88f,
        animationSpec = infiniteRepeatable(
            animation = tween(1600, easing = LinearEasing),
            repeatMode = RepeatMode.Reverse
        ),
        label = "scan_line_y"
    )

    val cameraProviderFuture = remember { ProcessCameraProvider.getInstance(context) }

    Box(
        modifier = modifier
            .background(OledVoid)
            .semantics { contentDescription = cameraCd }
    ) {
        AndroidView(
            factory = { ctx ->
                PreviewView(ctx).apply {
                    layoutParams = ViewGroup.LayoutParams(
                        ViewGroup.LayoutParams.MATCH_PARENT,
                        ViewGroup.LayoutParams.MATCH_PARENT
                    )
                    scaleType = PreviewView.ScaleType.FILL_CENTER
                    cameraProviderFuture.addListener(
                        {
                            try {
                                val provider = cameraProviderFuture.get()
                                val preview = Preview.Builder().build().also {
                                    it.surfaceProvider = surfaceProvider
                                }
                                provider.unbindAll()
                                provider.bindToLifecycle(
                                    lifecycleOwner,
                                    CameraSelector.DEFAULT_BACK_CAMERA,
                                    preview
                                )
                            } catch (_: Exception) {
                            }
                        },
                        ContextCompat.getMainExecutor(ctx)
                    )
                }
            },
            modifier = Modifier.fillMaxSize()
        )

        DisposableEffect(Unit) {
            onDispose {
                try {
                    cameraProviderFuture.get().unbindAll()
                } catch (_: Exception) {
                }
            }
        }

        Canvas(modifier = Modifier.fillMaxSize()) {
            val y = size.height * lineY
            drawLine(
                color = CopperPrimary,
                start = Offset(size.width * 0.1f, y),
                end = Offset(size.width * 0.9f, y),
                strokeWidth = 2.dp.toPx()
            )
        }
    }
}

@Composable
private fun CompactEventRow(event: OutboxEventEntity) {
    val timeFmt = remember { SimpleDateFormat("HH:mm:ss", Locale.getDefault()) }
    val statusColor = when (event.state) {
        OutboxState.SYNCED -> EmeraldVerified
        OutboxState.CONFLICT, OutboxState.DEAD_LETTER -> MaterialTheme.colorScheme.error
        else -> CopperPrimary
    }

    Surface(
        shape = RoundedCornerShape(16.dp),
        color = MaterialTheme.colorScheme.surface,
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
        modifier = Modifier.fillMaxWidth()
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 14.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
                Text(
                    text = event.lotCode,
                    style = MaterialTheme.typography.titleSmall
                )
                Text(
                    text = "${event.eventType} · ${timeFmt.format(Date(event.createdAtMs))}",
                    fontFamily = JetBrainsMonoFamily,
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            }

            Surface(
                shape = RoundedCornerShape(999.dp),
                color = statusColor.copy(alpha = 0.16f)
            ) {
                Text(
                    text = event.state,
                    fontFamily = JetBrainsMonoFamily,
                    style = MaterialTheme.typography.labelSmall,
                    color = statusColor,
                    modifier = Modifier.padding(horizontal = 10.dp, vertical = 4.dp)
                )
            }
        }
    }
}

@Composable
private fun EmptyFieldHistoryCard(copy: LocalizedCopy) {
    Surface(
        shape = RoundedCornerShape(18.dp),
        color = MaterialTheme.colorScheme.surface,
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
        modifier = Modifier.fillMaxWidth()
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(24.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            Icon(
                imageVector = Icons.Outlined.History,
                contentDescription = null,
                tint = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.size(28.dp)
            )
            Text(
                text = copy.noRecentActivity,
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
        }
    }
}
