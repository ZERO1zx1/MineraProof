package com.example.core.security

import android.app.Activity
import android.hardware.biometrics.BiometricManager
import android.hardware.biometrics.BiometricPrompt
import android.os.Build
import android.os.CancellationSignal
import androidx.core.content.ContextCompat

/**
 * Class 3 Biometric authentication gate for remote login approval and sensitive signing actions.
 * Uses Android platform BiometricPrompt (API 28+) with BIOMETRIC_STRONG / DEVICE_CREDENTIAL,
 * and gracefully reports fallback availability on emulator devices without enrolled biometrics.
 */
object BiometricGate {

    sealed class AuthOutcome {
        data object Authenticated : AuthOutcome()
        data class FallbackHardwareOnly(val reason: String) : AuthOutcome()
        data class CancelledOrFailed(val message: String) : AuthOutcome()
    }

    fun authenticate(
        activity: Activity,
        title: String,
        subtitle: String,
        negativeLabel: String,
        onResult: (AuthOutcome) -> Unit
    ) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.P) {
            onResult(AuthOutcome.FallbackHardwareOnly("API < 28 hardware key fallback"))
            return
        }

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            val manager = activity.getSystemService(BiometricManager::class.java)
            val canStrong = manager?.canAuthenticate(
                BiometricManager.Authenticators.BIOMETRIC_STRONG or
                    BiometricManager.Authenticators.DEVICE_CREDENTIAL
            )
            if (canStrong != BiometricManager.BIOMETRIC_SUCCESS) {
                // Emulator or device without enrolled screen lock / fingerprint
                onResult(AuthOutcome.FallbackHardwareOnly("Төхөөрөмж дээр биометр бүртгэлгүй тул түлхүүрээр баталгаажууллаа"))
                return
            }
        }

        val executor = ContextCompat.getMainExecutor(activity)
        val cancellationSignal = CancellationSignal()
        val builder = BiometricPrompt.Builder(activity)
            .setTitle(title)
            .setSubtitle(subtitle)

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            builder.setAllowedAuthenticators(
                BiometricManager.Authenticators.BIOMETRIC_STRONG or
                    BiometricManager.Authenticators.DEVICE_CREDENTIAL
            )
        } else {
            builder.setNegativeButton(negativeLabel, executor) { _, _ ->
                onResult(AuthOutcome.CancelledOrFailed("Хэрэглэгч цуцаллаа"))
            }
        }

        val prompt = builder.build()
        prompt.authenticate(
            cancellationSignal,
            executor,
            object : BiometricPrompt.AuthenticationCallback() {
                override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) {
                    onResult(AuthOutcome.Authenticated)
                }

                override fun onAuthenticationError(errorCode: Int, errString: CharSequence) {
                    if (errorCode == BiometricPrompt.BIOMETRIC_ERROR_NO_BIOMETRICS ||
                        errorCode == BiometricPrompt.BIOMETRIC_ERROR_HW_NOT_PRESENT ||
                        errorCode == BiometricPrompt.BIOMETRIC_ERROR_HW_UNAVAILABLE
                    ) {
                        onResult(AuthOutcome.FallbackHardwareOnly(errString.toString()))
                    } else {
                        onResult(AuthOutcome.CancelledOrFailed(errString.toString()))
                    }
                }

                override fun onAuthenticationFailed() {
                    // System keeps prompt open for retry
                }
            }
        )
    }
}
