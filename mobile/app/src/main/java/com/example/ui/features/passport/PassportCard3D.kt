package com.example.ui.features.passport

import android.content.Context
import android.hardware.Sensor
import android.hardware.SensorEvent
import android.hardware.SensorEventListener
import android.hardware.SensorManager
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Contactless
import androidx.compose.material.icons.filled.FlipCameraAndroid
import androidx.compose.material.icons.filled.Nfc
import androidx.compose.material.icons.filled.VerifiedUser
import androidx.compose.material.icons.outlined.Shield
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.example.R
import com.example.data.local.LocalPassportEntity
import com.example.data.local.PassportRole
import com.example.ui.theme.CopperBright
import com.example.ui.theme.CopperDeep
import com.example.ui.theme.CopperPrimary
import com.example.ui.theme.EmeraldVerified
import com.example.ui.theme.JetBrainsMonoFamily
import com.example.ui.theme.MineralSurface
import com.example.ui.theme.MineralSurfaceElevated
import com.example.ui.theme.OledVoid
import com.example.ui.theme.SpaceGroteskFamily
import java.security.MessageDigest
import kotlin.math.abs

/**
 * Interactive 3D Metallic Employee Smart Passport Card.
 * - Responds to real hardware gyroscope / accelerometer tilt + touch drag gestures
 * - Smooth spring-driven 180-degree flip revealing offline COSE QR & HCE card status
 * - Dynamic copper specular lighting reactive to 3D orientation
 */
@Composable
fun PassportCard3D(
    passport: LocalPassportEntity?,
    hceEnabled: Boolean,
    onToggleHce: (Boolean) -> Unit,
    modifier: Modifier = Modifier
) {
    val context = LocalContext.current
    val density = LocalDensity.current.density

    var isFlipped by remember { mutableStateOf(false) }
    var dragTiltX by remember { mutableFloatStateOf(0f) }
    var dragTiltY by remember { mutableFloatStateOf(0f) }
    var sensorTiltX by remember { mutableFloatStateOf(0f) }
    var sensorTiltY by remember { mutableFloatStateOf(0f) }

    // Subscribe to hardware accelerometer/gravity sensor for subtle natural 3D parallax
    DisposableEffect(context) {
        val sensorManager = context.getSystemService(Context.SENSOR_SERVICE) as? SensorManager
        val sensor = sensorManager?.getDefaultSensor(Sensor.TYPE_GRAVITY)
            ?: sensorManager?.getDefaultSensor(Sensor.TYPE_ACCELEROMETER)

        val listener = object : SensorEventListener {
            override fun onSensorChanged(event: SensorEvent) {
                val gx = (event.values[0] / 9.81f).coerceIn(-1f, 1f)
                val gy = ((event.values[1] - 4.5f) / 9.81f).coerceIn(-1f, 1f)
                sensorTiltY = (-gx * 9f).coerceIn(-10f, 10f)
                sensorTiltX = (gy * 7f).coerceIn(-8f, 8f)
            }

            override fun onAccuracyChanged(sensor: Sensor?, accuracy: Int) = Unit
        }
        if (sensor != null) {
            sensorManager?.registerListener(listener, sensor, SensorManager.SENSOR_DELAY_UI)
        }
        onDispose {
            sensorManager?.unregisterListener(listener)
        }
    }

    val flipRotation by animateFloatAsState(
        targetValue = if (isFlipped) 180f else 0f,
        animationSpec = spring(
            dampingRatio = Spring.DampingRatioMediumBouncy,
            stiffness = Spring.StiffnessLow
        ),
        label = "card_flip"
    )

    val animatedTiltX by animateFloatAsState(
        targetValue = (dragTiltX + sensorTiltX).coerceIn(-16f, 16f),
        animationSpec = spring(stiffness = Spring.StiffnessMediumLow),
        label = "tilt_x"
    )
    val animatedTiltY by animateFloatAsState(
        targetValue = (dragTiltY + sensorTiltY).coerceIn(-18f, 18f),
        animationSpec = spring(stiffness = Spring.StiffnessMediumLow),
        label = "tilt_y"
    )

    val showingFront = abs(flipRotation) <= 90f
    val cardCd = stringResource(R.string.cd_passport_card)

    Box(
        modifier = modifier
            .fillMaxWidth()
            .aspectRatio(1.586f) // Standard ISO/IEC 7810 ID-1 smart card aspect ratio
            .testTag("passport_card_3d")
            .semantics { contentDescription = cardCd }
            .pointerInput(Unit) {
                detectDragGestures(
                    onDragEnd = {
                        dragTiltX = 0f
                        dragTiltY = 0f
                    },
                    onDragCancel = {
                        dragTiltX = 0f
                        dragTiltY = 0f
                    }
                ) { change, dragAmount ->
                    change.consume()
                    dragTiltY = (dragTiltY + dragAmount.x * 0.14f).coerceIn(-16f, 16f)
                    dragTiltX = (dragTiltX - dragAmount.y * 0.14f).coerceIn(-14f, 14f)
                }
            }
            .graphicsLayer {
                rotationX = animatedTiltX
                rotationY = flipRotation + animatedTiltY
                cameraDistance = 14f * density
            }
            .clickable { isFlipped = !isFlipped }
    ) {
        if (showingFront) {
            PassportCardFront(
                passport = passport,
                tiltX = animatedTiltX,
                tiltY = animatedTiltY
            )
        } else {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .graphicsLayer { rotationY = 180f }
            ) {
                PassportCardBack(
                    passport = passport,
                    hceEnabled = hceEnabled,
                    onToggleHce = onToggleHce
                )
            }
        }
    }
}

