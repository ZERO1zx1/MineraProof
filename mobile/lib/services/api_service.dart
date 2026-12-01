import 'dart:convert';

import 'package:flutter_secure_storage/flutter_secure_storage.dart';
import 'package:http/http.dart' as http;

import '../core/app_config.dart';
import 'nfc_service.dart';
import 'origin_http_client.dart';

class ApiService {
  ApiService(this.config, {http.Client? client})
    : _client = OriginHttpClient(config.apiBaseUrl, client);
  final AppConfig config;
  final http.Client _client;
  static const _storage = FlutterSecureStorage();

  void close() => _client.close();

  Future<Map<String, dynamic>> login(String identifier, String password) =>
      _postJson('/api/v1/auth/login', {
        'identifier': identifier,
        'password': password,
      });

  Future<Map<String, dynamic>> requestOtp({
    required String channel,
    required String target,
    required String turnstileToken,
  }) => _postJson('/api/v1/auth/request-otp', {
    'channel': channel,
    'target': target,
    'turnstile_token': turnstileToken,
  });

  Future<Map<String, dynamic>> verifyOtp({
    required String challengeId,
    required String code,
  }) => _postJson('/api/v1/auth/verify-otp', {
    'challenge_id': challengeId,
    'code_6digit': code,
  });

  Future<Map<String, dynamic>> registerDeviceKey({
    required String bearerToken,
    required String deviceId,
    required String publicKey,
    required String possessionSignature,
  }) => _postJson('/api/v1/users/device-key', {
    'device_id': deviceId,
    'device_pubkey_ed25519': publicKey,
    'possession_sig': possessionSignature,
  }, bearerToken: bearerToken);

  Future<Map<String, dynamic>> approveRemoteLogin({
    required String bearerToken,
    required String jti,
    required String handshakeToken,
    required String fingerprint,
    required String deviceId,
    required DateTime timestamp,
    required String signature,
  }) => _postJson('/api/v1/auth/remote-finish', {
    'jti': jti,
    'handshake_token': handshakeToken,
    'fingerprint': fingerprint,
    'device_id': deviceId,
    'timestamp': timestamp.toUtc().toIso8601String(),
    'ed25519_sig': signature,
  }, bearerToken: bearerToken);

  Future<Map<String, dynamic>> postGpsCheckpoint({
    required String bearerToken,
    required String lotId,
    required String deviceId,
    required double lat,
    required double lon,
    required double accuracyM,
    required DateTime recordedAtUtc,
    required String deviceSignature,
  }) => _postJson('/api/v1/lots/$lotId/gps', {
    'device_id': deviceId,
    'lat': lat,
    'lon': lon,
    'accuracy_m': accuracyM,
    'recorded_at_utc': recordedAtUtc.toUtc().toIso8601String(),
    'device_sig': deviceSignature,
  }, bearerToken: bearerToken);

  Future<Map<String, dynamic>> getPublicPassport(String lotCode) async {
    final response = await _client.get(
      config.apiBaseUrl.resolve(
        '/api/v1/public/passport/${Uri.encodeComponent(lotCode)}',
      ),
    );
    final body = jsonDecode(response.body) as Map<String, dynamic>;
    if (response.statusCode != 200) {
      throw ApiException(
        response.statusCode,
        body['code']?.toString() ?? 'HTTP_ERROR',
      );
    }
    return body;
  }

  Future<Map<String, dynamic>> getQrTrust(String lotCode, int revision) async {
    final response = await _client.get(
      config.apiBaseUrl.resolve(
        '/api/v1/public/qr-trust/${Uri.encodeComponent(lotCode)}/$revision',
      ),
      headers: {'accept': 'application/json'},
    );
    final body = jsonDecode(response.body) as Map<String, dynamic>;
    if (response.statusCode != 200) {
      throw ApiException(
        response.statusCode,
        body['code']?.toString() ?? 'QR_TRUST_LOOKUP_FAILED',
      );
    }
    return body;
  }

  Future<Map<String, dynamic>> getSunPassport(
    String lotCode,
    SunParameters sun,
  ) async {
    final uri = config.apiBaseUrl
        .resolve('/api/v1/public/passport/${Uri.encodeComponent(lotCode)}')
        .replace(queryParameters: sun.toQuery());
    final response = await _client.get(uri);
    final body = jsonDecode(response.body) as Map<String, dynamic>;
    if (response.statusCode != 200) {
      throw ApiException(
        response.statusCode,
        body['code']?.toString() ?? 'HTTP_ERROR',
      );
    }
    return body;
  }

  Future<List<Map<String, dynamic>>> getLots(String bearerToken) async {
    final body = await _getJson('/api/v1/lots', bearerToken: bearerToken);
    return (body['items'] as List<dynamic>? ?? const [])
        .map((item) => Map<String, dynamic>.from(item as Map))
        .toList();
  }

