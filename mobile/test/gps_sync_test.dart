import 'dart:convert';

import 'package:drift/drift.dart';
import 'package:drift/native.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:http/http.dart' as http;
import 'package:http/testing.dart';
import 'package:mineraproof_mobile/core/app_config.dart';
import 'package:mineraproof_mobile/models/app_database.dart';
import 'package:mineraproof_mobile/services/gps_payload.dart';
import 'package:mineraproof_mobile/services/sync_service.dart';

void main() {
  test(
    'GPS preserves the signed timestamp and drains only the correct device after reconnect',
    () async {
      final db = AppDatabase.forTesting(NativeDatabase.memory());
      addTearDown(db.close);
      final recordedAt = DateTime.utc(2026, 12, 1, 1, 2, 3, 456, 789);
      final ids = <String>[];
      final sentTimestamps = <String>[];
      var offline = true;
      final sync = SyncService(
        AppConfig(
          apiBaseUrl: Uri.parse('https://demo.invalid'),
          supabasePublishableKey: '',
        ),
        db,
        MockClient((request) async {
          if (offline) throw http.ClientException('offline');
          final payload = jsonDecode(request.body) as Map<String, dynamic>;
          ids.add(payload['device_sig'] as String);
          sentTimestamps.add(payload['recorded_at_utc'] as String);
          return payload['device_sig'] == 'too-old'
              ? http.Response('{"code":"INVALID_GPS_CHECKPOINT"}', 422)
              : http.Response('{"checkpoint_id":"server-id"}', 201);
        }),
      );
      Future<void> queue(String id, String user, String device, int shift) => db
          .into(db.gpsCheckpoints)
          .insert(
            GpsCheckpointsCompanion.insert(
              id: id,
              lotId: 'test-lot',
              userId: Value(user),
              deviceId: Value(device),
              lat: 43,
              lon: 104,
              accuracyM: 6.9123456789,
              recordedAtUtc: gpsRecordedAt(
                recordedAt.add(Duration(seconds: shift)),
              ),
              deviceSig: id,
            ),
          );
      await queue('too-old', 'alice', 'device-a', 0);
      await queue('valid', 'alice', 'device-a', 1);
      await queue('other-account', 'bob', 'device-a', 2);
      await queue('other-device', 'alice', 'device-b', 3);

      await expectLater(
        sync.pushQueuedGps('token', 'alice', 'device-a'),
        throwsA(isA<http.ClientException>()),
      );
      expect(await sync.hasQueuedGps('alice', 'device-a'), isTrue);
      offline = false;
      expect(await sync.pushQueuedGps('token', 'alice', 'device-a'), 1);
      expect(ids, ['too-old', 'valid']);
      expect(sentTimestamps, [
        '2026-12-01T01:02:03.000Z',
        '2026-12-01T01:02:04.000Z',
      ]);
      expect(await sync.hasQueuedGps('alice', 'device-a'), isFalse);
      final states = {
        for (final p in await db.select(db.gpsCheckpoints).get())
          p.id: p.syncState,
      };
      expect(states, {
        'too-old': 'NEEDS_REVIEW',
        'valid': 'SYNCED_SERVER',
        'other-account': 'QUEUED_LOCAL',
        'other-device': 'QUEUED_LOCAL',
      });
    },
  );
}