@Composable
private fun PassportCardFront(
    passport: LocalPassportEntity?,
    tiltX: Float,
    tiltY: Float
) {
    val roleLabel = when (passport?.role) {
        PassportRole.DRIVER -> stringResource(R.string.passport_role_driver)
        PassportRole.INSPECTOR -> stringResource(R.string.passport_role_inspector)
        PassportRole.OPERATOR -> stringResource(R.string.passport_role_operator)
        else -> stringResource(R.string.passport_unactivated_badge)
    }

    val isBound = passport != null
    val sheenShift = (tiltY / 18f) * 0.35f

    Surface(
        modifier = Modifier.fillMaxSize(),
        shape = RoundedCornerShape(24.dp),
        color = MineralSurface,
        border = BorderStroke(
            width = 1.2.dp,
            brush = Brush.linearGradient(
                colors = listOf(
                    CopperBright.copy(alpha = if (isBound) 0.72f else 0.35f),
                    Color.White.copy(alpha = 0.12f),
                    CopperDeep.copy(alpha = 0.45f)
                )
            )
        ),
        shadowElevation = 18.dp
    ) {
        Box(modifier = Modifier.fillMaxSize()) {
            // Brushed metallic obsidian + tilt-reactive specular sheen + mineral hexagon engraving
            Canvas(modifier = Modifier.fillMaxSize()) {
                val w = size.width
                val h = size.height

                // Base dark obsidian gradient
                drawRect(
                    brush = Brush.linearGradient(
                        colors = listOf(
                            Color(0xFF0E1525),
                            Color(0xFF151E31),
                            Color(0xFF0A0F1A)
                        ),
                        start = Offset(0f, 0f),
                        end = Offset(w, h)
                    )
                )

                // Reactive holographic copper sheen moving with card tilt
                val sheenStart = Offset(w * (0.15f + sheenShift), -h * 0.2f)
                val sheenEnd = Offset(w * (0.75f + sheenShift), h * 1.15f)
                drawRect(
                    brush = Brush.linearGradient(
                        colorStops = arrayOf(
                            0.0f to Color.Transparent,
                            0.42f to CopperPrimary.copy(alpha = 0.04f),
                            0.50f to CopperBright.copy(alpha = 0.15f),
                            0.58f to CopperPrimary.copy(alpha = 0.04f),
                            1.0f to Color.Transparent
                        ),
                        start = sheenStart,
                        end = sheenEnd
                    )
                )

                // Subtle geometric mineral hexagon crest watermark on right side
                val cx = w * 0.80f + tiltY * 1.4f
                val cy = h * 0.44f - tiltX * 1.2f
                val hexRadius = h * 0.36f
                val hexPath = Path().apply {
                    for (i in 0 until 6) {
                        val angle = Math.toRadians((60 * i - 30).toDouble())
                        val px = cx + (hexRadius * kotlin.math.cos(angle)).toFloat()
                        val py = cy + (hexRadius * kotlin.math.sin(angle)).toFloat()
                        if (i == 0) moveTo(px, py) else lineTo(px, py)
                    }
                    close()
                }
                drawPath(
                    path = hexPath,
                    color = CopperPrimary.copy(alpha = 0.14f),
                    style = Stroke(width = 1.6.dp.toPx())
                )

                val innerRadius = hexRadius * 0.62f
                val innerPath = Path().apply {
                    for (i in 0 until 6) {
                        val angle = Math.toRadians((60 * i - 30).toDouble())
                        val px = cx + (innerRadius * kotlin.math.cos(angle)).toFloat()
                        val py = cy + (innerRadius * kotlin.math.sin(angle)).toFloat()
                        if (i == 0) moveTo(px, py) else lineTo(px, py)
                    }
                    close()
                }
                drawPath(
                    path = innerPath,
                    color = CopperBright.copy(alpha = 0.09f),
                    style = Stroke(width = 1.dp.toPx())
                )

                // Precision etched gold smart-card contact chip on left-middle
                val chipLeft = w * 0.075f
                val chipTop = h * 0.35f
                val chipW = w * 0.135f
                val chipH = h * 0.185f
                drawRoundRect(
                    brush = Brush.linearGradient(
                        colors = listOf(CopperBright, CopperPrimary, CopperDeep),
                        start = Offset(chipLeft, chipTop),
                        end = Offset(chipLeft + chipW, chipTop + chipH)
                    ),
                    topLeft = Offset(chipLeft, chipTop),
                    size = Size(chipW, chipH),
                    cornerRadius = CornerRadius(6.dp.toPx(), 6.dp.toPx())
                )
                // Chip trace lines
                drawLine(
                    color = OledVoid.copy(alpha = 0.45f),
                    start = Offset(chipLeft + chipW * 0.35f, chipTop),
                    end = Offset(chipLeft + chipW * 0.35f, chipTop + chipH),
                    strokeWidth = 1.dp.toPx()
                )
                drawLine(
                    color = OledVoid.copy(alpha = 0.45f),
                    start = Offset(chipLeft + chipW * 0.65f, chipTop),
                    end = Offset(chipLeft + chipW * 0.65f, chipTop + chipH),
                    strokeWidth = 1.dp.toPx()
                )
                drawLine(
                    color = OledVoid.copy(alpha = 0.45f),
                    start = Offset(chipLeft, chipTop + chipH * 0.5f),
                    end = Offset(chipLeft + chipW, chipTop + chipH * 0.5f),
                    strokeWidth = 1.dp.toPx()
                )
            }

            // Card foreground typography & minimal badges
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .padding(horizontal = 22.dp, vertical = 18.dp),
                verticalArrangement = Arrangement.SpaceBetween
            ) {
                // Top Row: Brand & Verified NFC mark
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp)
                    ) {
                        Icon(
                            imageVector = if (isBound) Icons.Filled.VerifiedUser else Icons.Outlined.Shield,
                            contentDescription = stringResource(R.string.cd_verified_shield),
                            tint = if (isBound) EmeraldVerified else CopperPrimary,
                            modifier = Modifier.size(18.dp)
                        )
                        Text(
                            text = "MINERAPROOF",
                            fontFamily = SpaceGroteskFamily,
                            fontWeight = FontWeight.Bold,
                            fontSize = 13.sp,
                            letterSpacing = 2.sp,
                            color = MaterialTheme.colorScheme.onSurface
                        )
                    }

                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(6.dp)
                    ) {
                        Surface(
                            shape = RoundedCornerShape(999.dp),
                            color = if (isBound) {
                                EmeraldVerified.copy(alpha = 0.16f)
                            } else {
                                CopperPrimary.copy(alpha = 0.16f)
                            }
                        ) {
                            Text(
                                text = if (isBound) {
                                    stringResource(R.string.passport_verified_badge)
                                } else {
                                    stringResource(R.string.passport_unactivated_badge)
                                },
                                style = MaterialTheme.typography.labelSmall,
                                color = if (isBound) EmeraldVerified else CopperBright,
                                modifier = Modifier.padding(horizontal = 10.dp, vertical = 4.dp)
                            )
                        }
                        Icon(
                            imageVector = Icons.Filled.Contactless,
                            contentDescription = stringResource(R.string.cd_nfc_icon),
                            tint = CopperBright.copy(alpha = 0.85f),
                            modifier = Modifier.size(20.dp)
                        )
                    }
                }

                Spacer(modifier = Modifier.weight(1f))

                // Bottom identity section — clean, uncluttered
                Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Text(
                        text = passport?.fullName ?: "Ажилтны Паспорт",
                        style = MaterialTheme.typography.titleLarge,
                        color = MaterialTheme.colorScheme.onSurface,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.Bottom
                    ) {
                        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                            Text(
                                text = roleLabel,
                                style = MaterialTheme.typography.bodySmall,
                                color = CopperBright
                            )
                            Text(
                                text = passport?.contractNo ?: "— — — —",
                                fontFamily = JetBrainsMonoFamily,
                                fontSize = 12.sp,
                                letterSpacing = 1.sp,
                                color = MaterialTheme.colorScheme.onSurfaceVariant
                            )
                        }

                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(4.dp)
                        ) {
                            Icon(
                                imageVector = Icons.Filled.FlipCameraAndroid,
                                contentDescription = null,
                                tint = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.7f),
                                modifier = Modifier.size(14.dp)
                            )
                            Text(
                                text = stringResource(R.string.passport_flip_hint),
                                style = MaterialTheme.typography.labelSmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.75f)
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun PassportCardBack(
    passport: LocalPassportEntity?,
    hceEnabled: Boolean,
    onToggleHce: (Boolean) -> Unit
) {
    Surface(
        modifier = Modifier.fillMaxSize(),
        shape = RoundedCornerShape(24.dp),
        color = MineralSurfaceElevated,
        border = BorderStroke(
            width = 1.2.dp,
            color = CopperPrimary.copy(alpha = 0.45f)
        ),
        shadowElevation = 18.dp
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(horizontal = 20.dp, vertical = 16.dp),
            verticalArrangement = Arrangement.SpaceBetween
        ) {
            // Top dark magnetic-style header strip with HCE control
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Box(
                        modifier = Modifier
                            .size(28.dp)
                            .clip(CircleShape)
                            .background(
                                if (hceEnabled && passport != null) {
                                    EmeraldVerified.copy(alpha = 0.18f)
                                } else {
                                    MaterialTheme.colorScheme.surfaceContainerHighest
                                }
                            ),
                        contentAlignment = Alignment.Center
                    ) {
                        Icon(
                            imageVector = Icons.Filled.Nfc,
                            contentDescription = stringResource(R.string.cd_nfc_icon),
                            tint = if (hceEnabled && passport != null) EmeraldVerified else MaterialTheme.colorScheme.onSurfaceVariant,
                            modifier = Modifier.size(16.dp)
                        )
                    }
                    Text(
                        text = if (hceEnabled && passport != null) {
                            stringResource(R.string.passport_hce_active)
                        } else {
                            stringResource(R.string.passport_hce_inactive)
                        },
                        style = MaterialTheme.typography.labelMedium,
                        color = MaterialTheme.colorScheme.onSurface
                    )
                }

                Switch(
                    checked = hceEnabled,
                    onCheckedChange = onToggleHce,
                    modifier = Modifier.testTag("hce_toggle_switch"),
                    colors = SwitchDefaults.colors(
                        checkedThumbColor = OledVoid,
                        checkedTrackColor = EmeraldVerified
                    )
                )
            }

            // Center: Offline COSE Base45 QR Matrix + compact identity digits
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(16.dp)
            ) {
                OfflineQrMatrixBox(
                    payload = passport?.certCbor ?: "MINERAPROOF-UNBOUND",
                    modifier = Modifier
                        .size(96.dp)
                        .clip(RoundedCornerShape(12.dp))
                        .background(Color.White)
                        .padding(7.dp)
                )

                Column(
                    modifier = Modifier.weight(1f),
                    verticalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    Text(
                        text = passport?.contractNo ?: "Идэвхжүүлээгүй",
                        fontFamily = JetBrainsMonoFamily,
                        fontWeight = FontWeight.Bold,
                        fontSize = 14.sp,
                        color = CopperBright
                    )
                    Text(
                        text = passport?.passportId?.take(18)?.uppercase() ?: "Түлхүүр бэлэн",
                        fontFamily = JetBrainsMonoFamily,
                        fontSize = 11.sp,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis
                    )
                    if (passport != null && passport.nfcLastCtr > 0) {
                        Text(
                            text = "NFC #${passport.nfcLastCtr}",
                            fontFamily = JetBrainsMonoFamily,
                            fontSize = 11.sp,
                            color = EmeraldVerified
                        )
                    }
                }
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.End
            ) {
                Text(
                    text = stringResource(R.string.passport_flip_hint),
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant
                )
            }
        }
    }
}

