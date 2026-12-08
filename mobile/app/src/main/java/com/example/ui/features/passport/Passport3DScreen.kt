package com.example.ui.features.passport

import androidx.compose.foundation.BorderStroke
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
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Key
import androidx.compose.material.icons.filled.Login
import androidx.compose.material.icons.filled.Nfc
import androidx.compose.material.icons.filled.QrCodeScanner
import androidx.compose.material.icons.outlined.History
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.example.data.local.OutboxEventEntity
import com.example.data.local.OutboxState
import com.example.ui.MineraProofUiState
import com.example.ui.theme.CopperPrimary
import com.example.ui.theme.EmeraldVerified
import com.example.ui.theme.JetBrainsMonoFamily
import com.example.ui.theme.OledVoid
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * Tab 1 · Passport Home:
 * - Interactive 3D Employee Contract Passport card (gyro/touch tilt & flip)
 * - 3 Quick Action CTAs: NFC Tap, Approve Login (60s 3-digit code), Scan QR
 * - Recent Activity feed backed by Room outbox_queue
 */
@Composable
fun Passport3DScreen(
    state: MineraProofUiState,
    onToggleHce: (Boolean) -> Unit,
    onOpenNfcScan: () -> Unit,
    onOpenRemoteLogin: () -> Unit,
    onOpenQrScan: () -> Unit,
    onOpenActivation: () -> Unit,
    modifier: Modifier = Modifier
) {
    val copy = state.copy

    Box(
        modifier = modifier
            .fillMaxSize()
            .drawBehind {
                drawCircle(
                    brush = Brush.radialGradient(
                        colors = listOf(
                            CopperPrimary.copy(alpha = 0.14f),
                            Color.Transparent
                        ),
                        center = Offset(size.width * 0.5f, size.height * 0.24f),
                        radius = size.width * 0.72f
                    ),
                    radius = size.width * 0.72f,
                    center = Offset(size.width * 0.5f, size.height * 0.24f)
                )
            },
        contentAlignment = Alignment.TopCenter
    ) {
        LazyColumn(
            modifier = Modifier
                .fillMaxSize()
                .widthIn(max = 580.dp),
            contentPadding = PaddingValues(horizontal = 20.dp, vertical = 12.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp)
        ) {
            // Hero 3D Smart Passport Card
            item {
                PassportCard3D(
                    passport = state.passport,
                    hceEnabled = state.hceEnabled,
                    onToggleHce = onToggleHce
                )
            }

            // One-tap Bind prompt if employee passport has not been activated yet
            if (state.passport == null) {
                item {
                    OutlinedButton(
                        onClick = onOpenActivation,
                        shape = RoundedCornerShape(16.dp),
                        border = BorderStroke(1.dp, MaterialTheme.colorScheme.primary.copy(alpha = 0.65f)),
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(50.dp)
                            .testTag("cta_activate_passport")
                    ) {
                        Icon(
                            imageVector = Icons.Filled.Key,
                            contentDescription = null,
                            modifier = Modifier.size(18.dp)
                        )
                        Spacer(modifier = Modifier.width(8.dp))
                        Text(
                            text = copy.activatePassport,
                            style = MaterialTheme.typography.labelLarge
                        )
                    }
                }
            }

            // 3 Quick Actions: NFC Tap, Approve Login, Scan QR
            item {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    QuickActionTile(
                        icon = Icons.Filled.Nfc,
                        label = copy.quickNfcTap,
                        isPrimary = true,
                        badge = null,
                        onClick = onOpenNfcScan,
                        modifier = Modifier
                            .weight(1f)
                            .testTag("cta_nfc_scan")
                    )
                    QuickActionTile(
                        icon = Icons.Filled.Login,
                        label = copy.quickApproveLogin,
                        isPrimary = false,
                        badge = state.activeLoginChallenge?.matchCode,
                        onClick = onOpenRemoteLogin,
                        modifier = Modifier
                            .weight(1f)
                            .testTag("cta_remote_login")
                    )
                    QuickActionTile(
                        icon = Icons.Filled.QrCodeScanner,
                        label = copy.quickScanQr,
                        isPrimary = false,
                        badge = null,
                        onClick = onOpenQrScan,
                        modifier = Modifier
                            .weight(1f)
                            .testTag("cta_quick_scan_qr")
                    )
                }
            }

            // Recent Activity Header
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
                    Surface(
                        shape = RoundedCornerShape(18.dp),
                        color = MaterialTheme.colorScheme.surface,
                        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
                        modifier = Modifier.fillMaxWidth()
                    ) {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 18.dp, vertical = 20.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(12.dp)
                        ) {
                            Icon(
                                imageVector = Icons.Outlined.History,
                                contentDescription = null,
                                tint = MaterialTheme.colorScheme.onSurfaceVariant,
                                modifier = Modifier.size(22.dp)
                            )
                            Text(
                                text = copy.noRecentActivity,
                                style = MaterialTheme.typography.bodyMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                        }
                    }
                }
            } else {
                items(state.outboxEvents.take(5), key = { it.idempotencyKey }) { event ->
                    RecentActivityRow(event = event)
                }
            }

            item { Spacer(modifier = Modifier.height(8.dp)) }
        }
    }
}

@Composable
private fun QuickActionTile(
    icon: ImageVector,
    label: String,
    isPrimary: Boolean,
    badge: String?,
    onClick: () -> Unit,
    modifier: Modifier = Modifier
) {
    Surface(
        onClick = onClick,
        shape = RoundedCornerShape(18.dp),
        color = if (isPrimary) {
            MaterialTheme.colorScheme.primary
        } else {
            MaterialTheme.colorScheme.surfaceContainerHigh
        },
        border = if (isPrimary) {
            null
        } else {
            BorderStroke(
                width = 1.dp,
                color = if (badge != null) CopperPrimary else MaterialTheme.colorScheme.outline
            )
        },
        modifier = modifier.height(78.dp)
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(horizontal = 8.dp, vertical = 10.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.Center
        ) {
            Icon(
                imageVector = icon,
                contentDescription = label,
                tint = if (isPrimary) OledVoid else CopperPrimary,
                modifier = Modifier.size(24.dp)
            )
            Spacer(modifier = Modifier.height(6.dp))
            Text(
                text = badge?.let { "$label · $it" } ?: label,
                style = MaterialTheme.typography.labelMedium,
                color = if (isPrimary) OledVoid else MaterialTheme.colorScheme.onSurface,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                textAlign = TextAlign.Center
            )
        }
    }
}

@Composable
private fun RecentActivityRow(event: OutboxEventEntity) {
    val timeFmt = remember { SimpleDateFormat("HH:mm", Locale.getDefault()) }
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
                .padding(horizontal = 16.dp, vertical = 13.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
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
                    modifier = Modifier.padding(horizontal = 9.dp, vertical = 4.dp)
                )
            }
        }
    }
}
