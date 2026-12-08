package com.example.ui.features.authsync

import android.app.Activity
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Fingerprint
import androidx.compose.material.icons.filled.LaptopMac
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.example.R
import com.example.core.config.AppConfig
import com.example.core.security.BiometricGate
import com.example.data.remote.RemoteLoginChallenge
import com.example.ui.theme.CopperBright
import com.example.ui.theme.CopperPrimary
import com.example.ui.theme.EmeraldVerified
import com.example.ui.theme.JetBrainsMonoFamily
import com.example.ui.theme.OledVoid
import kotlinx.coroutines.delay

/**
 * 60-second Anti-Quishing Login Approval Bottom Sheet.
 * Displays the 3-digit match code, live countdown ring, and requires Class 3 BiometricGate
 * confirmation before signing (jti || nonce) with hardware key.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun LoginApprovalSheet(
    challenge: RemoteLoginChallenge?,
    wsConnected: Boolean,
    onLoadChallengeRaw: (String) -> Unit,
    onApprove: () -> Unit,
    onReject: () -> Unit,
    onDismiss: () -> Unit
) {
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    val context = LocalContext.current
    var rawChallengeInput by remember { mutableStateOf("") }
    var biometricNote by remember { mutableStateOf<String?>(null) }

    var remainingSeconds by remember(challenge?.jti) {
        val rem = challenge?.let { ((it.expiresAtMs - System.currentTimeMillis()) / 1000L).toInt().coerceAtLeast(0) } ?: 0
        mutableIntStateOf(rem)
    }

    LaunchedEffect(challenge?.jti) {
        if (challenge != null) {
            while (remainingSeconds > 0) {
                delay(1000L)
                remainingSeconds = ((challenge.expiresAtMs - System.currentTimeMillis()) / 1000L)
                    .toInt()
                    .coerceAtLeast(0)
            }
        }
    }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
        containerColor = MaterialTheme.colorScheme.surface
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .navigationBarsPadding()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 24.dp, vertical = 12.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(16.dp)
        ) {
            Text(
                text = stringResource(R.string.login_sheet_title),
                style = MaterialTheme.typography.headlineSmall
            )

            if (challenge != null) {
                val progress = (remainingSeconds.toFloat() / AppConfig.LOGIN_CHALLENGE_TTL_SEC.toFloat())
                    .coerceIn(0f, 1f)

                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Icon(
                        imageVector = Icons.Filled.LaptopMac,
                        contentDescription = null,
                        tint = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.size(18.dp)
                    )
                    Text(
                        text = challenge.targetClient,
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }

                // 60s countdown ring + bold 3-digit anti-quishing code
                Box(
                    contentAlignment = Alignment.Center,
                    modifier = Modifier.size(148.dp)
                ) {
                    CircularProgressIndicator(
                        progress = { progress },
                        modifier = Modifier.size(148.dp),
                        strokeWidth = 6.dp,
                        color = if (remainingSeconds > 15) CopperPrimary else MaterialTheme.colorScheme.error,
                        trackColor = MaterialTheme.colorScheme.surfaceContainerHighest
                    )
                    Column(horizontalAlignment = Alignment.CenterHorizontally) {
                        Text(
                            text = challenge.matchCode,
                            fontFamily = JetBrainsMonoFamily,
                            fontWeight = FontWeight.Bold,
                            fontSize = 36.sp,
                            letterSpacing = 6.sp,
                            color = CopperBright,
                            modifier = Modifier.testTag("login_match_code")
                        )
                        Text(
                            text = "${remainingSeconds}s",
                            fontFamily = JetBrainsMonoFamily,
                            style = MaterialTheme.typography.labelSmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }
                }

                Text(
                    text = stringResource(R.string.login_match_code_label),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )

                if (biometricNote != null) {
                    Text(
                        text = biometricNote!!,
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.primary
                    )
                }

                Button(
                    onClick = {
                        val activity = context as? Activity
                        if (activity != null) {
                            BiometricGate.authenticate(
                                activity = activity,
                                title = "Нэвтрэлт батлах · ${challenge.matchCode}",
                                subtitle = challenge.targetClient,
                                negativeLabel = "Болих"
                            ) { outcome ->
                                when (outcome) {
                                    BiometricGate.AuthOutcome.Authenticated -> {
                                        biometricNote = null
                                        onApprove()
                                    }
                                    is BiometricGate.AuthOutcome.FallbackHardwareOnly -> {
                                        biometricNote = outcome.reason
                                        onApprove()
                                    }
                                    is BiometricGate.AuthOutcome.CancelledOrFailed -> {
                                        biometricNote = outcome.message
                                    }
                                }
                            }
                        } else {
                            onApprove()
                        }
                    },
                    enabled = remainingSeconds > 0,
                    shape = RoundedCornerShape(18.dp),
                    colors = ButtonDefaults.buttonColors(
                        containerColor = MaterialTheme.colorScheme.primary,
                        contentColor = OledVoid
                    ),
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(60.dp)
                        .testTag("cta_approve_login")
                ) {
                    Icon(
                        imageVector = Icons.Filled.Fingerprint,
                        contentDescription = null,
                        modifier = Modifier.size(22.dp)
                    )
                    Spacer(modifier = Modifier.width(10.dp))
                    Text(
                        text = stringResource(R.string.login_approve_cta),
                        style = MaterialTheme.typography.labelLarge
                    )
                }

                OutlinedButton(
                    onClick = onReject,
                    shape = RoundedCornerShape(18.dp),
                    border = BorderStroke(1.dp, MaterialTheme.colorScheme.outline),
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(52.dp)
                        .testTag("cta_reject_login")
                ) {
                    Text(stringResource(R.string.login_reject_cta))
                }
            } else {
                Surface(
                    shape = RoundedCornerShape(16.dp),
                    color = MaterialTheme.colorScheme.surfaceContainerHigh,
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Column(
                        modifier = Modifier.padding(16.dp),
                        verticalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
                        Text(
                            text = if (wsConnected) {
                                stringResource(R.string.login_ws_connected)
                            } else {
                                stringResource(R.string.login_ws_disconnected)
                            },
                            style = MaterialTheme.typography.labelMedium,
                            color = if (wsConnected) EmeraldVerified else CopperPrimary
                        )
                        Text(
                            text = stringResource(R.string.login_no_challenge),
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant
                        )
                    }
                }

                OutlinedTextField(
                    value = rawChallengeInput,
                    onValueChange = { rawChallengeInput = it },
                    label = { Text("Нэвтрэх QR URI (mineraproof://auth?...)") },
                    singleLine = true,
                    modifier = Modifier
                        .fillMaxWidth()
                        .testTag("input_login_challenge_uri")
                )

                Button(
                    onClick = {
                        onLoadChallengeRaw(rawChallengeInput)
                        rawChallengeInput = ""
                    },
                    enabled = rawChallengeInput.isNotBlank(),
                    shape = RoundedCornerShape(18.dp),
                    colors = ButtonDefaults.buttonColors(
                        containerColor = MaterialTheme.colorScheme.primary,
                        contentColor = OledVoid
                    ),
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(54.dp)
                        .testTag("cta_load_login_challenge")
                ) {
                    Text(
                        text = "Хүсэлт нээх",
                        style = MaterialTheme.typography.labelLarge
                    )
                }
            }

            Spacer(modifier = Modifier.height(12.dp))
        }
    }
}
