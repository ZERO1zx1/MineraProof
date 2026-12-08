package com.example.ui.features.profile

import androidx.compose.foundation.BorderStroke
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
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.Logout
import androidx.compose.material.icons.filled.Badge
import androidx.compose.material.icons.filled.Computer
import androidx.compose.material.icons.filled.Fingerprint
import androidx.compose.material.icons.filled.Key
import androidx.compose.material.icons.filled.Nfc
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material.icons.filled.VerifiedUser
import androidx.compose.material.icons.outlined.Devices
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import com.example.data.remote.ActiveSessionDto
import com.example.ui.LocalizedCopy
import com.example.ui.MineraProofUiState
import com.example.ui.theme.CopperPrimary
import com.example.ui.theme.EmeraldVerified
import com.example.ui.theme.JetBrainsMonoFamily
import com.example.ui.theme.OledVoid

/**
 * Tab 4 · Employee Profile:
 * - Employee Contract Status (Active / Unbound) & Bind action
 * - Bound Hardware & Keys: NTAG 424 DNA counter, StrongBox/TEE Biometric Key, HCE Card Emulation switch
 * - Active Sessions (GET /api/v1/sessions) with remote Sign Out (DELETE /api/v1/sessions/{id})
 */
@Composable
fun ProfileScreen(
    state: MineraProofUiState,
    onToggleHce: (Boolean) -> Unit,
    onOpenActivation: () -> Unit,
    onRefreshSessions: () -> Unit,
    onSignOutSession: (String) -> Unit,
    modifier: Modifier = Modifier
) {
    val copy = state.copy
    val passport = state.passport
    val hw = state.hardwareStatus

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
                    text = copy.profileTitle,
                    style = MaterialTheme.typography.headlineSmall
                )
            }

            // 1. Employee Contract Identity Card
            item {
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
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(12.dp)
                            ) {
                                Box(
                                    modifier = Modifier
                                        .size(48.dp)
                                        .clip(CircleShape)
                                        .background(CopperPrimary.copy(alpha = 0.16f)),
                                    contentAlignment = Alignment.Center
                                ) {
                                    Icon(
                                        imageVector = Icons.Filled.Badge,
                                        contentDescription = null,
                                        tint = CopperPrimary,
                                        modifier = Modifier.size(24.dp)
                                    )
                                }
                                Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                                    Text(
                                        text = passport?.fullName ?: (if (copy.isEn) "Unbound Device" else "Холбогдоогүй төхөөрөмж"),
                                        style = MaterialTheme.typography.titleMedium
                                    )
                                    Text(
                                        text = passport?.let { "${it.role} · #${it.contractNo}" }
                                            ?: copy.statusUnbound,
                                        fontFamily = JetBrainsMonoFamily,
                                        style = MaterialTheme.typography.labelSmall,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant
                                    )
                                }
                            }

                            Surface(
                                shape = RoundedCornerShape(999.dp),
                                color = if (passport != null) {
                                    EmeraldVerified.copy(alpha = 0.16f)
                                } else {
                                    CopperPrimary.copy(alpha = 0.16f)
                                }
                            ) {
                                Text(
                                    text = if (passport != null) copy.statusActive else copy.statusUnbound,
                                    style = MaterialTheme.typography.labelSmall,
                                    color = if (passport != null) EmeraldVerified else CopperPrimary,
                                    modifier = Modifier.padding(horizontal = 10.dp, vertical = 4.dp)
                                )
                            }
                        }

                        OutlinedButton(
                            onClick = onOpenActivation,
                            shape = RoundedCornerShape(14.dp),
                            border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline),
                            modifier = Modifier
                                .fillMaxWidth()
                                .height(48.dp)
                                .testTag("profile_bind_button")
                        ) {
                            Icon(
                                imageVector = Icons.Filled.Key,
                                contentDescription = null,
                                modifier = Modifier.size(18.dp)
                            )
                            Spacer(modifier = Modifier.width(8.dp))
                            Text(copy.activatePassport)
                        }
                    }
                }
            }

            // 2. Bound Hardware & Keys Card
            item {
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
                        Text(
                            text = copy.boundHardwareTitle,
                            style = MaterialTheme.typography.titleMedium
                        )

                        // NTAG 424 DNA Row
                        HardwareInfoRow(
                            icon = Icons.Filled.Nfc,
                            iconTint = CopperPrimary,
                            title = "NTAG 424 DNA",
                            subtitle = if (!passport?.nfcUidHex.isNullOrBlank()) {
                                "UID ${passport!!.nfcUidHex} · Counter #${passport.nfcLastCtr.toString().padStart(4, '0')}"
                            } else {
                                "Counter #${(passport?.nfcLastCtr ?: 0).toString().padStart(4, '0')} · Ready"
                            },
                            statusBadge = if (passport != null) copy.statusActive else copy.statusUnbound,
                            statusColor = if (passport != null) EmeraldVerified else CopperPrimary
                        )

                        HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)

                        // StrongBox / TEE Biometric Key Row
                        HardwareInfoRow(
                            icon = Icons.Filled.Fingerprint,
                            iconTint = EmeraldVerified,
                            title = if (hw?.isStrongBoxBacked == true) "StrongBox Biometric Key" else "TEE Hardware Keystore",
                            subtitle = hw?.publicKeyFingerprint ?: "Initializing…",
                            statusBadge = copy.statusActive,
                            statusColor = EmeraldVerified
                        )

                        HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)

                        // HCE Card Emulation Toggle Row
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Row(
                                modifier = Modifier.weight(1f),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(12.dp)
                            ) {
                                Icon(
                                    imageVector = Icons.Filled.VerifiedUser,
                                    contentDescription = null,
                                    tint = if (state.hceEnabled) EmeraldVerified else MaterialTheme.colorScheme.onSurfaceVariant,
                                    modifier = Modifier.size(22.dp)
                                )
                                Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                                    Text(
                                        text = copy.hceEmulationTitle,
                                        style = MaterialTheme.typography.titleSmall
                                    )
                                    Text(
                                        text = copy.hceEmulationDesc,
                                        style = MaterialTheme.typography.bodySmall,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant
                                    )
                                }
                            }

                            Switch(
                                checked = state.hceEnabled,
                                onCheckedChange = onToggleHce,
                                modifier = Modifier.testTag("profile_hce_switch"),
                                colors = SwitchDefaults.colors(
                                    checkedThumbColor = OledVoid,
                                    checkedTrackColor = EmeraldVerified
                                )
                            )
                        }
                    }
                }
            }

            // 3. Active Sessions Header (GET /api/v1/sessions)
            item {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text(
                        text = copy.activeSessionsTitle,
                        style = MaterialTheme.typography.titleSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                    IconButton(
                        onClick = onRefreshSessions,
                        modifier = Modifier.testTag("cta_refresh_sessions")
                    ) {
                        if (state.isLoadingSessions) {
                            CircularProgressIndicator(
                                modifier = Modifier.size(18.dp),
                                strokeWidth = 2.dp
                            )
                        } else {
                            Icon(
                                imageVector = Icons.Filled.Refresh,
                                contentDescription = copy.refreshSessions,
                                tint = CopperPrimary
                            )
                        }
                    }
                }
            }

            if (state.activeSessions.isEmpty()) {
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
                                imageVector = Icons.Outlined.Devices,
                                contentDescription = null,
                                tint = MaterialTheme.colorScheme.onSurfaceVariant,
                                modifier = Modifier.size(22.dp)
                            )
                            Text(
                                text = copy.noActiveSessions,
                                style = MaterialTheme.typography.bodyMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                        }
                    }
                }
            } else {
                items(state.activeSessions.filter { it.revokedAt.isNullOrBlank() }, key = { it.id }) { session ->
                    ActiveSessionRow(
                        copy = copy,
                        session = session,
                        onSignOut = { onSignOutSession(session.id) }
                    )
                }
            }

            item { Spacer(modifier = Modifier.height(12.dp)) }
        }
    }
}

