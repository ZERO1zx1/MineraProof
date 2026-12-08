package com.example.core.security

import com.example.core.config.AppConfig
import kotlin.math.abs

/**
 * Detects offline clock tampering by comparing monotonic server_utc from /api/v1/health
 * against local device UTC time. Events recorded while drift exceeds threshold are flagged.
 */
data class ClockDriftStatus(
    val driftMs: Long = 0L,
    val isTamperedFlag: Boolean = false,
    val lastCheckedUtcMs: Long = 0L
) {
    fun adjustedUtcMs(localNowMs: Long = System.currentTimeMillis()): Long = localNowMs + driftMs
}

object ClockDriftGuard {
    fun evaluate(serverUtcMs: Long, localNowMs: Long = System.currentTimeMillis()): ClockDriftStatus {
        val drift = serverUtcMs - localNowMs
        val flagged = abs(drift) > AppConfig.CLOCK_DRIFT_FLAG_THRESHOLD_MS
        return ClockDriftStatus(
            driftMs = drift,
            isTamperedFlag = flagged,
            lastCheckedUtcMs = localNowMs
        )
    }
}