  Future<Map<String, dynamic>> getCustody(String token, String lotId) =>
      _getJson(
        '/api/v1/lots/${Uri.encodeComponent(lotId)}/samples',
        bearerToken: token,
      );

  Future<Map<String, dynamic>> getRoute(String token, String lotId) => _getJson(
    '/api/v1/lots/${Uri.encodeComponent(lotId)}/gps/route',
    bearerToken: token,
  );

  Future<Map<String, dynamic>> changeCustody(
    String token,
    String lotId,
    String sampleCode,
    String action,
    Map<String, String> fields,
    String signature,
  ) {
    final base = '/api/v1/lots/${Uri.encodeComponent(lotId)}/samples';
    final path = action == 'register'
        ? base
        : '$base/${Uri.encodeComponent(sampleCode)}/$action';
    return _postJson(path, {
      if (action == 'register') 'sample_code': sampleCode,
      ...fields,
      'signature': signature,
    }, bearerToken: token);
  }

  Future<String> ensureAccessToken(String bearerToken) async {
    final response = await _client
        .get(
          config.apiBaseUrl.resolve('/api/v1/auth/me'),
          headers: {
            'authorization': 'Bearer $bearerToken',
            'accept': 'application/json',
          },
        )
        .timeout(const Duration(seconds: 12));
    if (response.statusCode != 401) return bearerToken;
    return await _refreshAccessToken() ?? bearerToken;
  }

  Future<Map<String, dynamic>> _postJson(
    String path,
    Map<String, dynamic> payload, {
    String? bearerToken,
  }) async {
    var response = await _client.post(
      config.apiBaseUrl.resolve(path),
      headers: {
        'content-type': 'application/json',
        if (bearerToken != null) 'authorization': 'Bearer $bearerToken',
      },
      body: jsonEncode(payload),
    );
    if (response.statusCode == 401 &&
        bearerToken != null &&
        path != '/api/v1/auth/refresh') {
      final refreshed = await _refreshAccessToken();
      if (refreshed != null) {
        response = await _client.post(
          config.apiBaseUrl.resolve(path),
          headers: {
            'content-type': 'application/json',
            'authorization': 'Bearer $refreshed',
          },
          body: jsonEncode(payload),
        );
      }
    }
    final body = jsonDecode(response.body) as Map<String, dynamic>;
    if (response.statusCode < 200 || response.statusCode >= 300) {
      throw ApiException(
        response.statusCode,
        body['code']?.toString() ?? 'HTTP_ERROR',
      );
    }
    return body;
  }

  Future<Map<String, dynamic>> _getJson(
    String path, {
    required String bearerToken,
  }) async {
    var token = bearerToken;
    var response = await _client.get(
      config.apiBaseUrl.resolve(path),
      headers: {'accept': 'application/json', 'authorization': 'Bearer $token'},
    );
    if (response.statusCode == 401) {
      token = await _refreshAccessToken() ?? token;
      response = await _client.get(
        config.apiBaseUrl.resolve(path),
        headers: {
          'accept': 'application/json',
          'authorization': 'Bearer $token',
        },
      );
    }
    final body = jsonDecode(response.body) as Map<String, dynamic>;
    if (response.statusCode < 200 || response.statusCode >= 300) {
      throw ApiException(
        response.statusCode,
        body['code']?.toString() ?? 'HTTP_ERROR',
      );
    }
    return body;
  }

  Future<String?>? _refreshInProgress;

  Future<String?> _refreshAccessToken() {
    return _refreshInProgress ??= _doRefreshAccessToken().whenComplete(() {
      _refreshInProgress = null;
    });
  }

  Future<String?> _doRefreshAccessToken() async {
    final refresh = await _storage.read(
      key: config.storageKey('refresh_token'),
    );
    if (refresh == null) return null;
    final response = await _client
        .post(
          config.apiBaseUrl.resolve('/api/v1/auth/refresh'),
          headers: {'content-type': 'application/json'},
          body: jsonEncode({'refresh_token': refresh}),
        )
        .timeout(const Duration(seconds: 12));
    if (response.statusCode < 200 || response.statusCode >= 300) return null;
    final body = jsonDecode(response.body) as Map<String, dynamic>;
    final access = body['access_token'] as String?;
    final rotated = body['refresh_token'] as String?;
    final storedUser = await _storage.read(key: config.storageKey('user_id'));
    final refreshedUser = body['user_id'];
    if (access == null ||
        rotated == null ||
        storedUser == null ||
        (refreshedUser != null && refreshedUser != storedUser)) {
      return null;
    }
    await _storage.write(key: config.storageKey('access_token'), value: access);
    await _storage.write(
      key: config.storageKey('refresh_token'),
      value: rotated,
    );
    if (body['role'] != null) {
      await _storage.write(
        key: config.storageKey('role'),
        value: body['role'].toString(),
      );
    }
    return access;
  }
}

class ApiException implements Exception {
  const ApiException(this.status, this.code);
  final int status;
  final String code;
}
