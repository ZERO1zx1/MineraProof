import 'dart:convert';
import 'dart:async';

import 'package:cryptography/cryptography.dart';
import 'package:drift/drift.dart' hide Column;
import 'package:flutter/services.dart';
import 'package:flutter_secure_storage/flutter_secure_storage.dart';
import 'package:geolocator/geolocator.dart';
import 'package:material_ui/material_ui.dart';
import 'package:mobile_scanner/mobile_scanner.dart';
import 'package:uuid/uuid.dart';

import '../core/app_config.dart';
import '../models/app_database.dart';
import '../models/cose_qr_payload.dart';
import '../models/passport_revision_state.dart';
import '../services/api_service.dart';
import '../services/device_signer.dart';
import '../services/gps_tracker_service.dart';
import '../services/gps_payload.dart';
import '../services/nfc_service.dart';
import '../services/origin_http_client.dart';
import '../services/sync_service.dart';
import 'custody_screen.dart';
import 'field_lot_entry_screen.dart';

class HomeScreen extends StatefulWidget {
  const HomeScreen({super.key, required this.config});
  final AppConfig config;

  @override
  State<HomeScreen> createState() => _HomeScreenState();
}

class _HomeScreenState extends State<HomeScreen> with WidgetsBindingObserver {
  static const _storage = FlutterSecureStorage();
  final _identifier = TextEditingController();
  final _password = TextEditingController();
  final _lotCode = TextEditingController();
  final _lotId = TextEditingController();
  late final ApiService _api = ApiService(widget.config);
  final DeviceSigner _signer = DeviceSigner();
  final NfcService _nfc = NfcService();
  late final _http = OriginHttpClient(widget.config.apiBaseUrl);
  AppDatabase? _database;
  AppDatabase? _publicTrustDb;
  String? _deviceId;

  String _key(String name) => widget.config.storageKey(name);

  Future<AppDatabase> _openScopedDatabase(String scope) async {
    final origin = widget.config.apiBaseUrl.origin;
    final digest = await Sha256().hash(utf8.encode('$origin|$scope'));
    final name = digest.bytes
        .map((b) => b.toRadixString(16).padLeft(2, '0'))
        .join();
    return AppDatabase(name: 'mineraproof_v2_$name');
  }

  AppDatabase get _accountDatabase =>
      _database ?? (throw StateError('LOGIN_REQUIRED'));
  GpsTrackerService? _gpsTracker;
  Timer? _gpsRetryTimer;
  Future<void>? _gpsFlush;
  String? _userId;
  String _gpsSyncLabel = '';
  String? _accessToken;
  String? _role;
  String _status = 'OFFLINE READY';
  Map<String, dynamic>? _result;
  List<Map<String, dynamic>> _lots = const [];
  bool _busy = false;
  bool _restoringSession = true;
  bool _usingCachedLots = false;

