import 'package:flutter_test/flutter_test.dart';
import 'package:mineraproof_mobile/services/nfc_service.dart';

void main() {
  test('parses strict NTAG 424 DNA SUN URL parameters', () {
    final value = NfcService.parseSunUri(
      Uri.parse(
        'https://verify.mineraproof.mn/p/MN-CU-2026-0001?uid=04A1B2C3D4E5F6&ctr=00010A&cmac=0011223344556677',
      ),
    );
    expect(value.uid, '04A1B2C3D4E5F6');
    expect(value.counter, '00010A');
    expect(value.cmac, '0011223344556677');
  });

  test('rejects non-HTTPS, malformed UID, counter, and CMAC', () {
    expect(
      () => NfcService.parseSunUri(
        Uri.parse('http://verify.mineraproof.mn/p/x?uid=04A1&ctr=1&cmac=00'),
      ),
      throwsFormatException,
    );
    expect(
      () => NfcService.parseSunUri(
        Uri.parse(
          'https://verify.mineraproof.mn/p/x?uid=04A1B2C3D4E5F6&ctr=000001&cmac=NOTHEX0000000000',
        ),
      ),
      throwsFormatException,
    );
  });
}
