package com.example.ui.theme

import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.unit.dp

private val MineraProofDarkScheme = darkColorScheme(
    primary = CopperPrimary,
    onPrimary = OledVoid,
    primaryContainer = CopperContainer,
    onPrimaryContainer = CopperBright,
    secondary = EmeraldVerified,
    onSecondary = OledVoid,
    secondaryContainer = EmeraldContainer,
    onSecondaryContainer = EmeraldVerified,
    tertiary = CopperBright,
    onTertiary = OledVoid,
    background = OledVoid,
    onBackground = TextPrimary,
    surface = MineralSurface,
    onSurface = TextPrimary,
    surfaceVariant = MineralSurfaceElevated,
    onSurfaceVariant = TextSecondary,
    surfaceContainer = MineralSurface,
    surfaceContainerHigh = MineralSurfaceElevated,
    surfaceContainerHighest = MineralSurfaceHigh,
    outline = SlateOutline,
    outlineVariant = SlateSubtle,
    error = CrimsonAlert,
    onError = TextPrimary,
    errorContainer = CrimsonContainer,
    onErrorContainer = CrimsonAlert
)

val MineraProofShapes = Shapes(
    small = RoundedCornerShape(12.dp),
    medium = RoundedCornerShape(18.dp),
    large = RoundedCornerShape(24.dp),
    extraLarge = RoundedCornerShape(28.dp)
)

@Composable
fun MineraProofTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = MineraProofDarkScheme,
        typography = MineraProofTypography,
        shapes = MineraProofShapes,
        content = content
    )
}
