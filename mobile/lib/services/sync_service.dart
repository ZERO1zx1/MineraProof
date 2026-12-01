import 'dart:convert';
import 'package:drift/drift.dart';
import 'package:http/http.dart' as http;
import '../core/app_config.dart';
import '../models/app_database.dart';
import 'gps_payload.dart';

enum SyncBarState {
  online,
  reconnecting,
  offlineLocal,
  resyncing,
  errorNeedsAction,
}

class SyncService {
  SyncService(this.config, this.database, this.client);
  final AppConfig config;
  final AppDatabase database;
  final http.Client client;

  Future<Map<String, dynamic>> pullDeltas(
    String bearerToken, {
    int sinceSeq = 0,
  }) async {
    final response = await client.get(
      config.apiBaseUrl.resolve('/api/v1/sync/pull?since_seq=$sinceSeq'),
      headers: {
        'authorization': 'Bearer $bearerToken',
        'accept': 'application/json',
      },
    );
    final body = jsonDecode(response.body) as Map<String, dynamic>;
    if (response.statusCode < 200 || response.statusCode >= 300) {
      throw StateError(body['code']?.toString() ?? 'SYNC_PULL_FAILED');
    }
    return body;
  }

  Future<void> pushGpsCheckpoint({
    required String bearerToken,
    required String lotId,
    required String deviceId,
    required double lat,
    required double lon,
    required double accuracyM,
    required DateTime recordedAtUtc,
    required String deviceSignature,
  }) async {
    final payload = gpsPayload(
      lotId: lotId,
      deviceId: deviceId,
      lat: lat,
      lon: lon,
      accuracyM: accuracyM,
      recordedAtUtc: recordedAtUtc,
    )..remove('lot_id');
    payload['device_sig'] = deviceSignature;
    final response = await client
        .post(
          config.apiBaseUrl.resolve('/api/v1/lots/$lotId/gps'),
          headers: {
            'authorization': 'Bearer $bearerToken',
            'content-type': 'application/json',
          },
          body: jsonEncode(payload),
        )
        .timeout(const Duration(seconds: 12));
    if (response.statusCode < 200 || response.statusCode >= 300) {
      String? code;
      try {
        final body = jsonDecode(response.body) as Map<String, dynamic>;
        code = body['code']?.toString();
      } on Object {
        // A proxy error can be HTML; its status remains usable.
      }
      throw GpsUploadException(response.statusCode, code);
    }
  }

  Future<SyncBarState> pushPending(String bearerToken, String deviceId) async {
    final rows = await (database.select(
      database.syncOutbox,
    )..orderBy([(row) => OrderingTerm.asc(row.createdAtUtc)])).get();
    try {
      if (rows.isNotEmpty) {
        final response = await client.post(
          config.apiBaseUrl.resolve('/api/v1/sync/push'),
          headers: {
            'authorization': 'Bearer $bearerToken',
            'content-type': 'application/json',
          },
          body: jsonEncode({
            'device_id': deviceId,
            'mutations': rows
                .map(
                  (row) => {
                    'idempotency_key': row.idempotencyKey,
                    'lot_id': row.lotId,
                    'parent_hash': row.parentHash,
                    'jcs_payload': jsonDecode(row.canonicalJson),
                    'sig': row.ed25519Sig,
                  },
                )
                .toList(),
          }),
        );
        if (response.statusCode == 409) {
          final body = jsonDecode(response.body) as Map<String, dynamic>;
          for (final row in rows) {
            await (database.update(database.syncOutbox)..where(
                  (item) => item.idempotencyKey.equals(row.idempotencyKey),
                ))
                .write(
                  SyncOutboxCompanion(
                    retryCount: Value(row.retryCount + 1),
                    lastError: Value(
                      body['code']?.toString() ?? 'SYNC_CONFLICT',
                    ),
                  ),
                );
            await (database.update(
              database.localLots,
            )..where((lot) => lot.id.equals(row.lotId))).write(
              const LocalLotsCompanion(syncState: Value('SYNC_CONFLICT')),
            );
          }
          return SyncBarState.errorNeedsAction;
        }
        if (response.statusCode < 200 || response.statusCode >= 300) {
          return SyncBarState.reconnecting;
        }
        final body = jsonDecode(response.body) as Map<String, dynamic>;
        for (final item in (body['synced'] as List<dynamic>? ?? const [])) {
          final result = item as Map<String, dynamic>;
          final idempotencyKey = result['idempotency_key']?.toString();
          final lotId = result['lot_id']?.toString();
          if (idempotencyKey == null || lotId == null) {
            continue;
          }
          await (database.update(
            database.localLots,
          )..where((lot) => lot.id.equals(lotId))).write(
            LocalLotsCompanion(
              currHash: Value(result['curr_hash'].toString()),
              latestRevision: Value(result['revision'] as int),
              syncState: const Value('SYNCED_CHAIN'),
              updatedAtUtc: Value(DateTime.now().toUtc()),
            ),
          );
          await (database.delete(
            database.syncOutbox,
          )..where((row) => row.idempotencyKey.equals(idempotencyKey))).go();
        }
      }
      await _drainMessages(bearerToken);
      return SyncBarState.online;
    } catch (_) {
      return SyncBarState.offlineLocal;
    }
  }

