// Drift stores timestamps as Unix seconds; normalize before signing so offline
// replay has exactly the same signed timestamp as the initial capture.
DateTime gpsRecordedAt(DateTime value) => DateTime.fromMillisecondsSinceEpoch(
  (value.toUtc().millisecondsSinceEpoch ~/ 1000) * 1000,
  isUtc: true,
);

Map<String, dynamic> gpsPayload({
  required String lotId,
  required String deviceId,
  required double lat,
  required double lon,
  required double accuracyM,
  required DateTime recordedAtUtc,
}) => {
  'lot_id': lotId,
  'device_id': deviceId,
  'lat': lat,
  'lon': lon,
  'accuracy_m': accuracyM,
  'recorded_at_utc': gpsRecordedAt(recordedAtUtc).toIso8601String(),
};
