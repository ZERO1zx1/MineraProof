import 'dart:typed_data';

import 'package:c2pa_codec/c2pa_codec.dart';
import 'package:cryptography/cryptography.dart';

import '../services/device_signer.dart';

const _base45Alphabet = r'0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:';

final class CoseQrPayload {
  const CoseQrPayload({
    required this.lotCode,
    required this.mvLicense,
    required this.effectiveRevision,
    required this.sha256Prefix16,
    required this.issuedAtEpoch,
  });

  final String lotCode;
  final String mvLicense;
  final int effectiveRevision;
  final Uint8List sha256Prefix16;
  final int issuedAtEpoch;

  Map<int, Object?> toCborMap() => {
    1: lotCode,
    2: mvLicense,
    3: effectiveRevision,
    4: sha256Prefix16,
    5: issuedAtEpoch,
  };

  factory CoseQrPayload.fromCborMap(Map<Object?, Object?> value) {
    final lotCode = value[1];
    final mvLicense = value[2];
    final revision = value[3];
    final digest = value[4];
    final issuedAt = value[5];
    if (lotCode is! String ||
        mvLicense is! String ||
        revision is! int ||
        digest is! Uint8List ||
        digest.length != 16 ||
        issuedAt is! int ||
        revision < 0 ||
        issuedAt < 0) {
      throw const FormatException('INVALID_QR_PAYLOAD');
    }
    return CoseQrPayload(
      lotCode: lotCode,
      mvLicense: mvLicense,
      effectiveRevision: revision,
      sha256Prefix16: Uint8List.fromList(digest),
      issuedAtEpoch: issuedAt,
    );
  }
}

final class VerifiedCoseQr {
  const VerifiedCoseQr({required this.payload, required this.algorithm});
  final CoseQrPayload payload;
  final int algorithm;
}

/// Encodes a small, flat COSE payload map in RFC 8949 bytewise key order.
/// The library's general map encoder uses the older length-first order.
Uint8List encodeCosePayloadMap(Map<int, Object?> values) {
  if (values.length > 23) {
    throw const FormatException('COSE_PAYLOAD_MAP_TOO_LARGE');
  }
  final entries = [
    for (final entry in values.entries)
      (key: encodeCbor(entry.key), value: encodeCbor(entry.value)),
  ]..sort((first, second) {
    final limit = first.key.length < second.key.length
        ? first.key.length
        : second.key.length;
    for (var index = 0; index < limit; index++) {
      final difference = first.key[index] - second.key[index];
      if (difference != 0) return difference;
    }
    return first.key.length - second.key.length;
  });
  final bytes = BytesBuilder(copy: false)..addByte(0xa0 | entries.length);
  for (final entry in entries) {
    bytes
      ..add(entry.key)
      ..add(entry.value);
  }
  return bytes.takeBytes();
}

abstract final class CoseQrCodec {
  static const currentAlgorithm = -19;
  static const legacyAlgorithm = -8;
  static const maxBinaryBytes = 200;
  static const maxBase45Chars = 300;

  static Future<String> encodeAndSign(
    CoseQrPayload payload,
    DeviceSigner signer,
  ) async {
    final payloadBytes = encodeCosePayloadMap(payload.toCborMap());
    final headers = CoseHeaders.fromIntMap({1: currentAlgorithm});
    final unsigned = CoseSign1(
      protectedHeaders: headers,
      payload: payloadBytes,
      signature: Uint8List(64),
    );
    final signature = await signer.signRaw(unsigned.signatureStructure());
    final bytes = encodeCoseSign1(
      CoseSign1(
        protectedHeaders: headers,
        payload: payloadBytes,
        signature: Uint8List.fromList(signature),
        tagged: true,
      ),
    );
    if (bytes.length > maxBinaryBytes) {
      throw const FormatException('QR_BINARY_TOO_LARGE');
    }
    final encoded = base45Encode(bytes);
    if (encoded.length > maxBase45Chars) {
      throw const FormatException('QR_TEXT_TOO_LARGE');
    }
    return encoded;
  }

