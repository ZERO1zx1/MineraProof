import 'dart:convert';

import 'package:flutter/foundation.dart';

class AppConfig {
  const AppConfig({
    required this.apiBaseUrl,
    required this.supabasePublishableKey,
  });

  final Uri apiBaseUrl;
  final String supabasePublishableKey;

  // Legacy unscoped token keys are never read by this build. Origins cannot
  // inherit each other's bearer or refresh credentials after an APK update.
  String storageKey(String key) =>
      'mp_v2_${base64Url.encode(utf8.encode(apiBaseUrl.origin))}_$key';

  factory AppConfig.fromEnvironment() {
    const rawUrl = String.fromEnvironment(
      'API_BASE_URL',
      defaultValue: 'https://10.0.2.2:8080',
    );
    const publishable = String.fromEnvironment(
      'SUPABASE_PUBLISHABLE_KEY',
      defaultValue: '',
    );
    return AppConfig(
      apiBaseUrl: parseApiOrigin(
        rawUrl,
        allowEmulator: kDebugMode || kProfileMode,
      ),
      supabasePublishableKey: publishable,
    );
  }

  /// API endpoints are absolute paths. A base path would silently be discarded.
  static Uri parseApiOrigin(String value, {bool allowEmulator = false}) {
    final authority = RegExp(r'^https://([^/?#]+)').firstMatch(value)?.group(1);
    final uri = Uri.tryParse(value);
    if (authority == null ||
        authority.contains('@') ||
        uri == null ||
        uri.scheme != 'https' ||
        !uri.hasAuthority ||
        uri.host.isEmpty ||
        uri.userInfo.isNotEmpty ||
        uri.hasQuery ||
        uri.hasFragment ||
        !(uri.path.isEmpty || uri.path == '/')) {
      throw const FormatException('API_BASE_URL must be an HTTPS origin');
    }
    final host = uri.host.toLowerCase().replaceFirst(RegExp(r'\.$'), '');
    final loopback =
        host == 'localhost' ||
        host.endsWith('.localhost') ||
        host == '::1' ||
        host == '0.0.0.0' ||
        host.startsWith('127.') ||
        host == '10.0.2.2';
    if (!allowEmulator && loopback) {
      throw const FormatException('Release requires a phone-reachable API');
    }
    return uri;
  }
}

// HARD RULE: server credentials (Resend, SendSMS.mn, Gemini, Supabase secret,
// KMS and chain wallet keys) are deliberately absent from this build config.