@Composable
private fun HardwareInfoRow(
    icon: androidx.compose.ui.graphics.vector.ImageVector,
    iconTint: androidx.compose.ui.graphics.Color,
    title: String,
    subtitle: String,
    statusBadge: String,
    statusColor: androidx.compose.ui.graphics.Color
) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically
    ) {
        Row(
            modifier = Modifier.weight(1f),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp)
        ) {
            Icon(
                imageVector = icon,
                contentDescription = null,
                tint = iconTint,
                modifier = Modifier.size(22.dp)
            )
            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(text = title, style = MaterialTheme.typography.titleSmall)
                Text(
                    text = subtitle,
                    fontFamily = JetBrainsMonoFamily,
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            }
        }
        Surface(
            shape = RoundedCornerShape(999.dp),
            color = statusColor.copy(alpha = 0.16f)
        ) {
            Text(
                text = statusBadge,
                style = MaterialTheme.typography.labelSmall,
                color = statusColor,
                modifier = Modifier.padding(horizontal = 9.dp, vertical = 4.dp)
            )
        }
    }
}

@Composable
private fun ActiveSessionRow(
    copy: LocalizedCopy,
    session: ActiveSessionDto,
    onSignOut: () -> Unit
) {
    Surface(
        shape = RoundedCornerShape(16.dp),
        color = MaterialTheme.colorScheme.surface,
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
        modifier = Modifier.fillMaxWidth()
    ) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 12.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Row(
                modifier = Modifier.weight(1f),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(12.dp)
            ) {
                Icon(
                    imageVector = Icons.Filled.Computer,
                    contentDescription = null,
                    tint = CopperPrimary,
                    modifier = Modifier.size(22.dp)
                )
                Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Text(
                        text = session.deviceLabel.ifBlank { session.clientType },
                        style = MaterialTheme.typography.titleSmall
                    )
                    Text(
                        text = listOfNotNull(
                            session.clientType.takeIf { it.isNotBlank() },
                            session.ipAddress?.takeIf { it.isNotBlank() },
                            session.expiresAt?.takeIf { it.isNotBlank() }?.take(16)
                        ).joinToString(" · "),
                        fontFamily = JetBrainsMonoFamily,
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }
            }

            TextButton(
                onClick = onSignOut,
                modifier = Modifier.testTag("sign_out_session_${session.id}")
            ) {
                Icon(
                    imageVector = Icons.AutoMirrored.Filled.Logout,
                    contentDescription = copy.signOutCta,
                    tint = MaterialTheme.colorScheme.error,
                    modifier = Modifier.size(16.dp)
                )
                Spacer(modifier = Modifier.width(4.dp))
                Text(
                    text = copy.signOutCta,
                    style = MaterialTheme.typography.labelMedium,
                    color = MaterialTheme.colorScheme.error
                )
            }
        }
    }
}