  static Future<VerifiedCoseQr> decodeAndVerify(
    String encoded,
    List<int> publicKey,
  ) async {
    if (encoded.length > maxBase45Chars || publicKey.length != 32) {
      throw const FormatException('INVALID_QR_INPUT');
    }
    final bytes = base45Decode(encoded);
    if (bytes.length > maxBinaryBytes) {
      throw const FormatException('QR_BINARY_TOO_LARGE');
    }
    final message = decodeCoseSign1(
      bytes,
      allowTagged: true,
      allowUntagged: false,
      maxNestingDepth: 8,
    );
    final algorithm = message.protectedHeaders[CoseHeaderLabels.alg];
    if (algorithm is! int ||
        (algorithm != currentAlgorithm && algorithm != legacyAlgorithm)) {
      throw const FormatException('UNSUPPORTED_COSE_ALGORITHM');
    }
    final embedded = message.payload;
    if (embedded == null || message.signature.length != 64) {
      throw const FormatException('INVALID_COSE_SIGN1');
    }
    final valid = await Ed25519().verify(
      message.signatureStructure(),
      signature: Signature(
        message.signature,
        publicKey: SimplePublicKey(publicKey, type: KeyPairType.ed25519),
      ),
    );
    if (!valid) {
      throw const FormatException('INVALID_SIGNATURE');
    }
    final decoded = decodeCbor(embedded, maxNestingDepth: 8);
    if (decoded is! Map<Object?, Object?>) {
      throw const FormatException('INVALID_QR_PAYLOAD');
    }
    return VerifiedCoseQr(
      payload: CoseQrPayload.fromCborMap(decoded),
      algorithm: algorithm,
    );
  }

  /// Parses only the bounded locator needed to fetch the authoritative key.
  /// The returned fields are untrusted until `decodeAndVerify` succeeds and
  /// every field is compared with the server trust record.
  static CoseQrPayload decodeUntrustedLocator(String encoded) {
    if (encoded.length > maxBase45Chars) {
      throw const FormatException('INVALID_QR_INPUT');
    }
    final bytes = base45Decode(encoded);
    if (bytes.length > maxBinaryBytes) {
      throw const FormatException('QR_BINARY_TOO_LARGE');
    }
    final message = decodeCoseSign1(
      bytes,
      allowTagged: true,
      allowUntagged: false,
      maxNestingDepth: 8,
    );
    final embedded = message.payload;
    if (embedded == null || message.signature.length != 64) {
      throw const FormatException('INVALID_COSE_SIGN1');
    }
    final decoded = decodeCbor(embedded, maxNestingDepth: 8);
    if (decoded is! Map<Object?, Object?>) {
      throw const FormatException('INVALID_QR_PAYLOAD');
    }
    return CoseQrPayload.fromCborMap(decoded);
  }

  static String base45Encode(List<int> bytes) {
    final output = StringBuffer();
    var index = 0;
    while (index + 1 < bytes.length) {
      var value = bytes[index] * 256 + bytes[index + 1];
      final first = value % 45;
      value ~/= 45;
      final second = value % 45;
      final third = value ~/ 45;
      output
        ..write(_base45Alphabet[first])
        ..write(_base45Alphabet[second])
        ..write(_base45Alphabet[third]);
      index += 2;
    }
    if (index < bytes.length) {
      final value = bytes[index];
      output
        ..write(_base45Alphabet[value % 45])
        ..write(_base45Alphabet[value ~/ 45]);
    }
    return output.toString();
  }

  static Uint8List base45Decode(String encoded) {
    final output = <int>[];
    var index = 0;
    while (index < encoded.length) {
      final remaining = encoded.length - index;
      if (remaining == 1) {
        throw const FormatException('INVALID_BASE45_LENGTH');
      }
      final first = _base45Value(encoded.codeUnitAt(index));
      final second = _base45Value(encoded.codeUnitAt(index + 1));
      if (remaining >= 3) {
        final third = _base45Value(encoded.codeUnitAt(index + 2));
        final value = first + second * 45 + third * 45 * 45;
        if (value > 65535) {
          throw const FormatException('INVALID_BASE45_VALUE');
        }
        output
          ..add(value ~/ 256)
          ..add(value % 256);
        index += 3;
      } else {
        final value = first + second * 45;
        if (value > 255) {
          throw const FormatException('INVALID_BASE45_VALUE');
        }
        output.add(value);
        index += 2;
      }
    }
    return Uint8List.fromList(output);
  }

  static int _base45Value(int codeUnit) {
    final value = _base45Alphabet.indexOf(String.fromCharCode(codeUnit));
    if (value < 0) {
      throw const FormatException('INVALID_BASE45_CHARACTER');
    }
    return value;
  }
}