/**
 * Deterministic 21x21 QR-styled matrix visualization derived from the real Base45/COSE payload
 * with standard 3-corner finder patterns.
 */
@Composable
private fun OfflineQrMatrixBox(
    payload: String,
    modifier: Modifier = Modifier
) {
    val qrCd = stringResource(R.string.cd_qr_code)
    val bits = remember(payload) {
        val digest1 = MessageDigest.getInstance("SHA-256").digest(payload.toByteArray())
        val digest2 = MessageDigest.getInstance("SHA-256").digest(digest1 + payload.toByteArray())
        digest1 + digest2
    }

    Canvas(
        modifier = modifier.semantics { contentDescription = qrCd }
    ) {
        val grid = 21
        val cell = size.width / grid

        fun drawFinder(ox: Int, oy: Int) {
            drawRect(
                color = OledVoid,
                topLeft = Offset(ox * cell, oy * cell),
                size = Size(7 * cell, 7 * cell)
            )
            drawRect(
                color = Color.White,
                topLeft = Offset((ox + 1) * cell, (oy + 1) * cell),
                size = Size(5 * cell, 5 * cell)
            )
            drawRect(
                color = OledVoid,
                topLeft = Offset((ox + 2) * cell, (oy + 2) * cell),
                size = Size(3 * cell, 3 * cell)
            )
        }

        drawFinder(0, 0)
        drawFinder(grid - 7, 0)
        drawFinder(0, grid - 7)

        var bitIdx = 0
        for (row in 0 until grid) {
            for (col in 0 until grid) {
                val inTopLeft = row < 8 && col < 8
                val inTopRight = row < 8 && col >= grid - 8
                val inBottomLeft = row >= grid - 8 && col < 8
                if (inTopLeft || inTopRight || inBottomLeft) continue

                val byteVal = bits[(bitIdx / 8) % bits.size].toInt()
                val on = ((byteVal shr (bitIdx % 8)) and 1) == 1
                bitIdx++
                if (on) {
                    drawRect(
                        color = OledVoid,
                        topLeft = Offset(col * cell, row * cell),
                        size = Size(cell * 0.96f, cell * 0.96f)
                    )
                }
            }
        }
    }
}
