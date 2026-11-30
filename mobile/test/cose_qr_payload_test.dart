import 'dart:convert';
import 'dart:typed_data';

import 'package:flutter_secure_storage/flutter_secure_storage.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mineraproof_mobile/models/cose_qr_payload.dart';
import 'package:mineraproof_mobile/services/device_signer.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  setUp(() {
    FlutterSecureStorage.setMockInitialValues({});
  });

  test('RFC 9285 Base45 reference vector round-trips', () {
    final encoded = CoseQrCodec.base45Encode('AB'.codeUnits);
    expect(encoded, 'BB8');
    expect(CoseQrCodec.base45Decode(encoded), 'AB'.codeUnits);
  });

  test(
    'tagged deterministic COSE Sign1 verifies and detects tampering',
    () async {
      final signer = DeviceSigner(storage: const FlutterSecureStorage());
      final payload = CoseQrPayload(
        lotCode: 'MN-CU-2026-0001',
        mvLicense: 'MV-123456',
        effectiveRevision: 3,
        sha256Prefix16: Uint8List.fromList(List<int>.generate(16, (i) => i)),
        issuedAtEpoch: 1795996800,
      );
      final encoded = await CoseQrCodec.encodeAndSign(payload, signer);
      expect(encoded.length, lessThanOrEqualTo(CoseQrCodec.maxBase45Chars));
      final locator = CoseQrCodec.decodeUntrustedLocator(encoded);
      expect(locator.lotCode, payload.lotCode);
      expect(locator.effectiveRevision, payload.effectiveRevision);
      final publicKey = await signer.publicKey();
      final decoded = await CoseQrCodec.decodeAndVerify(
        encoded,
        base64Url.decode(base64Url.normalize(publicKey)),
      );
      expect(decoded.algorithm, CoseQrCodec.currentAlgorithm);
      expect(decoded.payload.lotCode, payload.lotCode);
      expect(
        decoded.payload.sha256Prefix16,
        orderedEquals(payload.sha256Prefix16),
      );

      final bytes = CoseQrCodec.base45Decode(encoded);
      bytes[bytes.length - 1] ^= 1;
      final tampered = CoseQrCodec.base45Encode(bytes);
      expect(
        () => CoseQrCodec.decodeAndVerify(
          tampered,
          base64Url.decode(base64Url.normalize(publicKey)),
        ),
        throwsA(isA<FormatException>()),
      );
    },
  );
}
