import 'package:flutter_test/flutter_test.dart';
import 'package:mineraproof_mobile/core/app_config.dart';

void main() {
  test('accepts a phone-reachable HTTPS API origin', () {
    expect(
      AppConfig.parseApiOrigin('https://api.example.test').host,
      'api.example.test',
    );
    expect(
      AppConfig.parseApiOrigin('https://api.example.test:8443/').port,
      8443,
    );
  });

  test('refuses insecure or ambiguous API origins', () {
    for (final input in [
      'http://api.example.test',
      'https:///missing-host',
      'https://account:pass@api.example.test',
      'https://@api.example.test',
      'https://api.example.test/unused-prefix',
      'https://api.example.test/?debug=true',
      'https://api.example.test/#test',
    ]) {
      expect(
        () => AppConfig.parseApiOrigin(input),
        throwsFormatException,
        reason: input,
      );
    }
  });

  test('emulator HTTPS origins are development-only', () {
    for (final input in [
      'https://localhost',
      'https://127.0.0.2',
      'https://localhost.',
      'https://[::1]',
      'https://10.0.2.2:8080',
    ]) {
      expect(
        () => AppConfig.parseApiOrigin(input),
        throwsFormatException,
        reason: input,
      );
      expect(
        AppConfig.parseApiOrigin(input, allowEmulator: true).scheme,
        'https',
      );
    }
  });
}