  bool get _hasSelectedLot => _lots.any((row) => row['id'] == _lotId.text);

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    unawaited(
      _restoreSession()
          .catchError((Object _) {
            if (mounted) {
              setState(() => _status = 'Нэвтрэлтийг сэргээж чадсангүй');
            }
          })
          .whenComplete(() {
            if (mounted) setState(() => _restoringSession = false);
          }),
    );
  }

  void _ensureGpsRetryTimer() {
    _gpsRetryTimer ??= Timer.periodic(const Duration(seconds: 15), (_) {
      if (!_busy) unawaited(_flushGps());
    });
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state == AppLifecycleState.resumed && !_busy) unawaited(_flushGps());
  }

  Future<void> _restoreSession() async {
    final token = await _storage.read(key: _key('access_token'));
    final role = await _storage.read(key: _key('role'));
    final userId = await _storage.read(key: _key('user_id'));
    final deviceId = userId == null
        ? null
        : await _storage.read(key: _key('device_id:$userId'));
    if (!mounted ||
        token == null ||
        role == null ||
        userId == null ||
        deviceId == null) {
      return;
    }
    final database = await _openScopedDatabase('account:$userId');
    if (!mounted) {
      await database.close();
      return;
    }
    _database = database;
    _deviceId = deviceId;
    setState(() {
      _accessToken = token;
      _userId = userId;
      _role = role;
      _status = 'SESSION RESTORED';
    });
    _ensureGpsRetryTimer();
    unawaited(_flushGps());
    await _loadLots(token);
  }

  Future<void> _loadLots(String token) async {
    final userId = _userId;
    if (userId == null) return;
    final key = _key('assigned_lots:$userId');
    List<Map<String, dynamic>> normalized(List<dynamic> source) => [
      for (final lot in source)
        if (lot is Map &&
            lot['id'] is String &&
            lot['lot_code'] is String &&
            lot['status'] is String)
          {
            'id': lot['id'],
            'lot_code': lot['lot_code'],
            'status': lot['status'],
          },
    ];
    List<Map<String, dynamic>> lots;
    var cached = false;
    try {
      lots = normalized(await _api.getLots(token));
      await _storage.write(key: key, value: jsonEncode(lots));
    } on ApiException catch (error) {
      if (error.status == 401 || error.status == 403) {
        await _storage.delete(key: key);
        _showAssignedLots(const [], cached: false, userId: userId);
        return;
      }
      lots = await _readCachedAssignment(key, normalized);
      cached = true;
    } on Object {
      lots = await _readCachedAssignment(key, normalized);
      cached = true;
    }
    _showAssignedLots(lots, cached: cached, userId: userId);
  }

  Future<List<Map<String, dynamic>>> _readCachedAssignment(
    String key,
    List<Map<String, dynamic>> Function(List<dynamic>) normalized,
  ) async {
    try {
      final value = await _storage.read(key: key);
      if (value != null) return normalized(jsonDecode(value) as List<dynamic>);
    } on Object {
      // Missing or damaged cached data must not authorize a lot.
    }
    return const [];
  }

  void _showAssignedLots(
    List<Map<String, dynamic>> lots, {
    required bool cached,
    required String userId,
  }) {
    if (!mounted || _userId != userId) return;
    setState(() {
      _lots = lots;
      _usingCachedLots = cached;
      if (!_hasSelectedLot) {
        _lotId.text = lots.isEmpty ? '' : lots.first['id'] as String;
      }
    });
  }

  Future<void> _run(Future<void> Function() action) async {
    setState(() => _busy = true);
    try {
      await action();
    } on ApiException catch (error) {
      setState(() {
        _status = error.code;
        _result = {'status': error.status, 'code': error.code};
      });
    } catch (error) {
      setState(() {
        _status = 'ACTION_FAILED';
        _result = {'error': error.toString()};
      });
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  Future<void> _login() => _run(() async {
    await _gpsTracker?.stop();
    await _gpsFlush;
    final response = await _api.login(_identifier.text.trim(), _password.text);
    final token = response['access_token'] as String;
    final refresh = response['refresh_token'] as String;
    final role = response['role'] as String;
    final userId = response['user_id'] as String;
    final deviceId =
        await _storage.read(key: _key('device_id:$userId')) ??
        const Uuid().v7();
    final publicKey = await _signer.publicKey();
    final possessionPayload = <String, dynamic>{
      'user_id': userId,
      'device_id': deviceId,
      'device_pubkey_ed25519': publicKey,
    };
    final possessionSignature = await _signer.signPassportPayload(
      possessionPayload,
    );
    await _api.registerDeviceKey(
      bearerToken: token,
      deviceId: deviceId,
      publicKey: publicKey,
      possessionSignature: possessionSignature,
    );
    if (!mounted) return;
    final database = await _openScopedDatabase('account:$userId');
    if (!mounted) {
      await database.close();
      return;
    }
    await _storage.write(key: _key('access_token'), value: token);
    await _storage.write(key: _key('refresh_token'), value: refresh);
    await _storage.write(key: _key('role'), value: role);
    await _storage.write(key: _key('user_id'), value: userId);
    await _storage.write(key: _key('device_id:$userId'), value: deviceId);
    if (!mounted) {
      await database.close();
      return;
    }
    _database = database;
    _deviceId = deviceId;
    _password.clear();
    setState(() {
      _accessToken = token;
      _userId = userId;
      _role = role;
      _status = 'ONLINE · $role';
      _gpsSyncLabel = '';
      _result = {'role': role, 'session': 'stored in Android secure storage'};
    });
    _ensureGpsRetryTimer();
    unawaited(_flushGps());
    await _loadLots(token);
  });

  Future<void> _logout() => _run(() async {
    _gpsRetryTimer?.cancel();
    _gpsRetryTimer = null;
    await _gpsTracker?.stop();
    _gpsTracker = null;
    await _gpsFlush;
    // Prevent a prior account from being restored even if a storage
    // operation is interrupted. The account-specific queue is retained.
    await _storage.delete(key: _key('access_token'));
    await _storage.delete(key: _key('refresh_token'));
    await _storage.delete(key: _key('role'));
    await _storage.delete(key: _key('user_id'));
    await _database?.close();
    _database = null;
    _deviceId = null;
    if (!mounted) return;
    setState(() {
      _accessToken = null;
      _userId = null;
      _role = null;
      _lots = const [];
      _usingCachedLots = false;
      _lotId.clear();
      _password.clear();
      _gpsSyncLabel = '';
      _result = null;
      _status = 'Гарсан';
    });
  });

  Future<void> _lookup() => _run(() async {
    final passport = await _api.getPublicPassport(_lotCode.text.trim());
    setState(() {
      _status = 'PASSPORT LOADED';
      _result = passport;
    });
  });

  Future<void> _captureGps() => _run(() async {
    final userId = _userId;
    final lotId = _lotId.text.trim();
    final deviceId = _deviceId;
    if (userId == null || _accessToken == null) {
      throw const ApiException(401, 'LOGIN_REQUIRED');
    }
    if (deviceId == null ||
        !_hasSelectedLot ||
        !['DRIVER', 'MINE_OPERATOR'].contains(_role)) {
      throw const FormatException('ASSIGNED_GPS_LOT_REQUIRED');
    }
    if (!await Geolocator.isLocationServiceEnabled()) {
      throw const FormatException('Location service is disabled');
    }
    var permission = await Geolocator.checkPermission();
    if (permission == LocationPermission.denied) {
      permission = await Geolocator.requestPermission();
    }
    if (permission == LocationPermission.denied ||
        permission == LocationPermission.deniedForever) {
      throw const FormatException('Location permission denied');
    }
    final point = await Geolocator.getCurrentPosition(
      locationSettings: const LocationSettings(accuracy: LocationAccuracy.high),
    );
    final recordedAt = gpsRecordedAt(point.timestamp);
    final signature = await _signer.signPassportPayload(
      gpsPayload(
        lotId: lotId,
        deviceId: deviceId,
        lat: point.latitude,
        lon: point.longitude,
        accuracyM: point.accuracy,
        recordedAtUtc: recordedAt,
      ),
    );
    final checkpointId = const Uuid().v7();
    final database = _accountDatabase;
    await database
        .into(database.gpsCheckpoints)
        .insert(
          GpsCheckpointsCompanion.insert(
            id: checkpointId,
            lotId: lotId,
            userId: Value(userId),
            deviceId: Value(deviceId),
            lat: point.latitude,
            lon: point.longitude,
            accuracyM: point.accuracy,
            recordedAtUtc: recordedAt,
            deviceSig: signature,
          ),
        );
    await _flushGps();
    if (!mounted) return;
    final stored = await (database.select(
      database.gpsCheckpoints,
    )..where((row) => row.id.equals(checkpointId))).getSingle();
    if (!mounted) return;
    setState(() {
      _status = stored.syncState;
      _result = {'checkpoint_id': checkpointId, 'sync_state': stored.syncState};
    });
  });

  Future<void> _flushGps() {
    final pending = _gpsFlush;
    if (pending != null) return pending;
    final run = _uploadGps().whenComplete(() => _gpsFlush = null);
    _gpsFlush = run;
    return run;
  }

  Future<void> _uploadGps() async {
    final userId = _userId;
    final token = _accessToken;
    if (!mounted ||
        userId == null ||
        token == null ||
        !['DRIVER', 'MINE_OPERATOR'].contains(_role)) {
      return;
    }
    try {
      final deviceId = _deviceId;
      if (!mounted || deviceId == null) return;
      final sync = SyncService(widget.config, _accountDatabase, _http);
      if (!await sync.hasQueuedGps(userId, deviceId)) return;
      final activeToken = await _api.ensureAccessToken(token);
      if (!mounted || userId != _userId) return;
      _accessToken = activeToken;
      final rejected = await sync.pushQueuedGps(activeToken, userId, deviceId);
      if (!mounted) return;
      setState(
        () => _gpsSyncLabel = rejected > 0
            ? 'GPS: $rejected цэгийг шалгах шаардлагатай'
            : 'GPS сервертэй синк хийсэн',
      );
    } on Object {
      if (mounted) {
        setState(
          () => _gpsSyncLabel = 'GPS утсанд хадгалагдсан · дахин оролдоно',
        );
      }
    }
  }

  Future<void> _scanQr() async {
    var didReturn = false;
    final value = await showModalBottomSheet<String>(
      context: context,
      isScrollControlled: true,
      builder: (context) => SizedBox(
        height: MediaQuery.sizeOf(context).height * .8,
        child: MobileScanner(
          onDetect: (capture) {
            if (didReturn || capture.barcodes.isEmpty) return;
            final raw = capture.barcodes.first.rawValue;
            if (raw == null || raw.isEmpty || !context.mounted) return;
            didReturn = true;
            Navigator.of(context).pop(raw);
          },
        ),
      ),
    );
    if (value == null || !mounted) return;
    final parsed = Uri.tryParse(value);
    if (parsed != null &&
        parsed.scheme == 'mineraproof' &&
        parsed.host == 'ra') {
      await _approveDesktopLogin(parsed);
      return;
    }
    CoseQrPayload? signedLocator;
    try {
      signedLocator = CoseQrCodec.decodeUntrustedLocator(value);
    } on Object {
      signedLocator = null;
    }
    if (signedLocator != null) {
      await _verifySignedQr(value, signedLocator);
      return;
    }
    _lotCode.text = parsed != null && parsed.pathSegments.isNotEmpty
        ? parsed.pathSegments.last
        : value;
    await _lookup();
  }

  Future<void> _verifySignedQr(String encoded, CoseQrPayload locator) =>
      _run(() async {
        final database = _publicTrustDb ??= await _openScopedDatabase(
          'public-trust',
        );
        final cacheKey = '${locator.lotCode}/${locator.effectiveRevision}';
        late Map<String, dynamic> trust;
        var onlineTrust = false;
        try {
          trust = await _api.getQrTrust(
            locator.lotCode,
            locator.effectiveRevision,
          );
          onlineTrust = true;
        } on Object {
          final cached = await (database.select(
            database.cachedPassports,
          )..where((row) => row.lotCode.equals(cacheKey))).getSingleOrNull();
          if (cached == null ||
              cached.effectiveRevision != locator.effectiveRevision) {
            throw const FormatException('QR_TRUST_RECORD_UNAVAILABLE');
          }
          trust = {
            'lot_code': locator.lotCode,
            'mv_license': cached.mvLicense,
            'revision': cached.effectiveRevision,
            'revision_state': cached.status,
            'cached_at': cached.cachedAtUtc.toIso8601String(),
            'revision_sha256': cached.revisionSha256,
            'public_key_ed25519': cached.signerPublicKey,
            'key_registered_at': cached.keyRegisteredAtUtc?.toIso8601String(),
            'key_revoked_at': cached.keyRevokedAtUtc?.toIso8601String(),
          };
        }
        final publicKey = base64Url.decode(
          base64Url.normalize(trust['public_key_ed25519'].toString()),
        );
        final verified = await CoseQrCodec.decodeAndVerify(encoded, publicKey);
        final payload = verified.payload;
        final prefix = payload.sha256Prefix16
            .map((byte) => byte.toRadixString(16).padLeft(2, '0'))
            .join();
        final revisionHash = trust['revision_sha256'].toString().toLowerCase();
        if (payload.lotCode != trust['lot_code'] ||
            payload.mvLicense != trust['mv_license'] ||
            payload.effectiveRevision != trust['revision'] ||
            revisionHash.length != 64 ||
            !revisionHash.startsWith(prefix)) {
          throw const FormatException('QR_AUTHORITATIVE_DATA_MISMATCH');
        }
        final issuedAt = DateTime.fromMillisecondsSinceEpoch(
          payload.issuedAtEpoch * 1000,
          isUtc: true,
        );
        final registeredAt = DateTime.tryParse(
          trust['key_registered_at']?.toString() ?? '',
        );
        final revokedAt = DateTime.tryParse(
          trust['key_revoked_at']?.toString() ?? '',
        );
        if (issuedAt.isAfter(
              DateTime.now().toUtc().add(const Duration(minutes: 5)),
            ) ||
            (registeredAt != null &&
                issuedAt.isBefore(
                  registeredAt.subtract(const Duration(minutes: 5)),
                )) ||
            (revokedAt != null && issuedAt.isAfter(revokedAt))) {
          throw const FormatException('QR_KEY_VALIDITY_MISMATCH');
        }
        Map<String, dynamic>? current;
        if (onlineTrust) {
          await database
              .into(database.cachedPassports)
              .insertOnConflictUpdate(
                CachedPassportsCompanion.insert(
                  lotCode: cacheKey,
                  mvLicense: payload.mvLicense,
                  effectiveRevision: payload.effectiveRevision,
                  status: trust['revision_state']?.toString() ?? 'UNKNOWN',
                  revisionSha256: revisionHash,
                  signerPublicKey: trust['public_key_ed25519'] as String,
                  cachedAtUtc: Value(DateTime.now().toUtc()),
                  keyRegisteredAtUtc: Value(registeredAt),
                  keyRevokedAtUtc: Value(revokedAt),
                ),
              );
          try {
            current = await _api.getPublicPassport(payload.lotCode);
          } on Object {
            // The QR signature and fetched revision remain checked. Do not
            // infer current validity when the separate passport request fails.
          }
        }
        if (!mounted) return;
        final currentRevision = current?['effectiveRevision'];
        final revisionState = trust['revision_state']?.toString() ?? 'UNKNOWN';
        final currentStatus = current?['status'];
        setState(() {
          _lotCode.text = payload.lotCode;
          _status = onlineTrust
              ? 'QR гарын үсэг таарсан'
              : 'Офлайн: одоогийн хүчинтэй эсэх тодорхойгүй';
          _result = {
            'lot_code': payload.lotCode,
            'mv_license': payload.mvLicense,
            'qr_revision': payload.effectiveRevision,
            'qr_revision_state': scannedPassportRevisionState(
              online: onlineTrust,
              scannedRevision: payload.effectiveRevision,
              scannedState: revisionState,
              currentRevision: currentRevision is int ? currentRevision : null,
              currentStatus: currentStatus is String ? currentStatus : null,
            ),
            'current_revision': ?currentRevision,
            'current_status': ?currentStatus,
            if (!onlineTrust) 'cached_at': trust['cached_at'],
            'trust_source': onlineTrust ? 'SERVER' : 'OFFLINE_CACHE',
          };
        });
      });

  Future<void> _approveDesktopLogin(Uri uri) => _run(() async {
    final token = _accessToken;
    final jti = uri.pathSegments.firstOrNull;
    final handshake = uri.queryParameters['h'];
    final fingerprint = uri.queryParameters['fp'];
    final matchCode = uri.queryParameters['m'];
    final deviceId = _deviceId;
    if (token == null || deviceId == null) {
      throw const ApiException(401, 'LOGIN_REQUIRED');
    }
    if (jti == null ||
        handshake == null ||
        fingerprint == null ||
        matchCode == null) {
      throw const FormatException('INVALID_REMOTE_LOGIN_QR');
    }
    if (!mounted) return;
    final approved = await showDialog<bool>(
      context: context,
      barrierDismissible: false,
      builder: (context) => AlertDialog(
        title: const Text('Desktop нэвтрэлт батлах'),
        content: Text(
          'Desktop дээрх 3 оронтой код $matchCode мөн эсэхийг шалгана уу.',
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context, false),
            child: const Text('ЦУЦЛАХ'),
          ),
          FilledButton(
            onPressed: () => Navigator.pop(context, true),
            child: const Text('БАТЛАХ'),
          ),
        ],
      ),
    );
    if (approved != true) {
      setState(() => _status = 'DESKTOP LOGIN CANCELLED');
      return;
    }
    final timestamp = DateTime.now().toUtc();
    final payload = <String, dynamic>{
      'jti': jti,
      'fingerprint': fingerprint,
      'device_id': deviceId,
      'timestamp': timestamp.toIso8601String(),
    };
    final signature = await _signer.signDomainPayload(
      'MineraProof-RemoteAuth-v1:',
      payload,
    );
    final response = await _api.approveRemoteLogin(
      bearerToken: token,
      jti: jti,
      handshakeToken: handshake,
      fingerprint: fingerprint,
      deviceId: deviceId,
      timestamp: timestamp,
      signature: signature,
    );
    setState(() {
      _status = 'DESKTOP LOGIN APPROVED';
      _result = response;
    });
  });

  Future<void> _scanNfc() => _run(() async {
    setState(() => _status = 'NFC TAG ХҮЛЭЭЖ БАЙНА');
    final sun = await _nfc.scanSun();
    if (sun.uri.pathSegments.isEmpty) {
      throw const FormatException('LOT_CODE_MISSING_FROM_NFC_URI');
    }
    final lotCode = sun.uri.pathSegments.last;
    _lotCode.text = lotCode;
    final passport = await _api.getSunPassport(lotCode, sun);
    setState(() {
      _status = 'NFC SUN VERIFIED';
      _result = passport;
    });
  });

  Future<void> _copyDeviceKey() async {
    final key = await _signer.publicKey();
    await Clipboard.setData(ClipboardData(text: key));
    if (mounted) setState(() => _status = 'DEVICE PUBLIC KEY COPIED');
  }

  Future<void> _syncPending() => _run(() async {
    var token = _accessToken;
    final deviceId = _deviceId;
    if (token == null || deviceId == null) {
      throw const ApiException(401, 'LOGIN_REQUIRED');
    }
    await _flushGps();
    token = await _api.ensureAccessToken(_accessToken ?? token);
    await _storage.write(key: _key('access_token'), value: token);
    if (mounted) setState(() => _accessToken = token);
    final database = _accountDatabase;
    final state = await SyncService(
      widget.config,
      database,
      _http,
    ).pushPending(token, deviceId);
    final queued = await database.select(database.syncOutbox).get();
    setState(() {
      _status = state.name.toUpperCase();
      _result = {
        'sync_state': state.name,
        'remaining_mutations': queued.length,
      };
    });
    if (state == SyncBarState.online) await _loadLots(token);
  });

  Future<void> _toggleLiveGps() => _run(() async {
    final active = _gpsTracker;
    if (active?.isTracking == true) {
      await active!.stop();
      setState(() {
        _status = 'LIVE GPS STOPPED';
        _result = {'tracking': false, 'queued_points_preserved': true};
      });
      return;
    }
    final userId = _userId;
    if (_role != 'DRIVER' || userId == null || !_hasSelectedLot) {
      throw const FormatException('ASSIGNED_DRIVER_LOT_REQUIRED');
    }
    final deviceId = _deviceId;
    if (deviceId == null) {
      throw const FormatException('DEVICE_KEY_NOT_PROVISIONED');
    }
    final tracker = GpsTrackerService(_accountDatabase, _signer);
    await tracker.start(
      lotId: _lotId.text.trim(),
      deviceId: deviceId,
      userId: userId,
      onQueued: () {
        if (mounted && !_busy) unawaited(_flushGps());
      },
    );
    _gpsTracker = tracker;
    setState(() {
      _status = 'LIVE GPS · 10s / 25m';
      _result = {
        'tracking': true,
        'lot_id': _lotId.text.trim(),
        'storage': 'SIGNED SQLITE OUTBOX',
      };
    });
  });

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    _gpsRetryTimer?.cancel();
    _identifier.dispose();
    _password.dispose();
    _lotCode.dispose();
    _lotId.dispose();
    final tracker = _gpsTracker;
    final database = _database;
    final publicTrustDb = _publicTrustDb;
    final pending = _gpsFlush;
    unawaited(() async {
      await tracker?.stop();
      await pending;
      await database?.close();
      await publicTrustDb?.close();
      _http.close();
      _api.close();
    }());
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => Scaffold(
    appBar: AppBar(
      title: const Text('MineraProof'),
      actions: [
        if (_accessToken != null)
          IconButton(
            tooltip: 'Бүртгэлээс гарах',
            icon: const Icon(Icons.logout),
            onPressed: _busy ? null : _logout,
          ),
        Padding(
          padding: const EdgeInsets.all(12),
          child: Chip(label: Text(_status)),
        ),
      ],
    ),
    body: SafeArea(
      child: ListView(
        padding: const EdgeInsets.all(20),
        children: [
          if (_gpsSyncLabel.isNotEmpty) Text(_gpsSyncLabel),
          Text(
            'Талбайн баталгааны төв',
            style: Theme.of(context).textTheme.headlineMedium
                ?.copyWith(fontWeight: FontWeight.w800),
          ),
          const SizedBox(height: 6),
          Text(
            '${widget.config.apiBaseUrl.host} · ${_role ?? 'PUBLIC'}',
            style: Theme.of(context).textTheme.bodySmall,
          ),
          const SizedBox(height: 24),
          if (_accessToken == null) ...[
            TextField(
              controller: _identifier,
              keyboardType: TextInputType.emailAddress,
              decoration: const InputDecoration(
                labelText: 'Email / +976 phone',
              ),
            ),
            const SizedBox(height: 12),
            TextField(
              controller: _password,
              obscureText: true,
              decoration: const InputDecoration(labelText: 'Password'),
            ),
            const SizedBox(height: 12),
            FilledButton(
              onPressed: _busy || _restoringSession ? null : _login,
              child: const Text('НЭВТРЭХ'),
            ),
            const SizedBox(height: 24),
          ],
          if (_role == 'MINE_OPERATOR' && _deviceId != null) ...[
            FilledButton.icon(
              onPressed: _busy
                  ? null
                  : () => Navigator.of(context).push(
                      MaterialPageRoute<void>(
                        builder: (_) => FieldLotEntryScreen(
                          database: _accountDatabase,
                          signer: _signer,
                          deviceId: _deviceId!,
                        ),
                      ),
                    ),
              icon: const Icon(Icons.add_box_outlined),
              label: const Text('OFFLINE LOT ҮҮСГЭХ'),
            ),
            const SizedBox(height: 20),
          ],
          if (_accessToken != null) ...[
            OutlinedButton.icon(
              onPressed: _busy ? null : _syncPending,
              icon: const Icon(Icons.sync),
              label: const Text('OFFLINE QUEUE SYNC'),
            ),
            const SizedBox(height: 20),
          ],
          TextField(
            controller: _lotCode,
            decoration: const InputDecoration(
              labelText: 'Lot code / public passport',
            ),
          ),
          const SizedBox(height: 12),
          Row(
            children: [
              Expanded(
                child: FilledButton.icon(
                  onPressed: _busy ? null : _scanQr,
                  icon: const Icon(Icons.qr_code_scanner),
                  label: const Text('QR УНШУУЛАХ'),
                ),
              ),
              const SizedBox(width: 10),
              Expanded(
                child: FilledButton.tonal(
                  onPressed: _busy ? null : _lookup,
                  child: const Text('ПАСПОРТ'),
                ),
              ),
            ],
          ),
          const SizedBox(height: 10),
          FilledButton.tonalIcon(
            onPressed: _busy ? null : _scanNfc,
            icon: const Icon(Icons.nfc),
            label: const Text('NTAG 424 DNA УНШУУЛАХ'),
          ),
          const SizedBox(height: 24),
          if (_accessToken != null &&
              (_role == 'DRIVER' || _role == 'MINE_OPERATOR')) ...[
            if (_usingCachedLots)
              const Text('Офлайн: сүүлд серверээс авсан ачилтын жагсаалт'),
            if (_lots.isNotEmpty)
              DropdownButtonFormField<String>(
                initialValue:
                    _lots.any((lot) => lot['id'].toString() == _lotId.text)
                    ? _lotId.text
                    : null,
                decoration: const InputDecoration(labelText: 'Оноогдсон багц'),
                items: _lots
                    .map(
                      (lot) => DropdownMenuItem<String>(
                        value: lot['id'].toString(),
                        child: Text('${lot['lot_code']} · ${lot['status']}'),
                      ),
                    )
                    .toList(),
                onChanged: _busy || _gpsTracker?.isTracking == true
                    ? null
                    : (value) {
                        if (value != null) setState(() => _lotId.text = value);
                      },
              )
            else
              const Text(
                'Оноогдсон ачилт олдсонгүй. Сервертэй холбогдож шинэчилнэ үү.',
              ),
            OutlinedButton.icon(
              onPressed: _busy
                  ? null
                  : () => _run(() => _loadLots(_accessToken!)),
              icon: const Icon(Icons.refresh),
              label: const Text('Ачилтын жагсаалт шинэчлэх'),
            ),
            OutlinedButton.icon(
              onPressed: _busy || !_hasSelectedLot
                  ? null
                  : () => Navigator.of(context).push(
                      MaterialPageRoute<void>(
                        builder: (_) => CustodyScreen(
                          api: _api,
                          signer: _signer,
                          token: _accessToken!,
                          lotId: _lotId.text,
                          userId: _userId!,
                          role: _role!,
                        ),
                      ),
                    ),
              icon: const Icon(Icons.inventory_2_outlined),
              label: const Text('Сорьц ба маршрут'),
            ),
            FilledButton.icon(
              onPressed: _busy || !_hasSelectedLot ? null : _captureGps,
              icon: const Icon(Icons.gps_fixed),
              label: const Text('GPS ЦЭГ ХАДГАЛАХ'),
            ),
          ],
          if (_role == 'DRIVER') ...[
            const SizedBox(height: 10),
            FilledButton.tonalIcon(
              onPressed:
                  _busy || (!_hasSelectedLot && _gpsTracker?.isTracking != true)
                  ? null
                  : _toggleLiveGps,
              icon: Icon(
                _gpsTracker?.isTracking == true
                    ? Icons.stop_circle_outlined
                    : Icons.route_outlined,
              ),
              label: Text(
                _gpsTracker?.isTracking == true
                    ? 'LIVE GPS ЗОГСООХ'
                    : 'LIVE GPS ЭХЛҮҮЛЭХ',
              ),
            ),
          ],
          const SizedBox(height: 10),
          OutlinedButton.icon(
            onPressed: _busy ? null : _copyDeviceKey,
            icon: const Icon(Icons.key),
            label: const Text('DEVICE PUBLIC KEY ХУУЛАХ'),
          ),
          if (_busy)
            const Padding(
              padding: EdgeInsets.all(20),
              child: Center(child: CircularProgressIndicator()),
            ),
          if (_result != null) ...[
            const SizedBox(height: 24),
            _ResultPanel(result: _result!),
          ],
        ],
      ),
    ),
  );
}

