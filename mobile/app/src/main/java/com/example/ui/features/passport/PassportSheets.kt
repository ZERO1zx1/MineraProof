package com.example.ui.features.passport

import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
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
import androidx.compose.material.icons.filled.CheckCircle
import androidx.compose.material.icons.filled.Error
import androidx.compose.material.icons.filled.Nfc
import androidx.compose.material.icons.filled.Warning
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.example.R
import com.example.data.NfcVerificationResult
import com.example.data.local.LocalPassportEntity
import com.example.data.local.PassportRole
import com.example.ui.theme.CopperPrimary
import com.example.ui.theme.EmeraldVerified
import com.example.ui.theme.JetBrainsMonoFamily
import com.example.ui.theme.OledVoid

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ActivationBottomSheet(
    existingPassport: LocalPassportEntity?,
    onDismiss: () -> Unit,
    onSubmitBind: (fullName: String, contractNo: String, role: String, inviteToken: String, nfcUid: String?) -> Unit
) {
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    var fullName by remember { mutableStateOf(existingPassport?.fullName.orEmpty()) }
    var contractNo by remember { mutableStateOf(existingPassport?.contractNo.orEmpty()) }
    var inviteToken by remember { mutableStateOf("") }
    var nfcUid by remember { mutableStateOf(existingPassport?.nfcUidHex.orEmpty()) }
    var selectedRole by remember { mutableStateOf(existingPassport?.role ?: PassportRole.OPERATOR) }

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
                .padding(horizontal = 24.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp)
        ) {
            Text(
                text = stringResource(R.string.activation_title),
                style = MaterialTheme.typography.headlineSmall
            )
            Text(
                text = stringResource(R.string.activation_subtitle),
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )

            OutlinedTextField(
                value = fullName,
                onValueChange = { fullName = it },
                label = { Text(stringResource(R.string.activation_full_name)) },
                singleLine = true,
                modifier = Modifier
                    .fillMaxWidth()
                    .testTag("input_full_name")
            )

            OutlinedTextField(
                value = contractNo,
                onValueChange = { contractNo = it },
                label = { Text(stringResource(R.string.activation_contract_no)) },
                placeholder = { Text("MP-2026-0412") },
                singleLine = true,
                modifier = Modifier
                    .fillMaxWidth()
                    .testTag("input_contract_no")
            )

            Text(
                text = stringResource(R.string.activation_role_label),
                style = MaterialTheme.typography.labelMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                val roles = listOf(
                    PassportRole.OPERATOR to stringResource(R.string.passport_role_operator),
                    PassportRole.DRIVER to stringResource(R.string.passport_role_driver),
                    PassportRole.INSPECTOR to stringResource(R.string.passport_role_inspector)
                )
                roles.forEach { (roleKey, label) ->
                    FilterChip(
                        selected = selectedRole == roleKey,
                        onClick = { selectedRole = roleKey },
                        label = { Text(label, maxLines = 1) },
                        colors = FilterChipDefaults.filterChipColors(
                            selectedContainerColor = MaterialTheme.colorScheme.primaryContainer,
                            selectedLabelColor = MaterialTheme.colorScheme.onPrimaryContainer
                        ),
                        modifier = Modifier
                            .weight(1f)
                            .testTag("role_chip_$roleKey")
                    )
                }
            }

            OutlinedTextField(
                value = inviteToken,
                onValueChange = { inviteToken = it },
                label = { Text(stringResource(R.string.activation_invite_token)) },
                singleLine = true,
                modifier = Modifier
                    .fillMaxWidth()
                    .testTag("input_invite_token")
            )

            OutlinedTextField(
                value = nfcUid,
                onValueChange = { nfcUid = it.uppercase().take(14) },
                label = { Text("NTAG 424 UID (14 hex, optional)") },
                singleLine = true,
                modifier = Modifier
                    .fillMaxWidth()
                    .testTag("input_nfc_uid")
            )

            Spacer(modifier = Modifier.height(6.dp))

            Button(
                onClick = {
                    onSubmitBind(fullName, contractNo, selectedRole, inviteToken, nfcUid.ifBlank { null })
                },
                shape = RoundedCornerShape(18.dp),
                colors = ButtonDefaults.buttonColors(
                    containerColor = MaterialTheme.colorScheme.primary,
                    contentColor = OledVoid
                ),
                modifier = Modifier
                    .fillMaxWidth()
                    .height(58.dp)
                    .testTag("submit_bind_button")
            ) {
                Text(
                    text = stringResource(R.string.activation_submit),
                    style = MaterialTheme.typography.labelLarge
                )
            }

            Spacer(modifier = Modifier.height(16.dp))
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun NfcScanBottomSheet(
    nfcHardwareAvailable: Boolean,
    nfcEnabled: Boolean,
    lastResult: NfcVerificationResult?,
    onVerifyRawSun: (String) -> Unit,
    onDismiss: () -> Unit
) {
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    var manualSunInput by remember { mutableStateOf("") }

    val pulseTransition = rememberInfiniteTransition(label = "nfc_rf_pulse")
    val pulseProgress by pulseTransition.animateFloat(
        initialValue = 0f,
        targetValue = 1f,
        animationSpec = infiniteRepeatable(
            animation = tween(1800, easing = LinearEasing),
            repeatMode = RepeatMode.Restart
        ),
        label = "pulse_ring"
    )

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
                text = stringResource(R.string.nfc_sheet_title),
                style = MaterialTheme.typography.headlineSmall
            )

            // Pulsing RF field ring animation
            Box(
                modifier = Modifier.size(132.dp),
                contentAlignment = Alignment.Center
            ) {
                Canvas(modifier = Modifier.size(132.dp)) {
                    val maxR = size.minDimension / 2f
                    val r1 = maxR * (0.35f + 0.65f * pulseProgress)
                    val a1 = (1f - pulseProgress) * 0.55f
                    drawCircle(
                        color = CopperPrimary.copy(alpha = a1),
                        radius = r1,
                        style = Stroke(width = 2.5.dp.toPx())
                    )
                    val p2 = (pulseProgress + 0.5f) % 1f
                    val r2 = maxR * (0.35f + 0.65f * p2)
                    val a2 = (1f - p2) * 0.55f
                    drawCircle(
                        color = CopperPrimary.copy(alpha = a2),
                        radius = r2,
                        style = Stroke(width = 2.dp.toPx())
                    )
                    drawCircle(
                        color = CopperPrimary.copy(alpha = 0.14f),
                        radius = maxR * 0.36f
                    )
                }
                Icon(
                    imageVector = Icons.Filled.Nfc,
                    contentDescription = stringResource(R.string.cd_nfc_icon),
                    tint = CopperPrimary,
                    modifier = Modifier.size(36.dp)
                )
            }

            Text(
                text = when {
                    !nfcHardwareAvailable -> stringResource(R.string.nfc_unavailable_note)
                    !nfcEnabled -> "Утасны тохиргооноос NFC-ээ асаана уу"
                    else -> stringResource(R.string.nfc_sheet_prompt)
                },
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant
            )

            // Verification result banner
            if (lastResult != null) {
                NfcResultBanner(result = lastResult)
            }

            // Direct SUN / COSE verification input for non-NFC devices or inspector checks
            OutlinedTextField(
                value = manualSunInput,
                onValueChange = { manualSunInput = it },
                label = { Text(stringResource(R.string.nfc_manual_sun_hint)) },
                placeholder = { Text("uid:ctr:cmac эсвэл MP1:...") },
                singleLine = true,
                modifier = Modifier
                    .fillMaxWidth()
                    .testTag("input_nfc_sun")
            )

            Button(
                onClick = { onVerifyRawSun(manualSunInput) },
                enabled = manualSunInput.isNotBlank(),
                shape = RoundedCornerShape(18.dp),
                colors = ButtonDefaults.buttonColors(
                    containerColor = MaterialTheme.colorScheme.primary,
                    contentColor = OledVoid
                ),
                modifier = Modifier
                    .fillMaxWidth()
                    .height(54.dp)
                    .testTag("verify_nfc_sun_button")
            ) {
                Text(
                    text = stringResource(R.string.nfc_verify_button),
                    style = MaterialTheme.typography.labelLarge
                )
            }

            Spacer(modifier = Modifier.height(12.dp))
        }
    }
}

