package com.example.ui.components

import android.app.Activity
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Fingerprint
import androidx.compose.material.icons.filled.Lock
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.dp
import com.example.core.security.BiometricGate
import com.example.ui.LocalizedCopy
import com.example.ui.theme.CopperPrimary
import com.example.ui.theme.OledVoid

/**
 * Full-screen Dark OLED Biometric Auto-Lock shield displayed when resuming after Auto-Lock timeout.
 */
@Composable
fun AutoLockOverlay(
    copy: LocalizedCopy,
    onUnlocked: () -> Unit
) {
    val context = LocalContext.current

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(OledVoid)
            .padding(24.dp),
        contentAlignment = Alignment.Center
    ) {
        Column(
            modifier = Modifier.widthIn(max = 360.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(16.dp)
        ) {
            Box(
                modifier = Modifier
                    .size(72.dp)
                    .clip(CircleShape)
                    .background(CopperPrimary.copy(alpha = 0.16f)),
                contentAlignment = Alignment.Center
            ) {
                Icon(
                    imageVector = Icons.Filled.Lock,
                    contentDescription = null,
                    tint = CopperPrimary,
                    modifier = Modifier.size(34.dp)
                )
            }

            Text(
                text = copy.unlockVaultTitle,
                style = MaterialTheme.typography.headlineSmall,
                color = MaterialTheme.colorScheme.onBackground
            )

            Spacer(modifier = Modifier.height(8.dp))

            Button(
                onClick = {
                    val activity = context as? Activity
                    if (activity != null) {
                        BiometricGate.authenticate(
                            activity = activity,
                            title = copy.unlockVaultTitle,
                            subtitle = "StrongBox Biometric Gate",
                            negativeLabel = "Cancel"
                        ) { outcome ->
                            when (outcome) {
                                BiometricGate.AuthOutcome.Authenticated,
                                is BiometricGate.AuthOutcome.FallbackHardwareOnly -> onUnlocked()
                                is BiometricGate.AuthOutcome.CancelledOrFailed -> Unit
                            }
                        }
                    } else {
                        onUnlocked()
                    }
                },
                shape = RoundedCornerShape(18.dp),
                colors = ButtonDefaults.buttonColors(
                    containerColor = MaterialTheme.colorScheme.primary,
                    contentColor = OledVoid
                ),
                modifier = Modifier
                    .fillMaxWidth()
                    .height(58.dp)
                    .testTag("cta_unlock_vault")
            ) {
                Icon(
                    imageVector = Icons.Filled.Fingerprint,
                    contentDescription = null,
                    modifier = Modifier.size(22.dp)
                )
                Spacer(modifier = Modifier.width(10.dp))
                Text(copy.unlockVaultCta, style = MaterialTheme.typography.labelLarge)
            }
        }
    }
}
