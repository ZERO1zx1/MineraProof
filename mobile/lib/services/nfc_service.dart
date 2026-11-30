import 'dart:async';
import 'dart:convert';

import 'package:nfc_manager/nfc_manager.dart';
import 'package:nfc_manager/ndef_record.dart';
import 'package:nfc_manager_ndef/nfc_manager_ndef.dart';

final class SunParameters {
  const SunParameters({
    required this.uid,
    required this.counter,
    required this.cmac,
    required this.uri,
  });

  final String uid;
  final String counter;
  final String cmac;
  final Uri uri;

  Map<String, String> toQuery() => {
    'sun_uid': uid,
    'sun_ctr': counter,
    'sun_cmac': cmac,
  };
}

final class NfcService {
  Future<NfcAvailability> availability() =>
      NfcManager.instance.checkAvailability();

  Future<SunParameters> scanSun({
    Duration timeout = const Duration(seconds: 30),
  }) async {
    final state = await availability();
    if (state != NfcAvailability.enabled) {
      throw StateError(
        state == NfcAvailability.disabled ? 'NFC_DISABLED' : 'NFC_UNSUPPORTED',
      );
    }
    final result = Completer<SunParameters>();
    await NfcManager.instance.startSession(
      pollingOptions: const {NfcPollingOption.iso14443},
      noPlatformSoundsAndroid: false,
      onDiscovered: (tag) async {
        try {
          final ndef = Ndef.from(tag);
          if (ndef == null) {
            throw const FormatException('NDEF_NOT_SUPPORTED');
          }
          final message = ndef.cachedMessage ?? await ndef.read();
          if (message == null || message.records.isEmpty) {
            throw const FormatException('NDEF_EMPTY');
          }
          final uri = _uriFromRecord(message.records.first);
          final parsed = parseSunUri(uri);
          if (!result.isCompleted) {
            result.complete(parsed);
          }
          await NfcManager.instance.stopSession(
            alertMessageIos: 'MineraProof tag read',
          );
        } catch (error, stack) {
          if (!result.isCompleted) {
            result.completeError(error, stack);
          }
          await NfcManager.instance.stopSession(
            errorMessageIos: 'Invalid MineraProof tag',
          );
        }
      },
    );
    try {
      return await result.future.timeout(timeout);
    } on TimeoutException {
      await NfcManager.instance.stopSession(
        errorMessageIos: 'NFC scan timed out',
      );
      rethrow;
    }
  }

  static SunParameters parseSunUri(Uri uri) {
    if (uri.scheme != 'https') {
      throw const FormatException('SUN_URI_MUST_USE_HTTPS');
    }
    final uid = (uri.queryParameters['uid'] ?? uri.queryParameters['sun_uid'])
        ?.toUpperCase();
    final counter =
        (uri.queryParameters['ctr'] ?? uri.queryParameters['sun_ctr'])
            ?.toUpperCase();
    final cmac =
        (uri.queryParameters['cmac'] ?? uri.queryParameters['sun_cmac'])
            ?.toUpperCase();
    if (uid == null || !RegExp(r'^[0-9A-F]{14}$').hasMatch(uid)) {
      throw const FormatException('SUN_UID_INVALID');
    }
    if (counter == null || !RegExp(r'^[0-9A-F]{6}$').hasMatch(counter)) {
      throw const FormatException('SUN_COUNTER_INVALID');
    }
    if (cmac == null ||
        !RegExp(r'^(?:[0-9A-F]{16}|[0-9A-F]{32})$').hasMatch(cmac)) {
      throw const FormatException('SUN_CMAC_INVALID');
    }
    return SunParameters(uid: uid, counter: counter, cmac: cmac, uri: uri);
  }

  static Uri _uriFromRecord(NdefRecord record) {
    final isUri =
        record.typeNameFormat == TypeNameFormat.wellKnown &&
        record.type.length == 1 &&
        record.type.first == 0x55;
    if (!isUri || record.payload.isEmpty) {
      throw const FormatException('NDEF_URI_REQUIRED');
    }
    const prefixes = <String>[
      '',
      'http://www.',
      'https://www.',
      'http://',
      'https://',
      'tel:',
      'mailto:',
      'ftp://anonymous:anonymous@',
      'ftp://ftp.',
      'ftps://',
      'sftp://',
      'smb://',
      'nfs://',
      'ftp://',
      'dav://',
      'news:',
      'telnet://',
      'imap:',
      'rtsp://',
      'urn:',
      'pop:',
      'sip:',
      'sips:',
      'tftp:',
      'btspp://',
      'btl2cap://',
      'btgoep://',
      'tcpobex://',
      'irdaobex://',
      'file://',
      'urn:epc:id:',
      'urn:epc:tag:',
      'urn:epc:pat:',
      'urn:epc:raw:',
      'urn:epc:',
      'urn:nfc:',
    ];
    final prefixIndex = record.payload.first;
    if (prefixIndex >= prefixes.length) {
      throw const FormatException('NDEF_URI_PREFIX_INVALID');
    }
    final suffix = utf8.decode(
      record.payload.sublist(1),
      allowMalformed: false,
    );
    final uri = Uri.tryParse('${prefixes[prefixIndex]}$suffix');
    if (uri == null || !uri.hasScheme) {
      throw const FormatException('NDEF_URI_INVALID');
    }
    return uri;
  }
}
