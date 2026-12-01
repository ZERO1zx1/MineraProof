import 'dart:async';

import 'package:drift/drift.dart';
import 'package:geolocator/geolocator.dart';
import 'package:uuid/uuid.dart';

import '../models/app_database.dart';
import 'device_signer.dart';
import 'gps_payload.dart';

final class GpsTrackerService {
  GpsTrackerService(this.database, this.signer);

  final AppDatabase database;
  final DeviceSigner signer;
  StreamSubscription<Position>? _subscription;
  TrackingSignerSession? _signingSession;
  Object? lastError;
  Future<void> _pendingRecord = Future.value();

  bool get isTracking => _subscription != null;

  Future<void> start({
    required String lotId,
    required String deviceId,
    required String userId,
    required void Function() onQueued,
  }) async {
    if (_subscription != null) {
      throw StateError('GPS_ALREADY_TRACKING');
    }
    if (!await Geolocator.isLocationServiceEnabled()) {
      throw StateError('LOCATION_SERVICE_DISABLED');
    }
    var permission = await Geolocator.checkPermission();
    if (permission == LocationPermission.denied) {
      permission = await Geolocator.requestPermission();
    }
    if (permission == LocationPermission.denied ||
        permission == LocationPermission.deniedForever) {
      throw StateError('LOCATION_PERMISSION_DENIED');
    }
    _signingSession = await signer.openTrackingSession();
    _subscription =
        Geolocator.getPositionStream(
          locationSettings: AndroidSettings(
            accuracy: LocationAccuracy.bestForNavigation,
            distanceFilter: 25,
            intervalDuration: const Duration(seconds: 10),
            foregroundNotificationConfig: const ForegroundNotificationConfig(
              notificationTitle: 'MineraProof GPS идэвхтэй',
              notificationText:
                  'Оноосон ачааны замын цэгүүдийг төхөөрөмжид хадгалж байна',
              notificationChannelName: 'MineraProof haul tracking',
              enableWakeLock: true,
              setOngoing: true,
            ),
          ),
        ).listen((position) {
          _pendingRecord = _pendingRecord.then((_) async {
            try {
              await _record(position, lotId, deviceId, userId);
              onQueued();
            } on Object catch (error) {
              lastError = error;
            }
          });
        }, onError: (Object error) => lastError = error);
  }

  Future<void> stop() async {
    await _subscription?.cancel();
    _subscription = null;
    await _pendingRecord;
    _signingSession?.close();
    _signingSession = null;
  }

  Future<void> _record(
    Position position,
    String lotId,
    String deviceId,
    String userId,
  ) async {
    final recordedAt = gpsRecordedAt(position.timestamp);
    final payload = gpsPayload(
      lotId: lotId,
      deviceId: deviceId,
      lat: position.latitude,
      lon: position.longitude,
      accuracyM: position.accuracy,
      recordedAtUtc: recordedAt,
    );
    final session = _signingSession;
    if (session == null) throw StateError('TRACKING_SIGNER_NOT_OPEN');
    final signature = await session.signPassportPayload(payload);
    await database
        .into(database.gpsCheckpoints)
        .insert(
          GpsCheckpointsCompanion.insert(
            id: const Uuid().v7(),
            lotId: lotId,
            userId: Value(userId),
            deviceId: Value(deviceId),
            lat: position.latitude,
            lon: position.longitude,
            accuracyM: position.accuracy,
            recordedAtUtc: recordedAt,
            deviceSig: signature,
            syncState: const Value('QUEUED_LOCAL'),
          ),
          mode: InsertMode.insertOrIgnore,
        );
  }
}