class _ResultPanel extends StatelessWidget {
  const _ResultPanel({required this.result});
  final Map<String, dynamic> result;

  @override
  Widget build(BuildContext context) {
    final visible = result.entries
        .where(
          (entry) =>
              entry.value == null ||
              entry.value is! Map && entry.value is! List,
        )
        .take(12);
    return Card(
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(
              result.containsKey('code')
                  ? 'Үйлдэл амжилтгүй'
                  : 'Шалгалтын мэдээлэл',
              style: Theme.of(context).textTheme.titleMedium,
            ),
            const SizedBox(height: 10),
            for (final entry in visible)
              Padding(
                padding: const EdgeInsets.symmetric(vertical: 5),
                child: Row(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Expanded(child: Text(_label(entry.key))),
                    Expanded(
                      child: SelectableText(
                        _display(entry.value),
                        textAlign: TextAlign.end,
                      ),
                    ),
                  ],
                ),
              ),
            ExpansionTile(
              tilePadding: EdgeInsets.zero,
              title: const Text('Техникийн баримт / EPCIS'),
              children: [
                SelectableText(
                  const JsonEncoder.withIndent('  ').convert(result),
                  style: const TextStyle(fontFamily: 'monospace'),
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }

  static String _display(Object? value) => switch (value) {
    null => '—',
    'OFFLINE_NOT_CURRENT' => 'Одоогийн төлөвийг офлайн шалгахгүй',
    'SIGNATURE_ONLY' => 'Гарын үсэг таарсан, одоогийн төлөв батлагдаагүй',
    'OFFLINE_CACHE' => 'Офлайн хадгалсан түлхүүр',
    'ANCHORED_EFFECTIVE' => 'Бүртгэлд хүчинтэй',
    'SUPERSEDED' => 'Солигдсон',
    'REVOKED' || 'VOIDED' => 'Хүчингүй',
    'DISPUTED' => 'Маргаантай',
    'SERVER' => 'Сервер',
    _ => value.toString(),
  };

  static String _label(String value) => switch (value) {
    'lot_code' => 'Ачилтын дугаар',
    'mv_license' => 'MV лиценз',
    'qr_revision' => 'Уншуулсан QR-ийн хувилбар',
    'qr_revision_state' => 'Уншуулсан QR-ийн төлөв',
    'current_revision' => 'Одоогийн хувилбар',
    'current_status' => 'Одоогийн төлөв',
    'cached_at' => 'Хамгийн сүүлд тулгасан огноо',
    'trust_source' => 'Шалгалтын эх үүсвэр',
    _ => value.replaceAll('_', ' '),
  };
}
