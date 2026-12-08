package com.example.data.sync

import android.Manifest
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.location.Location
import android.location.LocationListener
import android.location.LocationManager
import android.os.Build
import android.os.IBinder
import androidx.core.app.NotificationCompat
import androidx.core.content.ContextCompat
import com.example.core.config.AppConfig
import com.example.core.crypto.JcsCanonicalizer
import com.example.core.crypto.StrongBoxKeyManager
import com.example.core.crypto.UuidV7
import com.example.data.local.GpsCheckpointEntity
import com.example.data.local.MineraProofDatabase
import com.example.data.local.OutboxEventEntity
import com.example.data.local.OutboxState
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch

/**
 * Battery-resilient Foreground GPS Tracking Service (10s / 25m).
 * Signs every GPS checkpoint using hardware-backed Android Keystore keys and commits
 * atomically to gps_checkpoints + outbox_queue inside Room.
 */
class GpsForegroundService : Service(), LocationListener {

    companion object {
        const val ACTION_START = "com.example.action.GPS_START"
        const val ACTION_STOP = "com.example.action.GPS_STOP"
        const val EXTRA_LOT_CODE = "extra_lot_code"

        private const val CHANNEL_ID = "mineraproof_gps_channel"
        private const val NOTIFICATION_ID = 4241

        private val _isTracking = MutableStateFlow(false)
        val isTracking: StateFlow<Boolean> = _isTracking.asStateFlow()

        private val _lastLocation = MutableStateFlow<Location?>(null)
        val lastLocation: StateFlow<Location?> = _lastLocation.asStateFlow()

        fun start(context: Context, lotCode: String) {
            val intent = Intent(context, GpsForegroundService::class.java).apply {
                action = ACTION_START
                putExtra(EXTRA_LOT_CODE, lotCode)
            }
            ContextCompat.startForegroundService(context, intent)
        }

        fun stop(context: Context) {
            val intent = Intent(context, GpsForegroundService::class.java).apply {
                action = ACTION_STOP
            }
            context.startService(intent)
        }
    }

    private val serviceScope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private lateinit var locationManager: LocationManager
    private lateinit var keyManager: StrongBoxKeyManager
    private var activeLotCode: String = "LOT-001"

    override fun onCreate() {
        super.onCreate()
        locationManager = getSystemService(Context.LOCATION_SERVICE) as LocationManager
        keyManager = StrongBoxKeyManager(applicationContext)
        createNotificationChannel()
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        when (intent?.action) {
            ACTION_STOP -> {
                stopTrackingAndSelf()
                return START_NOT_STICKY
            }
            ACTION_START, null -> {
                activeLotCode = intent?.getStringExtra(EXTRA_LOT_CODE)?.ifBlank { "LOT-001" } ?: "LOT-001"
                startForegroundWithNotification()
                startLocationUpdates()
            }
        }
        return START_STICKY
    }