  Future<bool> hasQueuedGps(String userId, String deviceId) async =>
      (await _queuedGps(userId, deviceId, limit: 1)).isNotEmpty;

  Future<List<GpsCheckpoint>> _queuedGps(
    String userId,
    String deviceId, {
    required int limit,
  }) =>
      (database.select(database.gpsCheckpoints)
            ..where(
              (row) =>
                  row.syncState.equals('QUEUED_LOCAL') &
                  row.userId.equals(userId) &
                  row.deviceId.equals(deviceId),
            )
            ..orderBy([(row) => OrderingTerm.asc(row.recordedAtUtc)])
            ..limit(limit))
          .get();

  Future<int> pushQueuedGps(
    String bearerToken,
    String userId,
    String deviceId,
  ) async {
    var rejected = 0;
    for (final point in await _queuedGps(userId, deviceId, limit: 50)) {
      var status = 'SYNCED_SERVER';
      try {
        await pushGpsCheckpoint(
          bearerToken: bearerToken,
          lotId: point.lotId,
          deviceId: deviceId,
          lat: point.lat,
          lon: point.lon,
          accuracyM: point.accuracyM,
          recordedAtUtc: point.recordedAtUtc,
          deviceSignature: point.deviceSig,
        );
      } on GpsUploadException catch (error) {
        if (!error.permanent) rethrow;
        status = 'NEEDS_REVIEW';
        rejected++;
      }
      await (database.update(database.gpsCheckpoints)
            ..where((row) => row.id.equals(point.id)))
          .write(GpsCheckpointsCompanion(syncState: Value(status)));
    }
    return rejected;
  }

  Future<void> _drainMessages(String bearerToken) async {
    final messages =
        await (database.select(database.offlineMessages)
              ..where((row) => row.syncState.equals('QUEUED_LOCAL'))
              ..orderBy([(row) => OrderingTerm.asc(row.createdAtUtc)]))
            .get();
    for (final message in messages) {
      final response = await client.post(
        config.apiBaseUrl.resolve('/api/v1/lots/${message.lotId}/messages'),
        headers: {
          'authorization': 'Bearer $bearerToken',
          'content-type': 'application/json',
        },
        body: jsonEncode({
          'body': message.bodyNfc,
          'client_idempotency_key': message.clientIdempotencyKey,
        }),
      );
      if (response.statusCode < 200 || response.statusCode >= 300) {
        throw StateError('MESSAGE_SYNC_FAILED');
      }
      await (database.update(database.offlineMessages)..where(
            (row) =>
                row.clientIdempotencyKey.equals(message.clientIdempotencyKey),
          ))
          .write(
            const OfflineMessagesCompanion(syncState: Value('SYNCED_SERVER')),
          );
    }
  }
}

class GpsUploadException implements Exception {
  const GpsUploadException(this.status, this.code);
  final int status;
  final String? code;
  bool get permanent =>
      [400, 403, 404, 409, 422].contains(status) ||
      (status == 401 && code == 'DEVICE_KEY_NOT_REGISTERED');
}
