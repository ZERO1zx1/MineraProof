import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:json_canonicalizer/json_canonicalizer.dart';
import 'package:mineraproof_mobile/models/cose_qr_payload.dart';

void main() {
  final vectors =
      jsonDecode(
            File('../fixtures/crypto/canonical_vectors.json').readAsStringSync(),
          )
          as Map<String, dynamic>;
  for (final vector in vectors['jcs'] as List<dynamic>) {
    test(vector['name'] as String, () {
      final payload = jsonDecode(vector['input'] as String);
      expect(utf8.decode(canonicalizeUtf8(payload)), vector['encoded']);
    });
  }
  for (final vector in vectors['cbor'] as List<dynamic>) {
    test(vector['name'] as String, () {
      final entries = vector['entries'] as List<dynamic>;
      final payload = {for (final entry in entries) entry[0] as int: entry[1]};
      final encoded = encodeCosePayloadMap(payload);
      final hex = encoded.map((byte) => byte.toRadixString(16).padLeft(2, '0'));
      expect(hex.join(), vector['encoded_hex']);
    });
  }
}
