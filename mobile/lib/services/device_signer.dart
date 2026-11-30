import 'dart:convert';
import 'dart:typed_data';
import 'package:cryptography/cryptography.dart';
import 'package:flutter_secure_storage/flutter_secure_storage.dart';
import 'package:json_canonicalizer/json_canonicalizer.dart';

class DeviceSigner {
  DeviceSigner({FlutterSecureStorage? storage})
    : _storage =
          storage ??
          const FlutterSecureStorage(
            aOptions: AndroidOptions.biometric(
              enforceBiometrics: true,
              requireBiometricsPerOperation: true,
              biometricType: AndroidBiometricType.strongBiometricOnly,
              biometricPromptTitle: 'MineraProof гарын үсэг',
              biometricPromptSubtitle:
                  'Төхөөрөмжийн түлхүүрийг хурууны хээгээр нээнэ үү',
            ),
          );

  static const _privateKeyName = 'mp_ed25519_private_v1';
  static const _publicKeyName = 'mp_ed25519_public_v1';
  static const passportDomain = 'MineraProof-Passport-v1:';
  final FlutterSecureStorage _storage;
  final Ed25519 _algorithm = Ed25519();

  Future<String> publicKey() async {
    await _ensureKeyPair();
    return (await _storage.read(key: _publicKeyName))!;
  }

  Future<String> signPassportPayload(Map<String, dynamic> payload) async {
    return signDomainPayload(passportDomain, payload);
  }

  Future<String> signDomainPayload(
    String domain,
    Map<String, dynamic> payload,
  ) async {
    final canonical = canonicalizeUtf8(payload);
    final digest = await Sha256().hash(canonical);
    final message = <int>[...utf8.encode(domain), ...digest.bytes];
    final keyPair = await _ensureKeyPair();
    final signature = await _algorithm.sign(message, keyPair: keyPair);
    return base64Url.encode(signature.bytes).replaceAll('=', '');
  }

  Future<List<int>> signRaw(List<int> message) async {
    final signature = await _algorithm.sign(
      message,
      keyPair: await _ensureKeyPair(),
    );
    return signature.bytes;
  }

  /// Biometric unlock happens once at the start of an explicitly visible GPS
  /// tracking session. The decrypted seed exists only in this in-memory object
  /// and is zeroed when tracking stops; it is never written outside Keystore-
  /// protected secure storage.
  Future<TrackingSignerSession> openTrackingSession() async {
    final extracted = await (await _ensureKeyPair()).extract();
    return TrackingSignerSession(
      Uint8List.fromList(extracted.bytes),
      Uint8List.fromList(extracted.publicKey.bytes),
    );
  }

  Future<SimpleKeyPairData> _ensureKeyPair() async {
    final privateEncoded = await _storage.read(key: _privateKeyName);
    final publicEncoded = await _storage.read(key: _publicKeyName);
    if (privateEncoded != null && publicEncoded != null) {
      return SimpleKeyPairData(
        base64Url.decode(base64Url.normalize(privateEncoded)),
        publicKey: SimplePublicKey(
          base64Url.decode(base64Url.normalize(publicEncoded)),
          type: KeyPairType.ed25519,
        ),
        type: KeyPairType.ed25519,
      );
    }
    final generated = await _algorithm.newKeyPair();
    final extracted = await generated.extract();
    final privateValue = base64Url.encode(extracted.bytes).replaceAll('=', '');
    final publicValue = base64Url
        .encode(extracted.publicKey.bytes)
        .replaceAll('=', '');
    await _storage.write(key: _privateKeyName, value: privateValue);
    await _storage.write(key: _publicKeyName, value: publicValue);
    return extracted;
  }
}

final class TrackingSignerSession {
  TrackingSignerSession(this._privateKey, this._publicKey);

  final Uint8List _privateKey;
  final Uint8List _publicKey;
  final Ed25519 _algorithm = Ed25519();
  bool _closed = false;

  Future<String> signPassportPayload(Map<String, dynamic> payload) async {
    if (_closed) throw StateError('TRACKING_SIGNER_CLOSED');
    final canonical = canonicalizeUtf8(payload);
    final digest = await Sha256().hash(canonical);
    final keyPair = SimpleKeyPairData(
      _privateKey,
      publicKey: SimplePublicKey(_publicKey, type: KeyPairType.ed25519),
      type: KeyPairType.ed25519,
    );
    final signature = await _algorithm.sign(<int>[
      ...utf8.encode(DeviceSigner.passportDomain),
      ...digest.bytes,
    ], keyPair: keyPair);
    return base64Url.encode(signature.bytes).replaceAll('=', '');
  }

  void close() {
    _privateKey.fillRange(0, _privateKey.length, 0);
    _publicKey.fillRange(0, _publicKey.length, 0);
    _closed = true;
  }
}
