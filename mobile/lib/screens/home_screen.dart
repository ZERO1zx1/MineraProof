import 'dart:convert';
import 'dart:async';

import 'package:drift/drift.dart' hide Column;
import 'package:flutter/services.dart';
import 'package:flutter_secure_storage/flutter_secure_storage.dart';
import 'package:geolocator/geolocator.dart';
import 'package:material_ui/material_ui.dart';
import 'package:mobile_scanner/mobile_scanner.dart';
import 'package:http/http.dart' as http;
import 'package:uuid/uuid.dart';

import '../core/app_config.dart';
import '../models/app_database.dart';
import '../models/cose_qr_payload.dart';
import '../services/api_service.dart';
import '../services/device_signer.dart';
import '../services/gps_tracker_service.dart';
import '../services/gps_payload.dart';
import '../services/nfc_service.dart';
import '../services/sync_service.dart';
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
  final http.Client _http = http.Client();
  AppDatabase? _database;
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

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    unawaited(_restoreSession());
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
    final token = await _storage.read(key: 'mp_access_token');
    final role = await _storage.read(key: 'mp_role');
    final userId = await _storage.read(key: 'mp_user_id');
    if (!mounted) return;
    setState(() {
      _accessToken = token;
      _userId = userId;
      _role = role;
      if (token != null) _status = 'SESSION RESTORED';
    });
    if (token != null) {
      _ensureGpsRetryTimer();
      unawaited(_flushGps());
      await _loadLots(token);
    }
  }

  Future<void> _loadLots(String token) async {
    try {
      final lots = await _api.getLots(token);
      if (!mounted) return;
      setState(() {
        _lots = lots;
        if (_lotId.text.isEmpty && lots.isNotEmpty) {
          _lotId.text = lots.first['id'].toString();
        }
      });
    } on Object {
      // The authenticated field workflow remains available from the local queue.
    }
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
    var deviceId = await _storage.read(key: 'mp_device_id');
    deviceId ??= const Uuid().v7();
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
    await _storage.write(key: 'mp_access_token', value: token);
    await _storage.write(key: 'mp_refresh_token', value: refresh);
    await _storage.write(key: 'mp_role', value: role);
    await _storage.write(key: 'mp_user_id', value: userId);
    await _storage.write(key: 'mp_device_id', value: deviceId);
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
    final deviceId = await _storage.read(key: 'mp_device_id');
    if (userId == null || _accessToken == null) {
      throw const ApiException(401, 'LOGIN_REQUIRED');
    }
    if (deviceId == null ||
        lotId.isEmpty ||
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
    final database = _database ??= AppDatabase();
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
      final deviceId = await _storage.read(key: 'mp_device_id');
      if (!mounted || deviceId == null) return;
      final sync = SyncService(
        widget.config,
        _database ??= AppDatabase(),
        _http,
      );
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
    final value = await showModalBottomSheet<String>(
      context: context,
      isScrollControlled: true,
      builder: (context) => SizedBox(
        height: MediaQuery.sizeOf(context).height * .8,
        child: MobileScanner(
          onDetect: (capture) {
            if (capture.barcodes.isEmpty) return;
            final raw = capture.barcodes.first.rawValue;
            if (raw != null && raw.isNotEmpty) Navigator.of(context).pop(raw);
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

  Future<void> _verifySignedQr(
    String encoded,
    CoseQrPayload locator,
  ) => _run(() async {
    final database = _database ??= AppDatabase();
    late Map<String, dynamic> trust;
    try {
      trust = await _api.getQrTrust(locator.lotCode, locator.effectiveRevision);
      await database
          .into(database.cachedPassports)
          .insertOnConflictUpdate(
            CachedPassportsCompanion.insert(
              lotCode: trust['lot_code'].toString(),
              mvLicense: trust['mv_license'].toString(),
              effectiveRevision: trust['revision'] as int,
              status: trust['lot_status'].toString(),
              revisionSha256: trust['revision_sha256'].toString(),
              signerPublicKey: trust['public_key_ed25519'].toString(),
              keyRegisteredAtUtc: Value(
                DateTime.tryParse(trust['key_registered_at']?.toString() ?? ''),
              ),
              keyRevokedAtUtc: Value(
                DateTime.tryParse(trust['key_revoked_at']?.toString() ?? ''),
              ),
            ),
          );
    } on Object {
      final cached = await (database.select(
        database.cachedPassports,
      )..where((row) => row.lotCode.equals(locator.lotCode))).getSingleOrNull();
      if (cached == null ||
          cached.effectiveRevision != locator.effectiveRevision) {
        throw const FormatException('QR_TRUST_RECORD_UNAVAILABLE');
      }
      trust = {
        'lot_code': cached.lotCode,
        'mv_license': cached.mvLicense,
        'revision': cached.effectiveRevision,
        'lot_status': cached.status,
        'revision_sha256': cached.revisionSha256,
        'public_key_ed25519': cached.signerPublicKey,
        'key_registered_at': cached.keyRegisteredAtUtc?.toIso8601String(),
        'key_revoked_at': cached.keyRevokedAtUtc?.toIso8601String(),
        'trust_source': 'OFFLINE_CACHE',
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
    final status = trust['lot_status'].toString();
    setState(() {
      _lotCode.text = payload.lotCode;
      _status = status == 'VOIDED'
          ? 'SIGNED QR · VOIDED'
          : 'COSE SIGNATURE VERIFIED · $status';
      _result = {
        'lot_code': payload.lotCode,
        'mv_license': payload.mvLicense,
        'revision': payload.effectiveRevision,
        'algorithm': verified.algorithm,
        'status': status,
        'trust_source': trust['trust_source'] ?? 'SERVER',
      };
    });
  });

  Future<void> _approveDesktopLogin(Uri uri) => _run(() async {
    final token = _accessToken;
    final jti = uri.pathSegments.firstOrNull;
    final handshake = uri.queryParameters['h'];
    final fingerprint = uri.queryParameters['fp'];
    final matchCode = uri.queryParameters['m'];
    final deviceId = await _storage.read(key: 'mp_device_id');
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
    final deviceId = await _storage.read(key: 'mp_device_id');
    if (token == null || deviceId == null) {
      throw const ApiException(401, 'LOGIN_REQUIRED');
    }
    await _flushGps();
    token = await _api.ensureAccessToken(_accessToken ?? token);
    await _storage.write(key: 'mp_access_token', value: token);
    if (mounted) setState(() => _accessToken = token);
    final database = _database ??= AppDatabase();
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
    if (_role != 'DRIVER' || userId == null || _lotId.text.trim().isEmpty) {
      throw const FormatException('ASSIGNED_DRIVER_LOT_REQUIRED');
    }
    final deviceId = await _storage.read(key: 'mp_device_id');
    if (deviceId == null) {
      throw const FormatException('DEVICE_KEY_NOT_PROVISIONED');
    }
    final tracker = GpsTrackerService(_database ??= AppDatabase(), _signer);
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
    final pending = _gpsFlush;
    unawaited(() async {
      await tracker?.stop();
      await pending;
      await database?.close();
      _http.close();
    }());
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => Scaffold(
    appBar: AppBar(
      title: const Text('MineraProof'),
      actions: [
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
            style: Theme.of(
              context,
            ).textTheme.headlineMedium?.copyWith(fontWeight: FontWeight.w800),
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
              onPressed: _busy ? null : _login,
              child: const Text('НЭВТРЭХ'),
            ),
            const SizedBox(height: 24),
          ],
          if (_role == 'MINE_OPERATOR') ...[
            FilledButton.icon(
              onPressed: _busy
                  ? null
                  : () => Navigator.of(context).push(
                      MaterialPageRoute<void>(
                        builder: (_) => FieldLotEntryScreen(
                          database: _database ??= AppDatabase(),
                          signer: _signer,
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
          if (_accessToken != null && _lots.isNotEmpty)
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
              onChanged: (value) {
                if (value != null) _lotId.text = value;
              },
            )
          else
            TextField(
              controller: _lotId,
              decoration: const InputDecoration(labelText: 'Assigned lot UUID'),
            ),
          const SizedBox(height: 12),
          FilledButton.icon(
            onPressed: _busy ? null : _captureGps,
            icon: const Icon(Icons.gps_fixed),
            label: const Text('GPS SIGN & SYNC'),
          ),
          if (_role == 'DRIVER') ...[
            const SizedBox(height: 10),
            FilledButton.tonalIcon(
              onPressed: _busy ? null : _toggleLiveGps,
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
                  : 'Баталгаажсан үр дүн',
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
                        entry.value?.toString() ?? '—',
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

  static String _label(String value) => value
      .split('_')
      .map(
        (word) => word.isEmpty
            ? word
            : '${word[0].toUpperCase()}${word.substring(1)}',
      )
      .join(' ');
}
