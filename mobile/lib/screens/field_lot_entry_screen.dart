import 'dart:convert';

import 'package:cryptography/cryptography.dart';
import 'package:drift/drift.dart';
import 'package:flutter_secure_storage/flutter_secure_storage.dart';
import 'package:json_canonicalizer/json_canonicalizer.dart';
import 'package:material_ui/material_ui.dart';
import 'package:qr_flutter/qr_flutter.dart';
import 'package:uuid/uuid.dart';

import '../models/app_database.dart';
import '../models/cose_qr_payload.dart';
import '../services/device_signer.dart';

class FieldLotEntryScreen extends StatefulWidget {
  const FieldLotEntryScreen({
    super.key,
    required this.database,
    required this.signer,
  });

  final AppDatabase database;
  final DeviceSigner signer;

  @override
  State<FieldLotEntryScreen> createState() => _FieldLotEntryScreenState();
}

class _FieldLotEntryScreenState extends State<FieldLotEntryScreen> {
  static const _storage = FlutterSecureStorage();
  final _form = GlobalKey<FormState>();
  final _lotCode = TextEditingController();
  final _mvLicense = TextEditingController();
  final _weight = TextEditingController();
  final _seal = TextEditingController();
  final _west = TextEditingController();
  final _south = TextEditingController();
  final _east = TextEditingController();
  final _north = TextEditingController();
  String? _qr;
  String _status = 'Талбайн шинэ lot';
  bool _busy = false;

  @override
  void dispose() {
    for (final controller in [
      _lotCode,
      _mvLicense,
      _weight,
      _seal,
      _west,
      _south,
      _east,
      _north,
    ]) {
      controller.dispose();
    }
    super.dispose();
  }

  Future<void> _queue() async {
    if (!_form.currentState!.validate()) return;
    setState(() => _busy = true);
    try {
      final west = double.parse(_west.text);
      final south = double.parse(_south.text);
      final east = double.parse(_east.text);
      final north = double.parse(_north.text);
      if (west >= east ||
          south >= north ||
          west < -180 ||
          east > 180 ||
          south < -90 ||
          north > 90) {
        throw const FormatException('INVALID_CONCESSION_BOUNDS');
      }
      final lotId = const Uuid().v7();
      final idempotencyKey = const Uuid().v7();
      final deviceId = await _storage.read(key: 'mp_device_id');
      if (deviceId == null) {
        throw const FormatException('DEVICE_KEY_NOT_PROVISIONED');
      }
      final seal = _seal.text.trim().toUpperCase();
      final payload = <String, dynamic>{
        'lot_code': _lotCode.text.trim().toUpperCase(),
        'mv_license': _mvLicense.text.trim().toUpperCase(),
        'net_weight_t': _weight.text.trim(),
        'seal_uid_ntag424': seal.isEmpty ? null : seal,
        'concession_geojson': {
          'type': 'Polygon',
          'coordinates': [
            [
              [west, south],
              [east, south],
              [east, north],
              [west, north],
              [west, south],
            ],
          ],
        },
        '_sync': {
          'device_id': deviceId,
          'idempotency_key': idempotencyKey,
          'lot_id': lotId,
          'parent_hash': List.filled(64, '0').join(),
        },
      };
      final canonicalBytes = canonicalizeUtf8(payload);
      final signature = await widget.signer.signPassportPayload(payload);
      await widget.database.queueLotAndMutation(
        LocalLot(
          id: lotId,
          lotCode: payload['lot_code'] as String,
          mvLicense: payload['mv_license'] as String,
          netWeightT: payload['net_weight_t'] as String,
          sealUid: seal.isEmpty ? null : seal,
          currHash: List.filled(64, '0').join(),
          latestRevision: 0,
          effectiveRevision: 0,
          syncState: 'QUEUED_LOCAL',
          updatedAtUtc: DateTime.now().toUtc(),
        ),
        SyncOutboxCompanion.insert(
          idempotencyKey: idempotencyKey,
          lotId: lotId,
          parentHash: List.filled(64, '0').join(),
          canonicalJson: utf8.decode(canonicalBytes),
          ed25519Sig: signature,
          retryCount: const Value(0),
          createdAtUtc: Value(DateTime.now().toUtc()),
        ),
      );
      final digest = await Sha256().hash(canonicalBytes);
      final qr = await CoseQrCodec.encodeAndSign(
        CoseQrPayload(
          lotCode: payload['lot_code'] as String,
          mvLicense: payload['mv_license'] as String,
          effectiveRevision: 0,
          sha256Prefix16: Uint8List.fromList(digest.bytes.take(16).toList()),
          issuedAtEpoch: DateTime.now().toUtc().millisecondsSinceEpoch ~/ 1000,
        ),
        widget.signer,
      );
      if (!mounted) return;
      setState(() {
        _qr = qr;
        _status = 'ATOMIC SQLITE QUEUE · COSE SIGNED';
      });
    } catch (error) {
      if (mounted) setState(() => _status = error.toString());
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  @override
  Widget build(BuildContext context) => Scaffold(
    appBar: AppBar(title: const Text('Offline lot үүсгэх')),
    body: SafeArea(
      child: Form(
        key: _form,
        child: ListView(
          padding: const EdgeInsets.all(20),
          children: [
            Text(_status, style: Theme.of(context).textTheme.titleMedium),
            const SizedBox(height: 16),
            _field(_lotCode, 'Lot code', pattern: r'^MN-[A-Z]{2}-\d{4}-\d{4}$'),
            _field(_mvLicense, 'MV license', pattern: r'^MV-\d{4,}$'),
            _field(_weight, 'Net tonnes', decimal: true),
            _field(
              _seal,
              'NTAG UID (optional)',
              required: false,
              pattern: r'^[0-9A-Fa-f]{14}$',
            ),
            const SizedBox(height: 12),
            const Text('MRPAM concession WGS84 bounds'),
            _field(_west, 'West longitude', decimal: true),
            _field(_south, 'South latitude', decimal: true),
            _field(_east, 'East longitude', decimal: true),
            _field(_north, 'North latitude', decimal: true),
            const SizedBox(height: 16),
            FilledButton.icon(
              onPressed: _busy ? null : _queue,
              icon: const Icon(Icons.offline_bolt),
              label: const Text('SIGN & OFFLINE QUEUE'),
            ),
            if (_qr != null) ...[
              const SizedBox(height: 24),
              ColoredBox(
                color: Colors.white,
                child: Padding(
                  padding: const EdgeInsets.all(16),
                  child: QrImageView(data: _qr!, version: QrVersions.auto),
                ),
              ),
              const SizedBox(height: 8),
              const Text('<200B COSE_Sign1 · Base45 · alg -19'),
              SelectableText(_qr!, maxLines: 3),
            ],
          ],
        ),
      ),
    ),
  );

  Widget _field(
    TextEditingController controller,
    String label, {
    bool required = true,
    bool decimal = false,
    String? pattern,
  }) => Padding(
    padding: const EdgeInsets.only(top: 10),
    child: TextFormField(
      controller: controller,
      keyboardType: decimal
          ? const TextInputType.numberWithOptions(decimal: true, signed: true)
          : TextInputType.text,
      decoration: InputDecoration(labelText: label),
      validator: (value) {
        final text = value?.trim() ?? '';
        if (!required && text.isEmpty) return null;
        if (text.isEmpty) return 'Заавал бөглөнө';
        if (decimal && double.tryParse(text) == null) {
          return 'Тоон утга оруулна';
        }
        if (pattern != null && !RegExp(pattern).hasMatch(text)) {
          return 'Формат буруу';
        }
        return null;
      },
    ),
  );
}