    private fun startForegroundWithNotification() {
        val notification = buildNotification("Маршрут бичигдэж байна · $activeLotCode")
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            startForeground(
                NOTIFICATION_ID,
                notification,
                ServiceInfo.FOREGROUND_SERVICE_TYPE_LOCATION
            )
        } else {
            startForeground(NOTIFICATION_ID, notification)
        }
        _isTracking.value = true
    }

    private fun startLocationUpdates() {
        val fineGranted = ContextCompat.checkSelfPermission(
            this,
            Manifest.permission.ACCESS_FINE_LOCATION
        ) == PackageManager.PERMISSION_GRANTED
        val coarseGranted = ContextCompat.checkSelfPermission(
            this,
            Manifest.permission.ACCESS_COARSE_LOCATION
        ) == PackageManager.PERMISSION_GRANTED

        if (!fineGranted && !coarseGranted) {
            stopTrackingAndSelf()
            return
        }

        try {
            if (locationManager.isProviderEnabled(LocationManager.GPS_PROVIDER)) {
                locationManager.requestLocationUpdates(
                    LocationManager.GPS_PROVIDER,
                    AppConfig.GPS_INTERVAL_MS,
                    AppConfig.GPS_MIN_DISTANCE_M,
                    this
                )
            }
            if (locationManager.isProviderEnabled(LocationManager.NETWORK_PROVIDER)) {
                locationManager.requestLocationUpdates(
                    LocationManager.NETWORK_PROVIDER,
                    AppConfig.GPS_INTERVAL_MS,
                    AppConfig.GPS_MIN_DISTANCE_M,
                    this
                )
            }
            val lastKnown = locationManager.getLastKnownLocation(LocationManager.GPS_PROVIDER)
                ?: locationManager.getLastKnownLocation(LocationManager.NETWORK_PROVIDER)
            if (lastKnown != null) {
                onLocationChanged(lastKnown)
            }
        } catch (_: SecurityException) {
            stopTrackingAndSelf()
        }
    }

    override fun onLocationChanged(location: Location) {
        _lastLocation.value = location
        val lot = activeLotCode
        serviceScope.launch {
            persistSignedCheckpoint(lot, location)
        }
    }

    private suspend fun persistSignedCheckpoint(lotCode: String, location: Location) {
        val dao = MineraProofDatabase.getInstance(applicationContext).dao()
        val nowMs = System.currentTimeMillis()
        val payloadMap = mapOf(
            "event_type" to "GPS_CHECKPOINT",
            "lot_code" to lotCode,
            "lat" to location.latitude,
            "lon" to location.longitude,
            "accuracy_m" to location.accuracy,
            "speed_mps" to location.speed,
            "recorded_at_utc" to nowMs
        )
        val payloadJcs = JcsCanonicalizer.canonicalize(payloadMap)
        val parentHash = dao.getLatestHashForEntity(lotCode) ?: "0".repeat(64)
        val currHash = JcsCanonicalizer.computeEventHash(parentHash, payloadJcs)
        val deviceSig = keyManager.signPayloadBase64("$parentHash|$payloadJcs")

        val checkpoint = GpsCheckpointEntity(
            lotCode = lotCode,
            lat = location.latitude,
            lon = location.longitude,
            accuracyM = location.accuracy,
            speedMps = location.speed,
            recordedAtUtcMs = nowMs,
            deviceSig = deviceSig,
            synced = false
        )
        val outboxEvent = OutboxEventEntity(
            idempotencyKey = UuidV7.generate(nowMs),
            entityId = lotCode,
            lotCode = lotCode,
            parentHash = parentHash,
            currHash = currHash,
            eventType = "GPS_CHECKPOINT",
            payloadJcs = payloadJcs,
            deviceSig = deviceSig,
            state = OutboxState.PENDING,
            createdAtMs = nowMs
        )
        dao.recordGpsAndEnqueueOutbox(checkpoint, outboxEvent)
    }

    private fun stopTrackingAndSelf() {
        try {
            locationManager.removeUpdates(this)
        } catch (_: Exception) {
        }
        _isTracking.value = false
        stopForeground(STOP_FOREGROUND_REMOVE)
        stopSelf()
    }

    private fun createNotificationChannel() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val channel = NotificationChannel(
                CHANNEL_ID,
                "MineraProof GPS Tracking",
                NotificationManager.IMPORTANCE_LOW
            ).apply {
                description = "Талбайн тээврийн маршрутын гарын үсэгтэй GPS бичлэг"
            }
            val nm = getSystemService(NotificationManager::class.java)
            nm?.createNotificationChannel(channel)
        }
    }

    private fun buildNotification(content: String): Notification {
        return NotificationCompat.Builder(this, CHANNEL_ID)
            .setContentTitle("MineraProof GPS")
            .setContentText(content)
            .setSmallIcon(android.R.drawable.ic_menu_mylocation)
            .setOngoing(true)
            .build()
    }

    override fun onDestroy() {
        super.onDestroy()
        _isTracking.value = false
        serviceScope.cancel()
    }

    override fun onBind(intent: Intent?): IBinder? = null
}