@Composable
fun NfcResultBanner(result: NfcVerificationResult) {
    val (bgColor, tintColor, icon, title, subtitle) = when (result) {
        is NfcVerificationResult.VerifiedOnline -> ResultVisual(
            MaterialTheme.colorScheme.secondaryContainer,
            EmeraldVerified,
            Icons.Filled.CheckCircle,
            stringResource(R.string.nfc_verified_ok),
            "${result.holderName ?: result.uidHex} · CTR #${result.counter}"
        )
        is NfcVerificationResult.VerifiedOffline -> ResultVisual(
            MaterialTheme.colorScheme.secondaryContainer,
            EmeraldVerified,
            Icons.Filled.CheckCircle,
            result.summary,
            listOfNotNull(result.contractNo, result.passportId?.take(16), result.counter?.let { "CTR #$it" })
                .joinToString(" · ")
        )
        is NfcVerificationResult.ClonedChipDetected -> ResultVisual(
            MaterialTheme.colorScheme.errorContainer,
            MaterialTheme.colorScheme.error,
            Icons.Filled.Error,
            stringResource(R.string.nfc_cloned_warning),
            "${result.uidHex} · ${result.detail}"
        )
        is NfcVerificationResult.RevokedPassport -> ResultVisual(
            MaterialTheme.colorScheme.errorContainer,
            MaterialTheme.colorScheme.error,
            Icons.Filled.Warning,
            stringResource(R.string.nfc_revoked_warning),
            "${result.passportId.take(16)} · ${result.reason}"
        )
        is NfcVerificationResult.InvalidInput -> ResultVisual(
            MaterialTheme.colorScheme.surfaceContainerHigh,
            CopperPrimary,
            Icons.Filled.Warning,
            result.message,
            ""
        )
    }

    Surface(
        shape = RoundedCornerShape(16.dp),
        color = bgColor,
        border = BorderStroke(1.dp, tintColor.copy(alpha = 0.45f)),
        modifier = Modifier
            .fillMaxWidth()
            .testTag("nfc_result_banner")
    ) {
        Row(
            modifier = Modifier.padding(14.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp)
        ) {
            Icon(
                imageVector = icon,
                contentDescription = null,
                tint = tintColor,
                modifier = Modifier.size(24.dp)
            )
            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(
                    text = title,
                    style = MaterialTheme.typography.titleSmall,
                    color = MaterialTheme.colorScheme.onSurface
                )
                if (subtitle.isNotBlank()) {
                    Text(
                        text = subtitle,
                        fontFamily = JetBrainsMonoFamily,
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant
                    )
                }
            }
        }
    }
}

private data class ResultVisual(
    val bg: androidx.compose.ui.graphics.Color,
    val tint: androidx.compose.ui.graphics.Color,
    val icon: androidx.compose.ui.graphics.vector.ImageVector,
    val title: String,
    val subtitle: String
)
