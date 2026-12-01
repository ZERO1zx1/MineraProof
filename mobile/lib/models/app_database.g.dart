// GENERATED CODE - DO NOT MODIFY BY HAND

part of 'app_database.dart';

// ignore_for_file: type=lint
class $LocalLotsTable extends LocalLots
    with TableInfo<$LocalLotsTable, LocalLot> {
  @override
  final GeneratedDatabase attachedDatabase;
  final String? _alias;
  $LocalLotsTable(this.attachedDatabase, [this._alias]);
  static const VerificationMeta _idMeta = const VerificationMeta('id');
  @override
  late final GeneratedColumn<String> id = GeneratedColumn<String>(
    'id',
    aliasedName,
    false,
    type: DriftSqlType.string,
    requiredDuringInsert: true,
  );
  static const VerificationMeta _lotCodeMeta = const VerificationMeta(
    'lotCode',
  );
  @override
  late final GeneratedColumn<String> lotCode = GeneratedColumn<String>(
    'lot_code',
    aliasedName,
    false,
    type: DriftSqlType.string,
    requiredDuringInsert: true,
    defaultConstraints: GeneratedColumn.constraintIsAlways('UNIQUE'),
  );
  static const VerificationMeta _mvLicenseMeta = const VerificationMeta(
    'mvLicense',
  );
  @override
  late final GeneratedColumn<String> mvLicense = GeneratedColumn<String>(
    'mv_license',
    aliasedName,
    false,
    type: DriftSqlType.string,
    requiredDuringInsert: true,
  );
  static const VerificationMeta _netWeightTMeta = const VerificationMeta(
    'netWeightT',
  );
  @override
  late final GeneratedColumn<String> netWeightT = GeneratedColumn<String>(
    'net_weight_t',
    aliasedName,
    false,
    type: DriftSqlType.string,
    requiredDuringInsert: true,
  );
  static const VerificationMeta _sealUidMeta = const VerificationMeta(
    'sealUid',
  );
  @override
  late final GeneratedColumn<String> sealUid = GeneratedColumn<String>(
    'seal_uid',
    aliasedName,
    true,
    type: DriftSqlType.string,
    requiredDuringInsert: false,
  );
  static const VerificationMeta _currHashMeta = const VerificationMeta(
    'currHash',
  );
  @override
  late final GeneratedColumn<String> currHash = GeneratedColumn<String>(
    'curr_hash',
    aliasedName,
    false,
    additionalChecks: GeneratedColumn.checkTextLength(
      minTextLength: 64,
      maxTextLength: 64,
    ),
    type: DriftSqlType.string,
    requiredDuringInsert: true,
  );
  static const VerificationMeta _latestRevisionMeta = const VerificationMeta(
    'latestRevision',
  );
  @override
  late final GeneratedColumn<int> latestRevision = GeneratedColumn<int>(
    'latest_revision',
    aliasedName,
    false,
    type: DriftSqlType.int,
    requiredDuringInsert: false,
    defaultValue: const Constant(0),
  );
  static const VerificationMeta _effectiveRevisionMeta = const VerificationMeta(
    'effectiveRevision',
  );
  @override
  late final GeneratedColumn<int> effectiveRevision = GeneratedColumn<int>(
    'effective_revision',
    aliasedName,
    false,
    type: DriftSqlType.int,
    requiredDuringInsert: false,
    defaultValue: const Constant(0),
  );
  static const VerificationMeta _syncStateMeta = const VerificationMeta(
    'syncState',
  );
  @override
  late final GeneratedColumn<String> syncState = GeneratedColumn<String>(
    'sync_state',
    aliasedName,
    false,
    type: DriftSqlType.string,
    requiredDuringInsert: false,
    defaultValue: const Constant('QUEUED_LOCAL'),
  );
  static const VerificationMeta _updatedAtUtcMeta = const VerificationMeta(
    'updatedAtUtc',
  );
  @override
  late final GeneratedColumn<DateTime> updatedAtUtc = GeneratedColumn<DateTime>(
    'updated_at_utc',
    aliasedName,
    false,
    type: DriftSqlType.dateTime,
    requiredDuringInsert: false,
    defaultValue: currentDateAndTime,
  );
  @override
  List<GeneratedColumn> get $columns => [
    id,
    lotCode,
    mvLicense,
    netWeightT,
    sealUid,
    currHash,
    latestRevision,
    effectiveRevision,
    syncState,
    updatedAtUtc,
  ];
  @override
  String get aliasedName => _alias ?? actualTableName;
  @override
  String get actualTableName => $name;
  static const String $name = 'local_lots';
  @override
  VerificationContext validateIntegrity(
    Insertable<LocalLot> instance, {
    bool isInserting = false,
  }) {
    final context = VerificationContext();
    final data = instance.toColumns(true);
    if (data.containsKey('id')) {
      context.handle(_idMeta, id.isAcceptableOrUnknown(data['id']!, _idMeta));
    } else if (isInserting) {
      context.missing(_idMeta);
    }
    if (data.containsKey('lot_code')) {
      context.handle(
        _lotCodeMeta,
        lotCode.isAcceptableOrUnknown(data['lot_code']!, _lotCodeMeta),
      );
    } else if (isInserting) {
      context.missing(_lotCodeMeta);
    }
    if (data.containsKey('mv_license')) {
      context.handle(
        _mvLicenseMeta,
        mvLicense.isAcceptableOrUnknown(data['mv_license']!, _mvLicenseMeta),
      );
    } else if (isInserting) {
      context.missing(_mvLicenseMeta);
    }
    if (data.containsKey('net_weight_t')) {
      context.handle(
        _netWeightTMeta,
        netWeightT.isAcceptableOrUnknown(
          data['net_weight_t']!,
          _netWeightTMeta,
        ),
      );
    } else if (isInserting) {
      context.missing(_netWeightTMeta);
    }
    if (data.containsKey('seal_uid')) {
      context.handle(
        _sealUidMeta,
        sealUid.isAcceptableOrUnknown(data['seal_uid']!, _sealUidMeta),
      );
    }
    if (data.containsKey('curr_hash')) {
      context.handle(
        _currHashMeta,
        currHash.isAcceptableOrUnknown(data['curr_hash']!, _currHashMeta),
      );
    } else if (isInserting) {
      context.missing(_currHashMeta);
    }
    if (data.containsKey('latest_revision')) {
      context.handle(
        _latestRevisionMeta,
        latestRevision.isAcceptableOrUnknown(
          data['latest_revision']!,
          _latestRevisionMeta,
        ),
      );
    }
    if (data.containsKey('effective_revision')) {
      context.handle(
        _effectiveRevisionMeta,
        effectiveRevision.isAcceptableOrUnknown(
          data['effective_revision']!,
          _effectiveRevisionMeta,
        ),
      );
    }
    if (data.containsKey('sync_state')) {
      context.handle(
        _syncStateMeta,
        syncState.isAcceptableOrUnknown(data['sync_state']!, _syncStateMeta),
      );
    }
    if (data.containsKey('updated_at_utc')) {
      context.handle(
        _updatedAtUtcMeta,
        updatedAtUtc.isAcceptableOrUnknown(
          data['updated_at_utc']!,
          _updatedAtUtcMeta,
        ),
      );
    }
    return context;
  }

  @override
  Set<GeneratedColumn> get $primaryKey => {id};
  @override
  LocalLot map(Map<String, dynamic> data, {String? tablePrefix}) {
    final effectivePrefix = tablePrefix != null ? '$tablePrefix.' : '';
    return LocalLot(
      id: attachedDatabase.typeMapping.read(
        DriftSqlType.string,
        data['${effectivePrefix}id'],
      )!,
      lotCode: attachedDatabase.typeMapping.read(
        DriftSqlType.string,
        data['${effectivePrefix}lot_code'],
      )!,
      mvLicense: attachedDatabase.typeMapping.read(
        DriftSqlType.string,
        data['${effectivePrefix}mv_license'],
      )!,
      netWeightT: attachedDatabase.typeMapping.read(
        DriftSqlType.string,
        data['${effectivePrefix}net_weight_t'],
      )!,
      sealUid: attachedDatabase.typeMapping.read(
        DriftSqlType.string,
        data['${effectivePrefix}seal_uid'],
      ),
      currHash: attachedDatabase.typeMapping.read(
        DriftSqlType.string,
        data['${effectivePrefix}curr_hash'],
      )!,
      latestRevision: attachedDatabase.typeMapping.read(
        DriftSqlType.int,
        data['${effectivePrefix}latest_revision'],
      )!,
      effectiveRevision: attachedDatabase.typeMapping.read(
        DriftSqlType.int,
        data['${effectivePrefix}effective_revision'],
      )!,
      syncState: attachedDatabase.typeMapping.read(
        DriftSqlType.string,
        data['${effectivePrefix}sync_state'],
      )!,
      updatedAtUtc: attachedDatabase.typeMapping.read(
        DriftSqlType.dateTime,
        data['${effectivePrefix}updated_at_utc'],
      )!,
    );
  }

  @override
  $LocalLotsTable createAlias(String alias) {
    return $LocalLotsTable(attachedDatabase, alias);
  }
}

class LocalLot extends DataClass implements Insertable<LocalLot> {
  final String id;
  final String lotCode;
  final String mvLicense;
  final String netWeightT;
  final String? sealUid;
  final String currHash;
  final int latestRevision;
  final int effectiveRevision;
  final String syncState;
  final DateTime updatedAtUtc;
  const LocalLot({
    required this.id,
    required this.lotCode,
    required this.mvLicense,
    required this.netWeightT,
    this.sealUid,
    required this.currHash,
    required this.latestRevision,
    required this.effectiveRevision,
    required this.syncState,
    required this.updatedAtUtc,
  });
  @override
  Map<String, Expression> toColumns(bool nullToAbsent) {
    final map = <String, Expression>{};
    map['id'] = Variable<String>(id);
    map['lot_code'] = Variable<String>(lotCode);
    map['mv_license'] = Variable<String>(mvLicense);
    map['net_weight_t'] = Variable<String>(netWeightT);
    if (!nullToAbsent || sealUid != null) {
      map['seal_uid'] = Variable<String>(sealUid);
    }
    map['curr_hash'] = Variable<String>(currHash);
    map['latest_revision'] = Variable<int>(latestRevision);
    map['effective_revision'] = Variable<int>(effectiveRevision);
    map['sync_state'] = Variable<String>(syncState);
    map['updated_at_utc'] = Variable<DateTime>(updatedAtUtc);
    return map;
  }

  LocalLotsCompanion toCompanion(bool nullToAbsent) {
    return LocalLotsCompanion(
      id: Value(id),
      lotCode: Value(lotCode),
      mvLicense: Value(mvLicense),
      netWeightT: Value(netWeightT),
      sealUid: sealUid == null && nullToAbsent
          ? const Value.absent()
          : Value(sealUid),
      currHash: Value(currHash),
      latestRevision: Value(latestRevision),
      effectiveRevision: Value(effectiveRevision),
      syncState: Value(syncState),
      updatedAtUtc: Value(updatedAtUtc),
    );
  }

  factory LocalLot.fromJson(
    Map<String, dynamic> json, {
    ValueSerializer? serializer,
  }) {
    serializer ??= driftRuntimeOptions.defaultSerializer;
    return LocalLot(
      id: serializer.fromJson<String>(json['id']),
      lotCode: serializer.fromJson<String>(json['lotCode']),
      mvLicense: serializer.fromJson<String>(json['mvLicense']),
      netWeightT: serializer.fromJson<String>(json['netWeightT']),
      sealUid: serializer.fromJson<String?>(json['sealUid']),
      currHash: serializer.fromJson<String>(json['currHash']),
      latestRevision: serializer.fromJson<int>(json['latestRevision']),
      effectiveRevision: serializer.fromJson<int>(json['effectiveRevision']),
      syncState: serializer.fromJson<String>(json['syncState']),
      updatedAtUtc: serializer.fromJson<DateTime>(json['updatedAtUtc']),
    );
  }
  @override
  Map<String, dynamic> toJson({ValueSerializer? serializer}) {
    serializer ??= driftRuntimeOptions.defaultSerializer;
    return <String, dynamic>{
      'id': serializer.toJson<String>(id),
      'lotCode': serializer.toJson<String>(lotCode),
      'mvLicense': serializer.toJson<String>(mvLicense),
      'netWeightT': serializer.toJson<String>(netWeightT),
      'sealUid': serializer.toJson<String?>(sealUid),
      'currHash': serializer.toJson<String>(currHash),
      'latestRevision': serializer.toJson<int>(latestRevision),
      'effectiveRevision': serializer.toJson<int>(effectiveRevision),
      'syncState': serializer.toJson<String>(syncState),
      'updatedAtUtc': serializer.toJson<DateTime>(updatedAtUtc),
    };
  }

  LocalLot copyWith({
    String? id,
    String? lotCode,
    String? mvLicense,
    String? netWeightT,
    Value<String?> sealUid = const Value.absent(),
    String? currHash,
    int? latestRevision,
    int? effectiveRevision,
    String? syncState,
    DateTime? updatedAtUtc,
  }) => LocalLot(
    id: id ?? this.id,
    lotCode: lotCode ?? this.lotCode,
    mvLicense: mvLicense ?? this.mvLicense,
    netWeightT: netWeightT ?? this.netWeightT,
    sealUid: sealUid.present ? sealUid.value : this.sealUid,
    currHash: currHash ?? this.currHash,
    latestRevision: latestRevision ?? this.latestRevision,
    effectiveRevision: effectiveRevision ?? this.effectiveRevision,
    syncState: syncState ?? this.syncState,
    updatedAtUtc: updatedAtUtc ?? this.updatedAtUtc,
  );
  LocalLot copyWithCompanion(LocalLotsCompanion data) {
    return LocalLot(
      id: data.id.present ? data.id.value : this.id,
      lotCode: data.lotCode.present ? data.lotCode.value : this.lotCode,
      mvLicense: data.mvLicense.present ? data.mvLicense.value : this.mvLicense,
      netWeightT: data.netWeightT.present
          ? data.netWeightT.value
          : this.netWeightT,
      sealUid: data.sealUid.present ? data.sealUid.value : this.sealUid,
      currHash: data.currHash.present ? data.currHash.value : this.currHash,
      latestRevision: data.latestRevision.present
          ? data.latestRevision.value
          : this.latestRevision,
      effectiveRevision: data.effectiveRevision.present
          ? data.effectiveRevision.value
          : this.effectiveRevision,
      syncState: data.syncState.present ? data.syncState.value : this.syncState,
      updatedAtUtc: data.updatedAtUtc.present
          ? data.updatedAtUtc.value
          : this.updatedAtUtc,
    );
  }

  @override
  String toString() {
    return (StringBuffer('LocalLot(')
          ..write('id: $id, ')
          ..write('lotCode: $lotCode, ')
          ..write('mvLicense: $mvLicense, ')
          ..write('netWeightT: $netWeightT, ')
          ..write('sealUid: $sealUid, ')
          ..write('currHash: $currHash, ')
          ..write('latestRevision: $latestRevision, ')
          ..write('effectiveRevision: $effectiveRevision, ')
          ..write('syncState: $syncState, ')
          ..write('updatedAtUtc: $updatedAtUtc')
          ..write(')'))
        .toString();
  }

  @override
  int get hashCode => Object.hash(
    id,
    lotCode,
    mvLicense,
    netWeightT,
    sealUid,
    currHash,
    latestRevision,
    effectiveRevision,
    syncState,
    updatedAtUtc,
  );
  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      (other is LocalLot &&
          other.id == this.id &&
          other.lotCode == this.lotCode &&
          other.mvLicense == this.mvLicense &&
          other.netWeightT == this.netWeightT &&
          other.sealUid == this.sealUid &&
          other.currHash == this.currHash &&
          other.latestRevision == this.latestRevision &&
          other.effectiveRevision == this.effectiveRevision &&
          other.syncState == this.syncState &&
          other.updatedAtUtc == this.updatedAtUtc);
}

class LocalLotsCompanion extends UpdateCompanion<LocalLot> {
  final Value<String> id;
  final Value<String> lotCode;
  final Value<String> mvLicense;
  final Value<String> netWeightT;
  final Value<String?> sealUid;
  final Value<String> currHash;
  final Value<int> latestRevision;
  final Value<int> effectiveRevision;
  final Value<String> syncState;
  final Value<DateTime> updatedAtUtc;
  final Value<int> rowid;
  const LocalLotsCompanion({
    this.id = const Value.absent(),
    this.lotCode = const Value.absent(),
    this.mvLicense = const Value.absent(),
    this.netWeightT = const Value.absent(),
    this.sealUid = const Value.absent(),
    this.currHash = const Value.absent(),
    this.latestRevision = const Value.absent(),
    this.effectiveRevision = const Value.absent(),
    this.syncState = const Value.absent(),
    this.updatedAtUtc = const Value.absent(),
    this.rowid = const Value.absent(),
  });
  LocalLotsCompanion.insert({
    required String id,
    required String lotCode,
    required String mvLicense,
    required String netWeightT,
    this.sealUid = const Value.absent(),
    required String currHash,
    this.latestRevision = const Value.absent(),
    this.effectiveRevision = const Value.absent(),
    this.syncState = const Value.absent(),
    this.updatedAtUtc = const Value.absent(),
    this.rowid = const Value.absent(),
  }) : id = Value(id),
       lotCode = Value(lotCode),
       mvLicense = Value(mvLicense),
       netWeightT = Value(netWeightT),
       currHash = Value(currHash);
  static Insertable<LocalLot> custom({
    Expression<String>? id,
    Expression<String>? lotCode,
    Expression<String>? mvLicense,
    Expression<String>? netWeightT,
    Expression<String>? sealUid,
    Expression<String>? currHash,
    Expression<int>? latestRevision,
    Expression<int>? effectiveRevision,
    Expression<String>? syncState,
    Expression<DateTime>? updatedAtUtc,
    Expression<int>? rowid,
  }) {
    return RawValuesInsertable({
      if (id != null) 'id': id,
      if (lotCode != null) 'lot_code': lotCode,
      if (mvLicense != null) 'mv_license': mvLicense,
      if (netWeightT != null) 'net_weight_t': netWeightT,
      if (sealUid != null) 'seal_uid': sealUid,
      if (currHash != null) 'curr_hash': currHash,
      if (latestRevision != null) 'latest_revision': latestRevision,
      if (effectiveRevision != null) 'effective_revision': effectiveRevision,
      if (syncState != null) 'sync_state': syncState,
      if (updatedAtUtc != null) 'updated_at_utc': updatedAtUtc,
      if (rowid != null) 'rowid': rowid,
    });
  }

  LocalLotsCompanion copyWith({
    Value<String>? id,
    Value<String>? lotCode,
    Value<String>? mvLicense,
    Value<String>? netWeightT,
    Value<String?>? sealUid,
    Value<String>? currHash,
    Value<int>? latestRevision,
    Value<int>? effectiveRevision,
    Value<String>? syncState,
    Value<DateTime>? updatedAtUtc,
    Value<int>? rowid,
  }) {
    return LocalLotsCompanion(
      id: id ?? this.id,
      lotCode: lotCode ?? this.lotCode,
      mvLicense: mvLicense ?? this.mvLicense,
      netWeightT: netWeightT ?? this.netWeightT,
      sealUid: sealUid ?? this.sealUid,
      currHash: currHash ?? this.currHash,
      latestRevision: latestRevision ?? this.latestRevision,
      effectiveRevision: effectiveRevision ?? this.effectiveRevision,
      syncState: syncState ?? this.syncState,
      updatedAtUtc: updatedAtUtc ?? this.updatedAtUtc,
      rowid: rowid ?? this.rowid,
    );
  }

  @override
  Map<String, Expression> toColumns(bool nullToAbsent) {
    final map = <String, Expression>{};
    if (id.present) {
      map['id'] = Variable<String>(id.value);
    }
    if (lotCode.present) {
      map['lot_code'] = Variable<String>(lotCode.value);
    }
    if (mvLicense.present) {
      map['mv_license'] = Variable<String>(mvLicense.value);
    }
    if (netWeightT.present) {
      map['net_weight_t'] = Variable<String>(netWeightT.value);
    }
    if (sealUid.present) {
      map['seal_uid'] = Variable<String>(sealUid.value);
    }
    if (currHash.present) {
      map['curr_hash'] = Variable<String>(currHash.value);
    }
    if (latestRevision.present) {
      map['latest_revision'] = Variable<int>(latestRevision.value);
    }
    if (effectiveRevision.present) {
      map['effective_revision'] = Variable<int>(effectiveRevision.value);
    }
    if (syncState.present) {
      map['sync_state'] = Variable<String>(syncState.value);
    }
    if (updatedAtUtc.present) {
      map['updated_at_utc'] = Variable<DateTime>(updatedAtUtc.value);
    }
    if (rowid.present) {
      map['rowid'] = Variable<int>(rowid.value);
    }
    return map;
  }

  @override
  String toString() {
    return (StringBuffer('LocalLotsCompanion(')
          ..write('id: $id, ')
          ..write('lotCode: $lotCode, ')
          ..write('mvLicense: $mvLicense, ')
          ..write('netWeightT: $netWeightT, ')
          ..write('sealUid: $sealUid, ')
          ..write('currHash: $currHash, ')
          ..write('latestRevision: $latestRevision, ')
          ..write('effectiveRevision: $effectiveRevision, ')
          ..write('syncState: $syncState, ')
          ..write('updatedAtUtc: $updatedAtUtc, ')
          ..write('rowid: $rowid')
          ..write(')'))
        .toString();
  }
}

class $SyncOutboxTable extends SyncOutbox
    with TableInfo<$SyncOutboxTable, SyncOutboxData> {
  @override
  final GeneratedDatabase attachedDatabase;
  final String? _alias;
  $SyncOutboxTable(this.attachedDatabase, [this._alias]);
  static const VerificationMeta _idempotencyKeyMeta = const VerificationMeta(
    'idempotencyKey',
  );
  @override
  late final GeneratedColumn<String> idempotencyKey = GeneratedColumn<String>(
    'idempotency_key',
    aliasedName,
    false,
    type: DriftSqlType.string,
    requiredDuringInsert: true,
  );
  static const VerificationMeta _lotIdMeta = const VerificationMeta('lotId');
  @override
  late final GeneratedColumn<String> lotId = GeneratedColumn<String>(
    'lot_id',
    aliasedName,
    false,
    type: DriftSqlType.string,
    requiredDuringInsert: true,
  );
  static const VerificationMeta _parentHashMeta = const VerificationMeta(
    'parentHash',
  );
  @override
  late final GeneratedColumn<String> parentHash = GeneratedColumn<String>(
    'parent_hash',
    aliasedName,
    false,
    additionalChecks: GeneratedColumn.checkTextLength(
      minTextLength: 64,
      maxTextLength: 64,
    ),
    type: DriftSqlType.string,
    requiredDuringInsert: true,
  );
  static const VerificationMeta _canonicalJsonMeta = const VerificationMeta(
    'canonicalJson',
  );
  @override
  late final GeneratedColumn<String> canonicalJson = GeneratedColumn<String>(
    'canonical_json',
    aliasedName,
    false,
    type: DriftSqlType.string,
    requiredDuringInsert: true,
  );
  static const VerificationMeta _ed25519SigMeta = const VerificationMeta(
    'ed25519Sig',
  );
  @override
  late final GeneratedColumn<String> ed25519Sig = GeneratedColumn<String>(
    'ed25519_sig',
    aliasedName,
    false,
    type: DriftSqlType.string,
    requiredDuringInsert: true,
  );
  static const VerificationMeta _retryCountMeta = const VerificationMeta(
    'retryCount',
  );
  @override
  late final GeneratedColumn<int> retryCount = GeneratedColumn<int>(
    'retry_count',
    aliasedName,
    false,
    type: DriftSqlType.int,
    requiredDuringInsert: false,
    defaultValue: const Constant(0),
  );
  static const VerificationMeta _lastErrorMeta = const VerificationMeta(
    'lastError',
  );
  @override
  late final GeneratedColumn<String> lastError = GeneratedColumn<String>(
    'last_error',
    aliasedName,
    true,
    type: DriftSqlType.string,
    requiredDuringInsert: false,
  );
  static const VerificationMeta _createdAtUtcMeta = const VerificationMeta(
    'createdAtUtc',
  );
  @override
  late final GeneratedColumn<DateTime> createdAtUtc = GeneratedColumn<DateTime>(
    'created_at_utc',
    aliasedName,
    false,
    type: DriftSqlType.dateTime,
    requiredDuringInsert: false,
    defaultValue: currentDateAndTime,
  );
  @override
  List<GeneratedColumn> get $columns => [
    idempotencyKey,
    lotId,
    parentHash,
    canonicalJson,
    ed25519Sig,
    retryCount,
    lastError,
    createdAtUtc,
  ];
  @override
  String get aliasedName => _alias ?? actualTableName;
  @override
  String get actualTableName => $name;
  static const String $name = 'sync_outbox';
  @override
  VerificationContext validateIntegrity(
    Insertable<SyncOutboxData> instance, {
    bool isInserting = false,
  }) {
    final context = VerificationContext();
    final data = instance.toColumns(true);
    if (data.containsKey('idempotency_key')) {
      context.handle(
        _idempotencyKeyMeta,
        idempotencyKey.isAcceptableOrUnknown(
          data['idempotency_key']!,
          _idempotencyKeyMeta,
        ),
      );
    } else if (isInserting) {
      context.missing(_idempotencyKeyMeta);
    }
    if (data.containsKey('lot_id')) {
      context.handle(
        _lotIdMeta,
        lotId.isAcceptableOrUnknown(data['lot_id']!, _lotIdMeta),
      );
    } else if (isInserting) {
      context.missing(_lotIdMeta);
    }
    if (data.containsKey('parent_hash')) {
      context.handle(
        _parentHashMeta,
        parentHash.isAcceptableOrUnknown(data['parent_hash']!, _parentHashMeta),
      );
    } else if (isInserting) {
      context.missing(_parentHashMeta);
    }
    if (data.containsKey('canonical_json')) {
      context.handle(
        _canonicalJsonMeta,
        canonicalJson.isAcceptableOrUnknown(
          data['canonical_json']!,
          _canonicalJsonMeta,
        ),
      );
    } else if (isInserting) {
      context.missing(_canonicalJsonMeta);
    }
    if (data.containsKey('ed25519_sig')) {
      context.handle(
        _ed25519SigMeta,
        ed25519Sig.isAcceptableOrUnknown(data['ed25519_sig']!, _ed25519SigMeta),
      );
    } else if (isInserting) {
      context.missing(_ed25519SigMeta);
    }
    if (data.containsKey('retry_count')) {
      context.handle(
        _retryCountMeta,
        retryCount.isAcceptableOrUnknown(data['retry_count']!, _retryCountMeta),
      );
    }
    if (data.containsKey('last_error')) {
      context.handle(
        _lastErrorMeta,
        lastError.isAcceptableOrUnknown(data['last_error']!, _lastErrorMeta),
      );
    }
    if (data.containsKey('created_at_utc')) {
      context.handle(
        _createdAtUtcMeta,
        createdAtUtc.isAcceptableOrUnknown(
          data['created_at_utc']!,
          _createdAtUtcMeta,
        ),
      );
    }
    return context;
  }

  @override
  Set<GeneratedColumn> get $primaryKey => {idempotencyKey};
  @override
  SyncOutboxData map(Map<String, dynamic> data, {String? tablePrefix}) {
    final effectivePrefix = tablePrefix != null ? '$tablePrefix.' : '';
    return SyncOutboxData(
      idempotencyKey: attachedDatabase.typeMapping.read(
        DriftSqlType.string,
        data['${effectivePrefix}idempotency_key'],
      )!,
      lotId: attachedDatabase.typeMapping.read(
        DriftSqlType.string,
        data['${effectivePrefix}lot_id'],
      )!,
      parentHash: attachedDatabase.typeMapping.read(
        DriftSqlType.string,
        data['${effectivePrefix}parent_hash'],
      )!,
      canonicalJson: attachedDatabase.typeMapping.read(
        DriftSqlType.string,
        data['${effectivePrefix}canonical_json'],
      )!,
      ed25519Sig: attachedDatabase.typeMapping.read(
        DriftSqlType.string,
        data['${effectivePrefix}ed25519_sig'],
      )!,
      retryCount: attachedDatabase.typeMapping.read(
        DriftSqlType.int,
        data['${effectivePrefix}retry_count'],
      )!,
      lastError: attachedDatabase.typeMapping.read(
        DriftSqlType.string,
        data['${effectivePrefix}last_error'],
      ),
      createdAtUtc: attachedDatabase.typeMapping.read(
        DriftSqlType.dateTime,
        data['${effectivePrefix}created_at_utc'],
      )!,
    );
  }

  @override
  $SyncOutboxTable createAlias(String alias) {
    return $SyncOutboxTable(attachedDatabase, alias);
  }
}

class SyncOutboxData extends DataClass implements Insertable<SyncOutboxData> {
  final String idempotencyKey;
  final String lotId;
  final String parentHash;
  final String canonicalJson;
  final String ed25519Sig;
  final int retryCount;
  final String? lastError;
  final DateTime createdAtUtc;
  const SyncOutboxData({
    required this.idempotencyKey,
    required this.lotId,
    required this.parentHash,
    required this.canonicalJson,
    required this.ed25519Sig,
    required this.retryCount,
    this.lastError,
    required this.createdAtUtc,
  });
  @override
  Map<String, Expression> toColumns(bool nullToAbsent) {
    final map = <String, Expression>{};
    map['idempotency_key'] = Variable<String>(idempotencyKey);
    map['lot_id'] = Variable<String>(lotId);
    map['parent_hash'] = Variable<String>(parentHash);
    map['canonical_json'] = Variable<String>(canonicalJson);
    map['ed25519_sig'] = Variable<String>(ed25519Sig);
    map['retry_count'] = Variable<int>(retryCount);
    if (!nullToAbsent || lastError != null) {
      map['last_error'] = Variable<String>(lastError);
    }
    map['created_at_utc'] = Variable<DateTime>(createdAtUtc);
    return map;
  }

  SyncOutboxCompanion toCompanion(bool nullToAbsent) {
    return SyncOutboxCompanion(
      idempotencyKey: Value(idempotencyKey),
      lotId: Value(lotId),
      parentHash: Value(parentHash),
      canonicalJson: Value(canonicalJson),
      ed25519Sig: Value(ed25519Sig),
      retryCount: Value(retryCount),
      lastError: lastError == null && nullToAbsent
          ? const Value.absent()
          : Value(lastError),
      createdAtUtc: Value(createdAtUtc),
    );
  }

  factory SyncOutboxData.fromJson(
    Map<String, dynamic> json, {
    ValueSerializer? serializer,
  }) {
    serializer ??= driftRuntimeOptions.defaultSerializer;
    return SyncOutboxData(
      idempotencyKey: serializer.fromJson<String>(json['idempotencyKey']),
      lotId: serializer.fromJson<String>(json['lotId']),
      parentHash: serializer.fromJson<String>(json['parentHash']),
      canonicalJson: serializer.fromJson<String>(json['canonicalJson']),
      ed25519Sig: serializer.fromJson<String>(json['ed25519Sig']),
      retryCount: serializer.fromJson<int>(json['retryCount']),
      lastError: serializer.fromJson<String?>(json['lastError']),
      createdAtUtc: serializer.fromJson<DateTime>(json['createdAtUtc']),
    );
  }
  @override
  Map<String, dynamic> toJson({ValueSerializer? serializer}) {
    serializer ??= driftRuntimeOptions.defaultSerializer;
    return <String, dynamic>{
      'idempotencyKey': serializer.toJson<String>(idempotencyKey),
      'lotId': serializer.toJson<String>(lotId),
      'parentHash': serializer.toJson<String>(parentHash),
      'canonicalJson': serializer.toJson<String>(canonicalJson),
      'ed25519Sig': serializer.toJson<String>(ed25519Sig),
      'retryCount': serializer.toJson<int>(retryCount),
      'lastError': serializer.toJson<String?>(lastError),
      'createdAtUtc': serializer.toJson<DateTime>(createdAtUtc),
    };
  }

  SyncOutboxData copyWith({
    String? idempotencyKey,
    String? lotId,
    String? parentHash,
    String? canonicalJson,
    String? ed25519Sig,
    int? retryCount,
    Value<String?> lastError = const Value.absent(),
    DateTime? createdAtUtc,
  }) => SyncOutboxData(
    idempotencyKey: idempotencyKey ?? this.idempotencyKey,
    lotId: lotId ?? this.lotId,
    parentHash: parentHash ?? this.parentHash,
    canonicalJson: canonicalJson ?? this.canonicalJson,
    ed25519Sig: ed25519Sig ?? this.ed25519Sig,
    retryCount: retryCount ?? this.retryCount,
    lastError: lastError.present ? lastError.value : this.lastError,
    createdAtUtc: createdAtUtc ?? this.createdAtUtc,
  );
  SyncOutboxData copyWithCompanion(SyncOutboxCompanion data) {
    return SyncOutboxData(
      idempotencyKey: data.idempotencyKey.present
          ? data.idempotencyKey.value
          : this.idempotencyKey,
      lotId: data.lotId.present ? data.lotId.value : this.lotId,
      parentHash: data.parentHash.present
          ? data.parentHash.value
          : this.parentHash,
      canonicalJson: data.canonicalJson.present
          ? data.canonicalJson.value
          : this.canonicalJson,
      ed25519Sig: data.ed25519Sig.present
          ? data.ed25519Sig.value
          : this.ed25519Sig,
      retryCount: data.retryCount.present
          ? data.retryCount.value
          : this.retryCount,
      lastError: data.lastError.present ? data.lastError.value : this.lastError,
      createdAtUtc: data.createdAtUtc.present
          ? data.createdAtUtc.value
          : this.createdAtUtc,
    );
  }

  @override
  String toString() {
    return (StringBuffer('SyncOutboxData(')
          ..write('idempotencyKey: $idempotencyKey, ')
          ..write('lotId: $lotId, ')
          ..write('parentHash: $parentHash, ')
          ..write('canonicalJson: $canonicalJson, ')
          ..write('ed25519Sig: $ed25519Sig, ')
          ..write('retryCount: $retryCount, ')
          ..write('lastError: $lastError, ')
          ..write('createdAtUtc: $createdAtUtc')
          ..write(')'))
        .toString();
  }

  @override
  int get hashCode => Object.hash(
    idempotencyKey,
    lotId,
    parentHash,
    canonicalJson,
    ed25519Sig,
    retryCount,
    lastError,
    createdAtUtc,
  );
  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      (other is SyncOutboxData &&
          other.idempotencyKey == this.idempotencyKey &&
          other.lotId == this.lotId &&
          other.parentHash == this.parentHash &&
          other.canonicalJson == this.canonicalJson &&
          other.ed25519Sig == this.ed25519Sig &&
          other.retryCount == this.retryCount &&
          other.lastError == this.lastError &&
          other.createdAtUtc == this.createdAtUtc);
}

class SyncOutboxCompanion extends UpdateCompanion<SyncOutboxData> {
  final Value<String> idempotencyKey;
  final Value<String> lotId;
  final Value<String> parentHash;
  final Value<String> canonicalJson;
  final Value<String> ed25519Sig;
  final Value<int> retryCount;
  final Value<String?> lastError;
  final Value<DateTime> createdAtUtc;
  final Value<int> rowid;
  const SyncOutboxCompanion({
    this.idempotencyKey = const Value.absent(),
    this.lotId = const Value.absent(),
    this.parentHash = const Value.absent(),
    this.canonicalJson = const Value.absent(),
    this.ed25519Sig = const Value.absent(),
    this.retryCount = const Value.absent(),
    this.lastError = const Value.absent(),
    this.createdAtUtc = const Value.absent(),
    this.rowid = const Value.absent(),
  });
  SyncOutboxCompanion.insert({
    required String idempotencyKey,
    required String lotId,
    required String parentHash,
    required String canonicalJson,
    required String ed25519Sig,
    this.retryCount = const Value.absent(),
    this.lastError = const Value.absent(),
    this.createdAtUtc = const Value.absent(),
    this.rowid = const Value.absent(),
  }) : idempotencyKey = Value(idempotencyKey),
       lotId = Value(lotId),
       parentHash = Value(parentHash),
       canonicalJson = Value(canonicalJson),
       ed25519Sig = Value(ed25519Sig);
  static Insertable<SyncOutboxData> custom({
    Expression<String>? idempotencyKey,
    Expression<String>? lotId,
    Expression<String>? parentHash,
    Expression<String>? canonicalJson,
    Expression<String>? ed25519Sig,
    Expression<int>? retryCount,
    Expression<String>? lastError,
    Expression<DateTime>? createdAtUtc,
    Expression<int>? rowid,
  }) {
    return RawValuesInsertable({
      if (idempotencyKey != null) 'idempotency_key': idempotencyKey,
      if (lotId != null) 'lot_id': lotId,
      if (parentHash != null) 'parent_hash': parentHash,
      if (canonicalJson != null) 'canonical_json': canonicalJson,
      if (ed25519Sig != null) 'ed25519_sig': ed25519Sig,
      if (retryCount != null) 'retry_count': retryCount,
      if (lastError != null) 'last_error': lastError,
      if (createdAtUtc != null) 'created_at_utc': createdAtUtc,
      if (rowid != null) 'rowid': rowid,
    });
  }

  SyncOutboxCompanion copyWith({
    Value<String>? idempotencyKey,
    Value<String>? lotId,
    Value<String>? parentHash,
    Value<String>? canonicalJson,
    Value<String>? ed25519Sig,
    Value<int>? retryCount,
    Value<String?>? lastError,
    Value<DateTime>? createdAtUtc,
    Value<int>? rowid,
  }) {
    return SyncOutboxCompanion(
      idempotencyKey: idempotencyKey ?? this.idempotencyKey,
      lotId: lotId ?? this.lotId,
      parentHash: parentHash ?? this.parentHash,
      canonicalJson: canonicalJson ?? this.canonicalJson,
      ed25519Sig: ed25519Sig ?? this.ed25519Sig,
      retryCount: retryCount ?? this.retryCount,
      lastError: lastError ?? this.lastError,
      createdAtUtc: createdAtUtc ?? this.createdAtUtc,
      rowid: rowid ?? this.rowid,
    );
  }

  @override
  Map<String, Expression> toColumns(bool nullToAbsent) {
    final map = <String, Expression>{};
    if (idempotencyKey.present) {
      map['idempotency_key'] = Variable<String>(idempotencyKey.value);
    }
    if (lotId.present) {
      map['lot_id'] = Variable<String>(lotId.value);
    }
    if (parentHash.present) {
      map['parent_hash'] = Variable<String>(parentHash.value);
    }
    if (canonicalJson.present) {
      map['canonical_json'] = Variable<String>(canonicalJson.value);
    }
    if (ed25519Sig.present) {
      map['ed25519_sig'] = Variable<String>(ed25519Sig.value);
    }
    if (retryCount.present) {
      map['retry_count'] = Variable<int>(retryCount.value);
    }
    if (lastError.present) {
      map['last_error'] = Variable<String>(lastError.value);
    }
    if (createdAtUtc.present) {
      map['created_at_utc'] = Variable<DateTime>(createdAtUtc.value);
    }
    if (rowid.present) {
      map['rowid'] = Variable<int>(rowid.value);
    }
    return map;
  }

  @override
  String toString() {
    return (StringBuffer('SyncOutboxCompanion(')
          ..write('idempotencyKey: $idempotencyKey, ')
          ..write('lotId: $lotId, ')
          ..write('parentHash: $parentHash, ')
          ..write('canonicalJson: $canonicalJson, ')
          ..write('ed25519Sig: $ed25519Sig, ')
          ..write('retryCount: $retryCount, ')
          ..write('lastError: $lastError, ')
          ..write('createdAtUtc: $createdAtUtc, ')
          ..write('rowid: $rowid')
          ..write(')'))
        .toString();
  }
}

class $GpsCheckpointsTable extends GpsCheckpoints
    with TableInfo<$GpsCheckpointsTable, GpsCheckpoint> {
  @override
  final GeneratedDatabase attachedDatabase;
  final String? _alias;
  $GpsCheckpointsTable(this.attachedDatabase, [this._alias]);
  static const VerificationMeta _idMeta = const VerificationMeta('id');
  @override
  late final GeneratedColumn<String> id = GeneratedColumn<String>(
    'id',
    aliasedName,
    false,
    type: DriftSqlType.string,
    requiredDuringInsert: true,
  );
  static const VerificationMeta _userIdMeta = const VerificationMeta('userId');
  @override
  late final GeneratedColumn<String> userId = GeneratedColumn<String>(
    'user_id',
    aliasedName,
    true,
    type: DriftSqlType.string,
    requiredDuringInsert: false,
  );
  static const VerificationMeta _deviceIdMeta = const VerificationMeta(
    'deviceId',
  );
  @override
  late final GeneratedColumn<String> deviceId = GeneratedColumn<String>(
    'device_id',
    aliasedName,
    true,
    type: DriftSqlType.string,
    requiredDuringInsert: false,
  );
  static const VerificationMeta _lotIdMeta = const VerificationMeta('lotId');
  @override
  late final GeneratedColumn<String> lotId = GeneratedColumn<String>(
    'lot_id',
    aliasedName,
    false,
    type: DriftSqlType.string,
    requiredDuringInsert: true,
  );
  static const VerificationMeta _latMeta = const VerificationMeta('lat');
  @override
  late final GeneratedColumn<double> lat = GeneratedColumn<double>(
    'lat',
    aliasedName,
    false,
    type: DriftSqlType.double,
    requiredDuringInsert: true,
  );
  static const VerificationMeta _lonMeta = const VerificationMeta('lon');
  @override
  late final GeneratedColumn<double> lon = GeneratedColumn<double>(
    'lon',
    aliasedName,
    false,
    type: DriftSqlType.double,
    requiredDuringInsert: true,
  );
  static const VerificationMeta _accuracyMMeta = const VerificationMeta(
    'accuracyM',
  );
  @override
  late final GeneratedColumn<double> accuracyM = GeneratedColumn<double>(
    'accuracy_m',
    aliasedName,
    false,
    type: DriftSqlType.double,
    requiredDuringInsert: true,
  );
  static const VerificationMeta _recordedAtUtcMeta = const VerificationMeta(
    'recordedAtUtc',
  );
  @override
  late final GeneratedColumn<DateTime> recordedAtUtc =
      GeneratedColumn<DateTime>(
        'recorded_at_utc',
        aliasedName,
        false,
        type: DriftSqlType.dateTime,
        requiredDuringInsert: true,
      );
  static const VerificationMeta _deviceSigMeta = const VerificationMeta(
    'deviceSig',
  );
  @override
  late final GeneratedColumn<String> deviceSig = GeneratedColumn<String>(
    'device_sig',
    aliasedName,
    false,
    type: DriftSqlType.string,
    requiredDuringInsert: true,
  );
  static const VerificationMeta _syncStateMeta = const VerificationMeta(
    'syncState',
  );
  @override
  late final GeneratedColumn<String> syncState = GeneratedColumn<String>(
    'sync_state',
    aliasedName,
    false,
    type: DriftSqlType.string,
    requiredDuringInsert: false,
    defaultValue: const Constant('QUEUED_LOCAL'),
  );
  @override
  List<GeneratedColumn> get $columns => [
    id,
    userId,
    deviceId,
    lotId,
    lat,
    lon,
    accuracyM,
    recordedAtUtc,
    deviceSig,
    syncState,
  ];
  @override
  String get aliasedName => _alias ?? actualTableName;
  @override
  String get actualTableName => $name;
  static const String $name = 'gps_checkpoints';
  @override
  VerificationContext validateIntegrity(
    Insertable<GpsCheckpoint> instance, {
    bool isInserting = false,
  }) {
    final context = VerificationContext();
    final data = instance.toColumns(true);
    if (data.containsKey('id')) {
      context.handle(_idMeta, id.isAcceptableOrUnknown(data['id']!, _idMeta));
    } else if (isInserting) {
      context.missing(_idMeta);
    }
    if (data.containsKey('user_id')) {
      context.handle(
        _userIdMeta,
        userId.isAcceptableOrUnknown(data['user_id']!, _userIdMeta),
      );
    }
    if (data.containsKey('device_id')) {
      context.handle(
        _deviceIdMeta,
        deviceId.isAcceptableOrUnknown(data['device_id']!, _deviceIdMeta),
      );
    }
    if (data.containsKey('lot_id')) {
      context.handle(
        _lotIdMeta,
        lotId.isAcceptableOrUnknown(data['lot_id']!, _lotIdMeta),
      );
    } else if (isInserting) {
      context.missing(_lotIdMeta);
    }
    if (data.containsKey('lat')) {
      context.handle(
        _latMeta,
        lat.isAcceptableOrUnknown(data['lat']!, _latMeta),
      );
    } else if (isInserting) {
      context.missing(_latMeta);
    }
    if (data.containsKey('lon')) {
      context.handle(
        _lonMeta,
        lon.isAcceptableOrUnknown(data['lon']!, _lonMeta),
      );
    } else if (isInserting) {
      context.missing(_lonMeta);
    }
    if (data.containsKey('accuracy_m')) {
      context.handle(
        _accuracyMMeta,
        accuracyM.isAcceptableOrUnknown(data['accuracy_m']!, _accuracyMMeta),
      );
    } else if (isInserting) {
      context.missing(_accuracyMMeta);
    }
    if (data.containsKey('recorded_at_utc')) {
      context.handle(
        _recordedAtUtcMeta,
        recordedAtUtc.isAcceptableOrUnknown(
          data['recorded_at_utc']!,
          _recordedAtUtcMeta,
        ),
      );
    } else if (isInserting) {
      context.missing(_recordedAtUtcMeta);
    }
    if (data.containsKey('device_sig')) {
      context.handle(
        _deviceSigMeta,
        deviceSig.isAcceptableOrUnknown(data['device_sig']!, _deviceSigMeta),
      );
    } else if (isInserting) {
      context.missing(_deviceSigMeta);
    }
    if (data.containsKey('sync_state')) {
      context.handle(
        _syncStateMeta,
        syncState.isAcceptableOrUnknown(data['sync_state']!, _syncStateMeta),
      );
    }
    return context;
  }

  @override
  Set<GeneratedColumn> get $primaryKey => {id};
  @override
  GpsCheckpoint map(Map<String, dynamic> data, {String? tablePrefix}) {
    final effectivePrefix = tablePrefix != null ? '$tablePrefix.' : '';
    return GpsCheckpoint(
      id: attachedDatabase.typeMapping.read(
        DriftSqlType.string,
        data['${effectivePrefix}id'],
      )!,
      userId: attachedDatabase.typeMapping.read(
        DriftSqlType.string,
        data['${effectivePrefix}user_id'],
      ),
      deviceId: attachedDatabase.typeMapping.read(
        DriftSqlType.string,
        data['${effectivePrefix}device_id'],
      ),
      lotId: attachedDatabase.typeMapping.read(
        DriftSqlType.string,
        data['${effectivePrefix}lot_id'],
      )!,
      lat: attachedDatabase.typeMapping.read(
        DriftSqlType.double,
        data['${effectivePrefix}lat'],
      )!,
      lon: attachedDatabase.typeMapping.read(
        DriftSqlType.double,
        data['${effectivePrefix}lon'],
      )!,
      accuracyM: attachedDatabase.typeMapping.read(
        DriftSqlType.double,
        data['${effectivePrefix}accuracy_m'],
      )!,
      recordedAtUtc: attachedDatabase.typeMapping.read(
        DriftSqlType.dateTime,
        data['${effectivePrefix}recorded_at_utc'],
      )!,
      deviceSig: attachedDatabase.typeMapping.read(
        DriftSqlType.string,
        data['${effectivePrefix}device_sig'],
      )!,
      syncState: attachedDatabase.typeMapping.read(
        DriftSqlType.string,
        data['${effectivePrefix}sync_state'],
      )!,
    );
  }

  @override
  $GpsCheckpointsTable createAlias(String alias) {
    return $GpsCheckpointsTable(attachedDatabase, alias);
  }
}

class GpsCheckpoint extends DataClass implements Insertable<GpsCheckpoint> {
  final String id;
  final String? userId;
  final String? deviceId;
  final String lotId;
  final double lat;
  final double lon;
  final double accuracyM;
  final DateTime recordedAtUtc;
  final String deviceSig;
  final String syncState;
  const GpsCheckpoint({
    required this.id,
    this.userId,
    this.deviceId,
    required this.lotId,
    required this.lat,
    required this.lon,
    required this.accuracyM,
    required this.recordedAtUtc,
    required this.deviceSig,
    required this.syncState,
  });
  @override
  Map<String, Expression> toColumns(bool nullToAbsent) {
    final map = <String, Expression>{};
    map['id'] = Variable<String>(id);
    if (!nullToAbsent || userId != null) {
      map['user_id'] = Variable<String>(userId);
    }
    if (!nullToAbsent || deviceId != null) {
      map['device_id'] = Variable<String>(deviceId);
    }
    map['lot_id'] = Variable<String>(lotId);
    map['lat'] = Variable<double>(lat);
    map['lon'] = Variable<double>(lon);
    map['accuracy_m'] = Variable<double>(accuracyM);
    map['recorded_at_utc'] = Variable<DateTime>(recordedAtUtc);
    map['device_sig'] = Variable<String>(deviceSig);
    map['sync_state'] = Variable<String>(syncState);
    return map;
  }

  GpsCheckpointsCompanion toCompanion(bool nullToAbsent) {
    return GpsCheckpointsCompanion(
      id: Value(id),
      userId: userId == null && nullToAbsent
          ? const Value.absent()
          : Value(userId),
      deviceId: deviceId == null && nullToAbsent
          ? const Value.absent()
          : Value(deviceId),
      lotId: Value(lotId),
      lat: Value(lat),
      lon: Value(lon),
      accuracyM: Value(accuracyM),
      recordedAtUtc: Value(recordedAtUtc),
      deviceSig: Value(deviceSig),
      syncState: Value(syncState),
    );
  }

  factory GpsCheckpoint.fromJson(
    Map<String, dynamic> json, {
    ValueSerializer? serializer,
  }) {
    serializer ??= driftRuntimeOptions.defaultSerializer;
    return GpsCheckpoint(
      id: serializer.fromJson<String>(json['id']),
      userId: serializer.fromJson<String?>(json['userId']),
      deviceId: serializer.fromJson<String?>(json['deviceId']),
      lotId: serializer.fromJson<String>(json['lotId']),
      lat: serializer.fromJson<double>(json['lat']),
      lon: serializer.fromJson<double>(json['lon']),
      accuracyM: serializer.fromJson<double>(json['accuracyM']),
      recordedAtUtc: serializer.fromJson<DateTime>(json['recordedAtUtc']),
      deviceSig: serializer.fromJson<String>(json['deviceSig']),
      syncState: serializer.fromJson<String>(json['syncState']),
    );
  }
  @override
  Map<String, dynamic> toJson({ValueSerializer? serializer}) {
    serializer ??= driftRuntimeOptions.defaultSerializer;
    return <String, dynamic>{
      'id': serializer.toJson<String>(id),
      'userId': serializer.toJson<String?>(userId),
      'deviceId': serializer.toJson<String?>(deviceId),
      'lotId': serializer.toJson<String>(lotId),
      'lat': serializer.toJson<double>(lat),
      'lon': serializer.toJson<double>(lon),
      'accuracyM': serializer.toJson<double>(accuracyM),
      'recordedAtUtc': serializer.toJson<DateTime>(recordedAtUtc),
      'deviceSig': serializer.toJson<String>(deviceSig),
      'syncState': serializer.toJson<String>(syncState),
    };
  }

  GpsCheckpoint copyWith({
    String? id,
    Value<String?> userId = const Value.absent(),
    Value<String?> deviceId = const Value.absent(),
    String? lotId,
    double? lat,
    double? lon,
    double? accuracyM,
    DateTime? recordedAtUtc,
    String? deviceSig,
    String? syncState,
  }) => GpsCheckpoint(
    id: id ?? this.id,
    userId: userId.present ? userId.value : this.userId,
    deviceId: deviceId.present ? deviceId.value : this.deviceId,
    lotId: lotId ?? this.lotId,
    lat: lat ?? this.lat,
    lon: lon ?? this.lon,
    accuracyM: accuracyM ?? this.accuracyM,
    recordedAtUtc: recordedAtUtc ?? this.recordedAtUtc,
    deviceSig: deviceSig ?? this.deviceSig,
    syncState: syncState ?? this.syncState,
  );
  GpsCheckpoint copyWithCompanion(GpsCheckpointsCompanion data) {
    return GpsCheckpoint(
      id: data.id.present ? data.id.value : this.id,
      userId: data.userId.present ? data.userId.value : this.userId,
      deviceId: data.deviceId.present ? data.deviceId.value : this.deviceId,
      lotId: data.lotId.present ? data.lotId.value : this.lotId,
      lat: data.lat.present ? data.lat.value : this.lat,
      lon: data.lon.present ? data.lon.value : this.lon,
      accuracyM: data.accuracyM.present ? data.accuracyM.value : this.accuracyM,
      recordedAtUtc: data.recordedAtUtc.present
          ? data.recordedAtUtc.value
          : this.recordedAtUtc,
      deviceSig: data.deviceSig.present ? data.deviceSig.value : this.deviceSig,
      syncState: data.syncState.present ? data.syncState.value : this.syncState,
    );
  }

  @override
  String toString() {
    return (StringBuffer('GpsCheckpoint(')
          ..write('id: $id, ')
          ..write('userId: $userId, ')
          ..write('deviceId: $deviceId, ')
          ..write('lotId: $lotId, ')
          ..write('lat: $lat, ')
          ..write('lon: $lon, ')
          ..write('accuracyM: $accuracyM, ')
          ..write('recordedAtUtc: $recordedAtUtc, ')
          ..write('deviceSig: $deviceSig, ')
          ..write('syncState: $syncState')
          ..write(')'))
        .toString();
  }

  @override
  int get hashCode => Object.hash(
    id,
    userId,
    deviceId,
    lotId,
    lat,
    lon,
    accuracyM,
    recordedAtUtc,
    deviceSig,
    syncState,
  );
  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      (other is GpsCheckpoint &&
          other.id == this.id &&
          other.userId == this.userId &&
          other.deviceId == this.deviceId &&
          other.lotId == this.lotId &&
          other.lat == this.lat &&
          other.lon == this.lon &&
          other.accuracyM == this.accuracyM &&
          other.recordedAtUtc == this.recordedAtUtc &&
          other.deviceSig == this.deviceSig &&
          other.syncState == this.syncState);
}

class GpsCheckpointsCompanion extends UpdateCompanion<GpsCheckpoint> {
  final Value<String> id;
  final Value<String?> userId;
  final Value<String?> deviceId;
  final Value<String> lotId;
  final Value<double> lat;
  final Value<double> lon;
  final Value<double> accuracyM;
  final Value<DateTime> recordedAtUtc;
  final Value<String> deviceSig;
  final Value<String> syncState;
  final Value<int> rowid;
  const GpsCheckpointsCompanion({
    this.id = const Value.absent(),
    this.userId = const Value.absent(),
    this.deviceId = const Value.absent(),
    this.lotId = const Value.absent(),
    this.lat = const Value.absent(),
    this.lon = const Value.absent(),
    this.accuracyM = const Value.absent(),
    this.recordedAtUtc = const Value.absent(),
    this.deviceSig = const Value.absent(),
    this.syncState = const Value.absent(),
    this.rowid = const Value.absent(),
  });
  GpsCheckpointsCompanion.insert({
    required String id,
    this.userId = const Value.absent(),
    this.deviceId = const Value.absent(),
    required String lotId,
    required double lat,
    required double lon,
    required double accuracyM,
    required DateTime recordedAtUtc,
    required String deviceSig,
    this.syncState = const Value.absent(),
    this.rowid = const Value.absent(),
  }) : id = Value(id),
       lotId = Value(lotId),
       lat = Value(lat),
       lon = Value(lon),
       accuracyM = Value(accuracyM),
       recordedAtUtc = Value(recordedAtUtc),
       deviceSig = Value(deviceSig);
  static Insertable<GpsCheckpoint> custom({
    Expression<String>? id,
    Expression<String>? userId,
    Expression<String>? deviceId,
    Expression<String>? lotId,
    Expression<double>? lat,
    Expression<double>? lon,
    Expression<double>? accuracyM,
    Expression<DateTime>? recordedAtUtc,
    Expression<String>? deviceSig,
    Expression<String>? syncState,
    Expression<int>? rowid,
  }) {
    return RawValuesInsertable({
      if (id != null) 'id': id,
      if (userId != null) 'user_id': userId,
      if (deviceId != null) 'device_id': deviceId,
      if (lotId != null) 'lot_id': lotId,
      if (lat != null) 'lat': lat,
      if (lon != null) 'lon': lon,
      if (accuracyM != null) 'accuracy_m': accuracyM,
      if (recordedAtUtc != null) 'recorded_at_utc': recordedAtUtc,
      if (deviceSig != null) 'device_sig': deviceSig,
      if (syncState != null) 'sync_state': syncState,
      if (rowid != null) 'rowid': rowid,
    });
  }

  GpsCheckpointsCompanion copyWith({
    Value<String>? id,
    Value<String?>? userId,
    Value<String?>? deviceId,
    Value<String>? lotId,
    Value<double>? lat,
    Value<double>? lon,
    Value<double>? accuracyM,
    Value<DateTime>? recordedAtUtc,
    Value<String>? deviceSig,
    Value<String>? syncState,
    Value<int>? rowid,
  }) {
    return GpsCheckpointsCompanion(
      id: id ?? this.id,
      userId: userId ?? this.userId,
      deviceId: deviceId ?? this.deviceId,
      lotId: lotId ?? this.lotId,
      lat: lat ?? this.lat,
      lon: lon ?? this.lon,
      accuracyM: accuracyM ?? this.accuracyM,
      recordedAtUtc: recordedAtUtc ?? this.recordedAtUtc,
      deviceSig: deviceSig ?? this.deviceSig,
      syncState: syncState ?? this.syncState,
      rowid: rowid ?? this.rowid,
    );
  }

  @override
  Map<String, Expression> toColumns(bool nullToAbsent) {
    final map = <String, Expression>{};
    if (id.present) {
      map['id'] = Variable<String>(id.value);
    }
    if (userId.present) {
      map['user_id'] = Variable<String>(userId.value);
    }
    if (deviceId.present) {
      map['device_id'] = Variable<String>(deviceId.value);
    }
    if (lotId.present) {
      map['lot_id'] = Variable<String>(lotId.value);
    }
    if (lat.present) {
      map['lat'] = Variable<double>(lat.value);
    }
    if (lon.present) {
      map['lon'] = Variable<double>(lon.value);
    }
    if (accuracyM.present) {
      map['accuracy_m'] = Variable<double>(accuracyM.value);
    }
    if (recordedAtUtc.present) {
      map['recorded_at_utc'] = Variable<DateTime>(recordedAtUtc.value);
    }
    if (deviceSig.present) {
      map['device_sig'] = Variable<String>(deviceSig.value);
    }
    if (syncState.present) {
      map['sync_state'] = Variable<String>(syncState.value);
    }
    if (rowid.present) {
      map['rowid'] = Variable<int>(rowid.value);
    }
    return map;
  }

  @override
  String toString() {
    return (StringBuffer('GpsCheckpointsCompanion(')
          ..write('id: $id, ')
          ..write('userId: $userId, ')
          ..write('deviceId: $deviceId, ')
          ..write('lotId: $lotId, ')
          ..write('lat: $lat, ')
          ..write('lon: $lon, ')
          ..write('accuracyM: $accuracyM, ')
          ..write('recordedAtUtc: $recordedAtUtc, ')
          ..write('deviceSig: $deviceSig, ')
          ..write('syncState: $syncState, ')
          ..write('rowid: $rowid')
          ..write(')'))
        .toString();
  }
}

class $CachedPassportsTable extends CachedPassports
    with TableInfo<$CachedPassportsTable, CachedPassport> {
  @override
  final GeneratedDatabase attachedDatabase;
  final String? _alias;
  $CachedPassportsTable(this.attachedDatabase, [this._alias]);
  static const VerificationMeta _lotCodeMeta = const VerificationMeta(
    'lotCode',
  );
  @override
  late final GeneratedColumn<String> lotCode = GeneratedColumn<String>(
    'lot_code',
    aliasedName,
    false,
    type: DriftSqlType.string,
    requiredDuringInsert: true,
  );
  static const VerificationMeta _mvLicenseMeta = const VerificationMeta(
    'mvLicense',
  );
  @override
  late final GeneratedColumn<String> mvLicense = GeneratedColumn<String>(
    'mv_license',
    aliasedName,
    false,
    type: DriftSqlType.string,
    requiredDuringInsert: true,
  );
  static const VerificationMeta _effectiveRevisionMeta = const VerificationMeta(
    'effectiveRevision',
  );
  @override
  late final GeneratedColumn<int> effectiveRevision = GeneratedColumn<int>(
    'effective_revision',
    aliasedName,
    false,
    type: DriftSqlType.int,
    requiredDuringInsert: true,
  );
  static const VerificationMeta _statusMeta = const VerificationMeta('status');
  @override
  late final GeneratedColumn<String> status = GeneratedColumn<String>(
    'status',
    aliasedName,
    false,
    type: DriftSqlType.string,
    requiredDuringInsert: true,
  );
  static const VerificationMeta _revisionSha256Meta = const VerificationMeta(
    'revisionSha256',
  );
  @override
  late final GeneratedColumn<String> revisionSha256 = GeneratedColumn<String>(
    'revision_sha256',
    aliasedName,
    false,
    additionalChecks: GeneratedColumn.checkTextLength(
      minTextLength: 64,
      maxTextLength: 64,
    ),
    type: DriftSqlType.string,
    requiredDuringInsert: true,
  );
  static const VerificationMeta _signerPublicKeyMeta = const VerificationMeta(
    'signerPublicKey',
  );
  @override
  late final GeneratedColumn<String> signerPublicKey = GeneratedColumn<String>(
    'signer_public_key',
    aliasedName,
    false,
    type: DriftSqlType.string,
    requiredDuringInsert: true,
  );
  static const VerificationMeta _keyRegisteredAtUtcMeta =
      const VerificationMeta('keyRegisteredAtUtc');
  @override
  late final GeneratedColumn<DateTime> keyRegisteredAtUtc =
      GeneratedColumn<DateTime>(
        'key_registered_at_utc',
        aliasedName,
        true,
        type: DriftSqlType.dateTime,
        requiredDuringInsert: false,
      );
  static const VerificationMeta _keyRevokedAtUtcMeta = const VerificationMeta(
    'keyRevokedAtUtc',
  );
  @override
  late final GeneratedColumn<DateTime> keyRevokedAtUtc =
      GeneratedColumn<DateTime>(
        'key_revoked_at_utc',
        aliasedName,
        true,
        type: DriftSqlType.dateTime,
        requiredDuringInsert: false,
      );
  static const VerificationMeta _expectedPdfSha256Meta = const VerificationMeta(
    'expectedPdfSha256',
  );
  @override
  late final GeneratedColumn<String> expectedPdfSha256 =
      GeneratedColumn<String>(
        'expected_pdf_sha256',
        aliasedName,
        true,
        type: DriftSqlType.string,
        requiredDuringInsert: false,
      );
  static const VerificationMeta _cachedAtUtcMeta = const VerificationMeta(
    'cachedAtUtc',
  );
  @override
  late final GeneratedColumn<DateTime> cachedAtUtc = GeneratedColumn<DateTime>(
    'cached_at_utc',
    aliasedName,
    false,
    type: DriftSqlType.dateTime,
    requiredDuringInsert: false,
    defaultValue: currentDateAndTime,
  );
  @override
  List<GeneratedColumn> get $columns => [
    lotCode,
    mvLicense,
    effectiveRevision,
    status,
    revisionSha256,
    signerPublicKey,
    keyRegisteredAtUtc,
    keyRevokedAtUtc,
    expectedPdfSha256,
    cachedAtUtc,
  ];
  @override
  String get aliasedName => _alias ?? actualTableName;
  @override
  String get actualTableName => $name;
  static const String $name = 'cached_passports';
  @override
  VerificationContext validateIntegrity(
    Insertable<CachedPassport> instance, {
    bool isInserting = false,
  }) {
    final context = VerificationContext();
    final data = instance.toColumns(true);
    if (data.containsKey('lot_code')) {
      context.handle(
        _lotCodeMeta,
        lotCode.isAcceptableOrUnknown(data['lot_code']!, _lotCodeMeta),
      );
    } else if (isInserting) {
      context.missing(_lotCodeMeta);
    }
    if (data.containsKey('mv_license')) {
      context.handle(
        _mvLicenseMeta,
        mvLicense.isAcceptableOrUnknown(data['mv_license']!, _mvLicenseMeta),
      );
    } else if (isInserting) {
      context.missing(_mvLicenseMeta);
    }
    if (data.containsKey('effective_revision')) {
      context.handle(
        _effectiveRevisionMeta,
        effectiveRevision.isAcceptableOrUnknown(
          data['effective_revision']!,
          _effectiveRevisionMeta,
        ),
      );
    } else if (isInserting) {
      context.missing(_effectiveRevisionMeta);
    }
    if (data.containsKey('status')) {
      context.handle(
        _statusMeta,
        status.isAcceptableOrUnknown(data['status']!, _statusMeta),
      );
    } else if (isInserting) {
      context.missing(_statusMeta);
    }
    if (data.containsKey('revision_sha256')) {
      context.handle(
        _revisionSha256Meta,
        revisionSha256.isAcceptableOrUnknown(
          data['revision_sha256']!,
          _revisionSha256Meta,
        ),
      );
    } else if (isInserting) {
      context.missing(_revisionSha256Meta);
    }
    if (data.containsKey('signer_public_key')) {
      context.handle(
        _signerPublicKeyMeta,
        signerPublicKey.isAcceptableOrUnknown(
          data['signer_public_key']!,
          _signerPublicKeyMeta,
        ),
      );
    } else if (isInserting) {
      context.missing(_signerPublicKeyMeta);
    }
    if (data.containsKey('key_registered_at_utc')) {
      context.handle(
        _keyRegisteredAtUtcMeta,
        keyRegisteredAtUtc.isAcceptableOrUnknown(
          data['key_registered_at_utc']!,
          _keyRegisteredAtUtcMeta,
        ),
      );
    }
    if (data.containsKey('key_revoked_at_utc')) {
      context.handle(
        _keyRevokedAtUtcMeta,
        keyRevokedAtUtc.isAcceptableOrUnknown(
          data['key_revoked_at_utc']!,
          _keyRevokedAtUtcMeta,
        ),
      );
    }
    if (data.containsKey('expected_pdf_sha256')) {
      context.handle(
        _expectedPdfSha256Meta,
        expectedPdfSha256.isAcceptableOrUnknown(
          data['expected_pdf_sha256']!,
          _expectedPdfSha256Meta,
        ),
      );
    }
    if (data.containsKey('cached_at_utc')) {
      context.handle(
        _cachedAtUtcMeta,
        cachedAtUtc.isAcceptableOrUnknown(
          data['cached_at_utc']!,
          _cachedAtUtcMeta,
        ),
      );
    }
    return context;
  }

  @override
  Set<GeneratedColumn> get $primaryKey => {lotCode};
  @override
  CachedPassport map(Map<String, dynamic> data, {String? tablePrefix}) {
    final effectivePrefix = tablePrefix != null ? '$tablePrefix.' : '';
    return CachedPassport(
      lotCode: attachedDatabase.typeMapping.read(
        DriftSqlType.string,
        data['${effectivePrefix}lot_code'],
      )!,
      mvLicense: attachedDatabase.typeMapping.read(
        DriftSqlType.string,
        data['${effectivePrefix}mv_license'],
      )!,
      effectiveRevision: attachedDatabase.typeMapping.read(
        DriftSqlType.int,
        data['${effectivePrefix}effective_revision'],
      )!,
      status: attachedDatabase.typeMapping.read(
        DriftSqlType.string,
        data['${effectivePrefix}status'],
      )!,
      revisionSha256: attachedDatabase.typeMapping.read(
        DriftSqlType.string,
        data['${effectivePrefix}revision_sha256'],
      )!,
      signerPublicKey: attachedDatabase.typeMapping.read(
        DriftSqlType.string,
        data['${effectivePrefix}signer_public_key'],
      )!,
      keyRegisteredAtUtc: attachedDatabase.typeMapping.read(
        DriftSqlType.dateTime,
        data['${effectivePrefix}key_registered_at_utc'],
      ),
      keyRevokedAtUtc: attachedDatabase.typeMapping.read(
        DriftSqlType.dateTime,
        data['${effectivePrefix}key_revoked_at_utc'],
      ),
      expectedPdfSha256: attachedDatabase.typeMapping.read(
        DriftSqlType.string,
        data['${effectivePrefix}expected_pdf_sha256'],
      ),
      cachedAtUtc: attachedDatabase.typeMapping.read(
        DriftSqlType.dateTime,
        data['${effectivePrefix}cached_at_utc'],
      )!,
    );
  }

  @override
  $CachedPassportsTable createAlias(String alias) {
    return $CachedPassportsTable(attachedDatabase, alias);
  }
}

class CachedPassport extends DataClass implements Insertable<CachedPassport> {
  final String lotCode;
  final String mvLicense;
  final int effectiveRevision;
  final String status;
  final String revisionSha256;
  final String signerPublicKey;
  final DateTime? keyRegisteredAtUtc;
  final DateTime? keyRevokedAtUtc;
  final String? expectedPdfSha256;
  final DateTime cachedAtUtc;
  const CachedPassport({
    required this.lotCode,
    required this.mvLicense,
    required this.effectiveRevision,
    required this.status,
    required this.revisionSha256,
    required this.signerPublicKey,
    this.keyRegisteredAtUtc,
    this.keyRevokedAtUtc,
    this.expectedPdfSha256,
    required this.cachedAtUtc,
  });
  @override
  Map<String, Expression> toColumns(bool nullToAbsent) {
    final map = <String, Expression>{};
    map['lot_code'] = Variable<String>(lotCode);
    map['mv_license'] = Variable<String>(mvLicense);
    map['effective_revision'] = Variable<int>(effectiveRevision);
    map['status'] = Variable<String>(status);
    map['revision_sha256'] = Variable<String>(revisionSha256);
    map['signer_public_key'] = Variable<String>(signerPublicKey);
    if (!nullToAbsent || keyRegisteredAtUtc != null) {
      map['key_registered_at_utc'] = Variable<DateTime>(keyRegisteredAtUtc);
    }
    if (!nullToAbsent || keyRevokedAtUtc != null) {
      map['key_revoked_at_utc'] = Variable<DateTime>(keyRevokedAtUtc);
    }
    if (!nullToAbsent || expectedPdfSha256 != null) {
      map['expected_pdf_sha256'] = Variable<String>(expectedPdfSha256);
    }
    map['cached_at_utc'] = Variable<DateTime>(cachedAtUtc);
    return map;
  }

  CachedPassportsCompanion toCompanion(bool nullToAbsent) {
    return CachedPassportsCompanion(
      lotCode: Value(lotCode),
      mvLicense: Value(mvLicense),
      effectiveRevision: Value(effectiveRevision),
      status: Value(status),
      revisionSha256: Value(revisionSha256),
      signerPublicKey: Value(signerPublicKey),
      keyRegisteredAtUtc: keyRegisteredAtUtc == null && nullToAbsent
          ? const Value.absent()
          : Value(keyRegisteredAtUtc),
      keyRevokedAtUtc: keyRevokedAtUtc == null && nullToAbsent
          ? const Value.absent()
          : Value(keyRevokedAtUtc),
      expectedPdfSha256: expectedPdfSha256 == null && nullToAbsent
          ? const Value.absent()
          : Value(expectedPdfSha256),
      cachedAtUtc: Value(cachedAtUtc),
    );
  }

  factory CachedPassport.fromJson(
    Map<String, dynamic> json, {
    ValueSerializer? serializer,
  }) {
    serializer ??= driftRuntimeOptions.defaultSerializer;
    return CachedPassport(
      lotCode: serializer.fromJson<String>(json['lotCode']),
      mvLicense: serializer.fromJson<String>(json['mvLicense']),
      effectiveRevision: serializer.fromJson<int>(json['effectiveRevision']),
      status: serializer.fromJson<String>(json['status']),
      revisionSha256: serializer.fromJson<String>(json['revisionSha256']),
      signerPublicKey: serializer.fromJson<String>(json['signerPublicKey']),
      keyRegisteredAtUtc: serializer.fromJson<DateTime?>(
        json['keyRegisteredAtUtc'],
      ),
      keyRevokedAtUtc: serializer.fromJson<DateTime?>(json['keyRevokedAtUtc']),
      expectedPdfSha256: serializer.fromJson<String?>(
        json['expectedPdfSha256'],
      ),
      cachedAtUtc: serializer.fromJson<DateTime>(json['cachedAtUtc']),
    );
  }
  @override
  Map<String, dynamic> toJson({ValueSerializer? serializer}) {
    serializer ??= driftRuntimeOptions.defaultSerializer;
    return <String, dynamic>{
      'lotCode': serializer.toJson<String>(lotCode),
      'mvLicense': serializer.toJson<String>(mvLicense),
      'effectiveRevision': serializer.toJson<int>(effectiveRevision),
      'status': serializer.toJson<String>(status),
      'revisionSha256': serializer.toJson<String>(revisionSha256),
      'signerPublicKey': serializer.toJson<String>(signerPublicKey),
      'keyRegisteredAtUtc': serializer.toJson<DateTime?>(keyRegisteredAtUtc),
      'keyRevokedAtUtc': serializer.toJson<DateTime?>(keyRevokedAtUtc),
      'expectedPdfSha256': serializer.toJson<String?>(expectedPdfSha256),
      'cachedAtUtc': serializer.toJson<DateTime>(cachedAtUtc),
    };
  }

  CachedPassport copyWith({
    String? lotCode,
    String? mvLicense,
    int? effectiveRevision,
    String? status,
    String? revisionSha256,
    String? signerPublicKey,
    Value<DateTime?> keyRegisteredAtUtc = const Value.absent(),
    Value<DateTime?> keyRevokedAtUtc = const Value.absent(),
    Value<String?> expectedPdfSha256 = const Value.absent(),
    DateTime? cachedAtUtc,
  }) => CachedPassport(
    lotCode: lotCode ?? this.lotCode,
    mvLicense: mvLicense ?? this.mvLicense,
    effectiveRevision: effectiveRevision ?? this.effectiveRevision,
    status: status ?? this.status,
    revisionSha256: revisionSha256 ?? this.revisionSha256,
    signerPublicKey: signerPublicKey ?? this.signerPublicKey,
    keyRegisteredAtUtc: keyRegisteredAtUtc.present
        ? keyRegisteredAtUtc.value
        : this.keyRegisteredAtUtc,
    keyRevokedAtUtc: keyRevokedAtUtc.present
        ? keyRevokedAtUtc.value
        : this.keyRevokedAtUtc,
    expectedPdfSha256: expectedPdfSha256.present
        ? expectedPdfSha256.value
        : this.expectedPdfSha256,
    cachedAtUtc: cachedAtUtc ?? this.cachedAtUtc,
  );
  CachedPassport copyWithCompanion(CachedPassportsCompanion data) {
    return CachedPassport(
      lotCode: data.lotCode.present ? data.lotCode.value : this.lotCode,
      mvLicense: data.mvLicense.present ? data.mvLicense.value : this.mvLicense,
      effectiveRevision: data.effectiveRevision.present
          ? data.effectiveRevision.value
          : this.effectiveRevision,
      status: data.status.present ? data.status.value : this.status,
      revisionSha256: data.revisionSha256.present
          ? data.revisionSha256.value
          : this.revisionSha256,
      signerPublicKey: data.signerPublicKey.present
          ? data.signerPublicKey.value
          : this.signerPublicKey,
      keyRegisteredAtUtc: data.keyRegisteredAtUtc.present
          ? data.keyRegisteredAtUtc.value
          : this.keyRegisteredAtUtc,
      keyRevokedAtUtc: data.keyRevokedAtUtc.present
          ? data.keyRevokedAtUtc.value
          : this.keyRevokedAtUtc,
      expectedPdfSha256: data.expectedPdfSha256.present
          ? data.expectedPdfSha256.value
          : this.expectedPdfSha256,
      cachedAtUtc: data.cachedAtUtc.present
          ? data.cachedAtUtc.value
          : this.cachedAtUtc,
    );
  }

  @override
  String toString() {
    return (StringBuffer('CachedPassport(')
          ..write('lotCode: $lotCode, ')
          ..write('mvLicense: $mvLicense, ')
          ..write('effectiveRevision: $effectiveRevision, ')
          ..write('status: $status, ')
          ..write('revisionSha256: $revisionSha256, ')
          ..write('signerPublicKey: $signerPublicKey, ')
          ..write('keyRegisteredAtUtc: $keyRegisteredAtUtc, ')
          ..write('keyRevokedAtUtc: $keyRevokedAtUtc, ')
          ..write('expectedPdfSha256: $expectedPdfSha256, ')
          ..write('cachedAtUtc: $cachedAtUtc')
          ..write(')'))
        .toString();
  }

  @override
  int get hashCode => Object.hash(
    lotCode,
    mvLicense,
    effectiveRevision,
    status,
    revisionSha256,
    signerPublicKey,
    keyRegisteredAtUtc,
    keyRevokedAtUtc,
    expectedPdfSha256,
    cachedAtUtc,
  );
  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      (other is CachedPassport &&
          other.lotCode == this.lotCode &&
          other.mvLicense == this.mvLicense &&
          other.effectiveRevision == this.effectiveRevision &&
          other.status == this.status &&
          other.revisionSha256 == this.revisionSha256 &&
          other.signerPublicKey == this.signerPublicKey &&
          other.keyRegisteredAtUtc == this.keyRegisteredAtUtc &&
          other.keyRevokedAtUtc == this.keyRevokedAtUtc &&
          other.expectedPdfSha256 == this.expectedPdfSha256 &&
          other.cachedAtUtc == this.cachedAtUtc);
}

class CachedPassportsCompanion extends UpdateCompanion<CachedPassport> {
  final Value<String> lotCode;
  final Value<String> mvLicense;
  final Value<int> effectiveRevision;
  final Value<String> status;
  final Value<String> revisionSha256;
  final Value<String> signerPublicKey;
  final Value<DateTime?> keyRegisteredAtUtc;
  final Value<DateTime?> keyRevokedAtUtc;
  final Value<String?> expectedPdfSha256;
  final Value<DateTime> cachedAtUtc;
  final Value<int> rowid;
  const CachedPassportsCompanion({
    this.lotCode = const Value.absent(),
    this.mvLicense = const Value.absent(),
    this.effectiveRevision = const Value.absent(),
    this.status = const Value.absent(),
    this.revisionSha256 = const Value.absent(),
    this.signerPublicKey = const Value.absent(),
    this.keyRegisteredAtUtc = const Value.absent(),
    this.keyRevokedAtUtc = const Value.absent(),
    this.expectedPdfSha256 = const Value.absent(),
    this.cachedAtUtc = const Value.absent(),
    this.rowid = const Value.absent(),
  });
  CachedPassportsCompanion.insert({
    required String lotCode,
    required String mvLicense,
    required int effectiveRevision,
    required String status,
    required String revisionSha256,
    required String signerPublicKey,
    this.keyRegisteredAtUtc = const Value.absent(),
    this.keyRevokedAtUtc = const Value.absent(),
    this.expectedPdfSha256 = const Value.absent(),
    this.cachedAtUtc = const Value.absent(),
    this.rowid = const Value.absent(),
  }) : lotCode = Value(lotCode),
       mvLicense = Value(mvLicense),
       effectiveRevision = Value(effectiveRevision),
       status = Value(status),
       revisionSha256 = Value(revisionSha256),
       signerPublicKey = Value(signerPublicKey);
  static Insertable<CachedPassport> custom({
    Expression<String>? lotCode,
    Expression<String>? mvLicense,
    Expression<int>? effectiveRevision,
    Expression<String>? status,
    Expression<String>? revisionSha256,
    Expression<String>? signerPublicKey,
    Expression<DateTime>? keyRegisteredAtUtc,
    Expression<DateTime>? keyRevokedAtUtc,
    Expression<String>? expectedPdfSha256,
    Expression<DateTime>? cachedAtUtc,
    Expression<int>? rowid,
  }) {
    return RawValuesInsertable({
      if (lotCode != null) 'lot_code': lotCode,
      if (mvLicense != null) 'mv_license': mvLicense,
      if (effectiveRevision != null) 'effective_revision': effectiveRevision,
      if (status != null) 'status': status,
      if (revisionSha256 != null) 'revision_sha256': revisionSha256,
      if (signerPublicKey != null) 'signer_public_key': signerPublicKey,
      if (keyRegisteredAtUtc != null)
        'key_registered_at_utc': keyRegisteredAtUtc,
      if (keyRevokedAtUtc != null) 'key_revoked_at_utc': keyRevokedAtUtc,
      if (expectedPdfSha256 != null) 'expected_pdf_sha256': expectedPdfSha256,
      if (cachedAtUtc != null) 'cached_at_utc': cachedAtUtc,
      if (rowid != null) 'rowid': rowid,
    });
  }

  CachedPassportsCompanion copyWith({
    Value<String>? lotCode,
    Value<String>? mvLicense,
    Value<int>? effectiveRevision,
    Value<String>? status,
    Value<String>? revisionSha256,
    Value<String>? signerPublicKey,
    Value<DateTime?>? keyRegisteredAtUtc,
    Value<DateTime?>? keyRevokedAtUtc,
    Value<String?>? expectedPdfSha256,
    Value<DateTime>? cachedAtUtc,
    Value<int>? rowid,
  }) {
    return CachedPassportsCompanion(
      lotCode: lotCode ?? this.lotCode,
      mvLicense: mvLicense ?? this.mvLicense,
      effectiveRevision: effectiveRevision ?? this.effectiveRevision,
      status: status ?? this.status,
      revisionSha256: revisionSha256 ?? this.revisionSha256,
      signerPublicKey: signerPublicKey ?? this.signerPublicKey,
      keyRegisteredAtUtc: keyRegisteredAtUtc ?? this.keyRegisteredAtUtc,
      keyRevokedAtUtc: keyRevokedAtUtc ?? this.keyRevokedAtUtc,
      expectedPdfSha256: expectedPdfSha256 ?? this.expectedPdfSha256,
      cachedAtUtc: cachedAtUtc ?? this.cachedAtUtc,
      rowid: rowid ?? this.rowid,
    );
  }

  @override
  Map<String, Expression> toColumns(bool nullToAbsent) {
    final map = <String, Expression>{};
    if (lotCode.present) {
      map['lot_code'] = Variable<String>(lotCode.value);
    }
    if (mvLicense.present) {
      map['mv_license'] = Variable<String>(mvLicense.value);
    }
    if (effectiveRevision.present) {
      map['effective_revision'] = Variable<int>(effectiveRevision.value);
    }
    if (status.present) {
      map['status'] = Variable<String>(status.value);
    }
    if (revisionSha256.present) {
      map['revision_sha256'] = Variable<String>(revisionSha256.value);
    }
    if (signerPublicKey.present) {
      map['signer_public_key'] = Variable<String>(signerPublicKey.value);
    }
    if (keyRegisteredAtUtc.present) {
      map['key_registered_at_utc'] = Variable<DateTime>(
        keyRegisteredAtUtc.value,
      );
    }
    if (keyRevokedAtUtc.present) {
      map['key_revoked_at_utc'] = Variable<DateTime>(keyRevokedAtUtc.value);
    }
    if (expectedPdfSha256.present) {
      map['expected_pdf_sha256'] = Variable<String>(expectedPdfSha256.value);
    }
    if (cachedAtUtc.present) {
      map['cached_at_utc'] = Variable<DateTime>(cachedAtUtc.value);
    }
    if (rowid.present) {
      map['rowid'] = Variable<int>(rowid.value);
    }
    return map;
  }

  @override
  String toString() {
    return (StringBuffer('CachedPassportsCompanion(')
          ..write('lotCode: $lotCode, ')
          ..write('mvLicense: $mvLicense, ')
          ..write('effectiveRevision: $effectiveRevision, ')
          ..write('status: $status, ')
          ..write('revisionSha256: $revisionSha256, ')
          ..write('signerPublicKey: $signerPublicKey, ')
          ..write('keyRegisteredAtUtc: $keyRegisteredAtUtc, ')
          ..write('keyRevokedAtUtc: $keyRevokedAtUtc, ')
          ..write('expectedPdfSha256: $expectedPdfSha256, ')
          ..write('cachedAtUtc: $cachedAtUtc, ')
          ..write('rowid: $rowid')
          ..write(')'))
        .toString();
  }
}

class $OfflineMessagesTable extends OfflineMessages
    with TableInfo<$OfflineMessagesTable, OfflineMessage> {
  @override
  final GeneratedDatabase attachedDatabase;
  final String? _alias;
  $OfflineMessagesTable(this.attachedDatabase, [this._alias]);
  static const VerificationMeta _clientIdempotencyKeyMeta =
      const VerificationMeta('clientIdempotencyKey');
  @override
  late final GeneratedColumn<String> clientIdempotencyKey =
      GeneratedColumn<String>(
        'client_idempotency_key',
        aliasedName,
        false,
        type: DriftSqlType.string,
        requiredDuringInsert: true,
      );
  static const VerificationMeta _lotIdMeta = const VerificationMeta('lotId');
  @override
  late final GeneratedColumn<String> lotId = GeneratedColumn<String>(
    'lot_id',
    aliasedName,
    false,
    type: DriftSqlType.string,
    requiredDuringInsert: true,
  );
  static const VerificationMeta _revNumMeta = const VerificationMeta('revNum');
  @override
  late final GeneratedColumn<int> revNum = GeneratedColumn<int>(
    'rev_num',
    aliasedName,
    false,
    type: DriftSqlType.int,
    requiredDuringInsert: true,
  );
  static const VerificationMeta _bodyNfcMeta = const VerificationMeta(
    'bodyNfc',
  );
  @override
  late final GeneratedColumn<String> bodyNfc = GeneratedColumn<String>(
    'body_nfc',
    aliasedName,
    false,
    type: DriftSqlType.string,
    requiredDuringInsert: true,
  );
  static const VerificationMeta _syncStateMeta = const VerificationMeta(
    'syncState',
  );
  @override
  late final GeneratedColumn<String> syncState = GeneratedColumn<String>(
    'sync_state',
    aliasedName,
    false,
    type: DriftSqlType.string,
    requiredDuringInsert: false,
    defaultValue: const Constant('QUEUED_LOCAL'),
  );
  static const VerificationMeta _createdAtUtcMeta = const VerificationMeta(
    'createdAtUtc',
  );
  @override
  late final GeneratedColumn<DateTime> createdAtUtc = GeneratedColumn<DateTime>(
    'created_at_utc',
    aliasedName,
    false,
    type: DriftSqlType.dateTime,
    requiredDuringInsert: false,
    defaultValue: currentDateAndTime,
  );
  @override
  List<GeneratedColumn> get $columns => [
    clientIdempotencyKey,
    lotId,
    revNum,
    bodyNfc,
    syncState,
    createdAtUtc,
  ];
  @override
  String get aliasedName => _alias ?? actualTableName;
  @override
  String get actualTableName => $name;
  static const String $name = 'offline_messages';
  @override
  VerificationContext validateIntegrity(
    Insertable<OfflineMessage> instance, {
    bool isInserting = false,
  }) {
    final context = VerificationContext();
    final data = instance.toColumns(true);
    if (data.containsKey('client_idempotency_key')) {
      context.handle(
        _clientIdempotencyKeyMeta,
        clientIdempotencyKey.isAcceptableOrUnknown(
          data['client_idempotency_key']!,
          _clientIdempotencyKeyMeta,
        ),
      );
    } else if (isInserting) {
      context.missing(_clientIdempotencyKeyMeta);
    }
    if (data.containsKey('lot_id')) {
      context.handle(
        _lotIdMeta,
        lotId.isAcceptableOrUnknown(data['lot_id']!, _lotIdMeta),
      );
    } else if (isInserting) {
      context.missing(_lotIdMeta);
    }
    if (data.containsKey('rev_num')) {
      context.handle(
        _revNumMeta,
        revNum.isAcceptableOrUnknown(data['rev_num']!, _revNumMeta),
      );
    } else if (isInserting) {
      context.missing(_revNumMeta);
    }
    if (data.containsKey('body_nfc')) {
      context.handle(
        _bodyNfcMeta,
        bodyNfc.isAcceptableOrUnknown(data['body_nfc']!, _bodyNfcMeta),
      );
    } else if (isInserting) {
      context.missing(_bodyNfcMeta);
    }
    if (data.containsKey('sync_state')) {
      context.handle(
        _syncStateMeta,
        syncState.isAcceptableOrUnknown(data['sync_state']!, _syncStateMeta),
      );
    }
    if (data.containsKey('created_at_utc')) {
      context.handle(
        _createdAtUtcMeta,
        createdAtUtc.isAcceptableOrUnknown(
          data['created_at_utc']!,
          _createdAtUtcMeta,
        ),
      );
    }
    return context;
  }

  @override
  Set<GeneratedColumn> get $primaryKey => {clientIdempotencyKey};
  @override
  OfflineMessage map(Map<String, dynamic> data, {String? tablePrefix}) {
    final effectivePrefix = tablePrefix != null ? '$tablePrefix.' : '';
    return OfflineMessage(
      clientIdempotencyKey: attachedDatabase.typeMapping.read(
        DriftSqlType.string,
        data['${effectivePrefix}client_idempotency_key'],
      )!,
      lotId: attachedDatabase.typeMapping.read(
        DriftSqlType.string,
        data['${effectivePrefix}lot_id'],
      )!,
      revNum: attachedDatabase.typeMapping.read(
        DriftSqlType.int,
        data['${effectivePrefix}rev_num'],
      )!,
      bodyNfc: attachedDatabase.typeMapping.read(
        DriftSqlType.string,
        data['${effectivePrefix}body_nfc'],
      )!,
      syncState: attachedDatabase.typeMapping.read(
        DriftSqlType.string,
        data['${effectivePrefix}sync_state'],
      )!,
      createdAtUtc: attachedDatabase.typeMapping.read(
        DriftSqlType.dateTime,
        data['${effectivePrefix}created_at_utc'],
      )!,
    );
  }

  @override
  $OfflineMessagesTable createAlias(String alias) {
    return $OfflineMessagesTable(attachedDatabase, alias);
  }
}

class OfflineMessage extends DataClass implements Insertable<OfflineMessage> {
  final String clientIdempotencyKey;
  final String lotId;
  final int revNum;
  final String bodyNfc;
  final String syncState;
  final DateTime createdAtUtc;
  const OfflineMessage({
    required this.clientIdempotencyKey,
    required this.lotId,
    required this.revNum,
    required this.bodyNfc,
    required this.syncState,
    required this.createdAtUtc,
  });
  @override
  Map<String, Expression> toColumns(bool nullToAbsent) {
    final map = <String, Expression>{};
    map['client_idempotency_key'] = Variable<String>(clientIdempotencyKey);
    map['lot_id'] = Variable<String>(lotId);
    map['rev_num'] = Variable<int>(revNum);
    map['body_nfc'] = Variable<String>(bodyNfc);
    map['sync_state'] = Variable<String>(syncState);
    map['created_at_utc'] = Variable<DateTime>(createdAtUtc);
    return map;
  }

  OfflineMessagesCompanion toCompanion(bool nullToAbsent) {
    return OfflineMessagesCompanion(
      clientIdempotencyKey: Value(clientIdempotencyKey),
      lotId: Value(lotId),
      revNum: Value(revNum),
      bodyNfc: Value(bodyNfc),
      syncState: Value(syncState),
      createdAtUtc: Value(createdAtUtc),
    );
  }

  factory OfflineMessage.fromJson(
    Map<String, dynamic> json, {
    ValueSerializer? serializer,
  }) {
    serializer ??= driftRuntimeOptions.defaultSerializer;
    return OfflineMessage(
      clientIdempotencyKey: serializer.fromJson<String>(
        json['clientIdempotencyKey'],
      ),
      lotId: serializer.fromJson<String>(json['lotId']),
      revNum: serializer.fromJson<int>(json['revNum']),
      bodyNfc: serializer.fromJson<String>(json['bodyNfc']),
      syncState: serializer.fromJson<String>(json['syncState']),
      createdAtUtc: serializer.fromJson<DateTime>(json['createdAtUtc']),
    );
  }
  @override
  Map<String, dynamic> toJson({ValueSerializer? serializer}) {
    serializer ??= driftRuntimeOptions.defaultSerializer;
    return <String, dynamic>{
      'clientIdempotencyKey': serializer.toJson<String>(clientIdempotencyKey),
      'lotId': serializer.toJson<String>(lotId),
      'revNum': serializer.toJson<int>(revNum),
      'bodyNfc': serializer.toJson<String>(bodyNfc),
      'syncState': serializer.toJson<String>(syncState),
      'createdAtUtc': serializer.toJson<DateTime>(createdAtUtc),
    };
  }

  OfflineMessage copyWith({
    String? clientIdempotencyKey,
    String? lotId,
    int? revNum,
    String? bodyNfc,
    String? syncState,
    DateTime? createdAtUtc,
  }) => OfflineMessage(
    clientIdempotencyKey: clientIdempotencyKey ?? this.clientIdempotencyKey,
    lotId: lotId ?? this.lotId,
    revNum: revNum ?? this.revNum,
    bodyNfc: bodyNfc ?? this.bodyNfc,
    syncState: syncState ?? this.syncState,
    createdAtUtc: createdAtUtc ?? this.createdAtUtc,
  );
  OfflineMessage copyWithCompanion(OfflineMessagesCompanion data) {
    return OfflineMessage(
      clientIdempotencyKey: data.clientIdempotencyKey.present
          ? data.clientIdempotencyKey.value
          : this.clientIdempotencyKey,
      lotId: data.lotId.present ? data.lotId.value : this.lotId,
      revNum: data.revNum.present ? data.revNum.value : this.revNum,
      bodyNfc: data.bodyNfc.present ? data.bodyNfc.value : this.bodyNfc,
      syncState: data.syncState.present ? data.syncState.value : this.syncState,
      createdAtUtc: data.createdAtUtc.present
          ? data.createdAtUtc.value
          : this.createdAtUtc,
    );
  }

  @override
  String toString() {
    return (StringBuffer('OfflineMessage(')
          ..write('clientIdempotencyKey: $clientIdempotencyKey, ')
          ..write('lotId: $lotId, ')
          ..write('revNum: $revNum, ')
          ..write('bodyNfc: $bodyNfc, ')
          ..write('syncState: $syncState, ')
          ..write('createdAtUtc: $createdAtUtc')
          ..write(')'))
        .toString();
  }

  @override
  int get hashCode => Object.hash(
    clientIdempotencyKey,
    lotId,
    revNum,
    bodyNfc,
    syncState,
    createdAtUtc,
  );
  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      (other is OfflineMessage &&
          other.clientIdempotencyKey == this.clientIdempotencyKey &&
          other.lotId == this.lotId &&
          other.revNum == this.revNum &&
          other.bodyNfc == this.bodyNfc &&
          other.syncState == this.syncState &&
          other.createdAtUtc == this.createdAtUtc);
}

class OfflineMessagesCompanion extends UpdateCompanion<OfflineMessage> {
  final Value<String> clientIdempotencyKey;
  final Value<String> lotId;
  final Value<int> revNum;
  final Value<String> bodyNfc;
  final Value<String> syncState;
  final Value<DateTime> createdAtUtc;
  final Value<int> rowid;
  const OfflineMessagesCompanion({
    this.clientIdempotencyKey = const Value.absent(),
    this.lotId = const Value.absent(),
    this.revNum = const Value.absent(),
    this.bodyNfc = const Value.absent(),
    this.syncState = const Value.absent(),
    this.createdAtUtc = const Value.absent(),
    this.rowid = const Value.absent(),
  });
  OfflineMessagesCompanion.insert({
    required String clientIdempotencyKey,
    required String lotId,
    required int revNum,
    required String bodyNfc,
    this.syncState = const Value.absent(),
    this.createdAtUtc = const Value.absent(),
    this.rowid = const Value.absent(),
  }) : clientIdempotencyKey = Value(clientIdempotencyKey),
       lotId = Value(lotId),
       revNum = Value(revNum),
       bodyNfc = Value(bodyNfc);
  static Insertable<OfflineMessage> custom({
    Expression<String>? clientIdempotencyKey,
    Expression<String>? lotId,
    Expression<int>? revNum,
    Expression<String>? bodyNfc,
    Expression<String>? syncState,
    Expression<DateTime>? createdAtUtc,
    Expression<int>? rowid,
  }) {
    return RawValuesInsertable({
      if (clientIdempotencyKey != null)
        'client_idempotency_key': clientIdempotencyKey,
      if (lotId != null) 'lot_id': lotId,
      if (revNum != null) 'rev_num': revNum,
      if (bodyNfc != null) 'body_nfc': bodyNfc,
      if (syncState != null) 'sync_state': syncState,
      if (createdAtUtc != null) 'created_at_utc': createdAtUtc,
      if (rowid != null) 'rowid': rowid,
    });
  }

  OfflineMessagesCompanion copyWith({
    Value<String>? clientIdempotencyKey,
    Value<String>? lotId,
    Value<int>? revNum,
    Value<String>? bodyNfc,
    Value<String>? syncState,
    Value<DateTime>? createdAtUtc,
    Value<int>? rowid,
  }) {
    return OfflineMessagesCompanion(
      clientIdempotencyKey: clientIdempotencyKey ?? this.clientIdempotencyKey,
      lotId: lotId ?? this.lotId,
      revNum: revNum ?? this.revNum,
      bodyNfc: bodyNfc ?? this.bodyNfc,
      syncState: syncState ?? this.syncState,
      createdAtUtc: createdAtUtc ?? this.createdAtUtc,
      rowid: rowid ?? this.rowid,
    );
  }

  @override
  Map<String, Expression> toColumns(bool nullToAbsent) {
    final map = <String, Expression>{};
    if (clientIdempotencyKey.present) {
      map['client_idempotency_key'] = Variable<String>(
        clientIdempotencyKey.value,
      );
    }
    if (lotId.present) {
      map['lot_id'] = Variable<String>(lotId.value);
    }
    if (revNum.present) {
      map['rev_num'] = Variable<int>(revNum.value);
    }
    if (bodyNfc.present) {
      map['body_nfc'] = Variable<String>(bodyNfc.value);
    }
    if (syncState.present) {
      map['sync_state'] = Variable<String>(syncState.value);
    }
    if (createdAtUtc.present) {
      map['created_at_utc'] = Variable<DateTime>(createdAtUtc.value);
    }
    if (rowid.present) {
      map['rowid'] = Variable<int>(rowid.value);
    }
    return map;
  }

  @override
  String toString() {
    return (StringBuffer('OfflineMessagesCompanion(')
          ..write('clientIdempotencyKey: $clientIdempotencyKey, ')
          ..write('lotId: $lotId, ')
          ..write('revNum: $revNum, ')
          ..write('bodyNfc: $bodyNfc, ')
          ..write('syncState: $syncState, ')
          ..write('createdAtUtc: $createdAtUtc, ')
          ..write('rowid: $rowid')
          ..write(')'))
        .toString();
  }
}

abstract class _$AppDatabase extends GeneratedDatabase {
  _$AppDatabase(QueryExecutor e) : super(e);
  $AppDatabaseManager get managers => $AppDatabaseManager(this);
  late final $LocalLotsTable localLots = $LocalLotsTable(this);
  late final $SyncOutboxTable syncOutbox = $SyncOutboxTable(this);
  late final $GpsCheckpointsTable gpsCheckpoints = $GpsCheckpointsTable(this);
  late final $CachedPassportsTable cachedPassports = $CachedPassportsTable(
    this,
  );
  late final $OfflineMessagesTable offlineMessages = $OfflineMessagesTable(
    this,
  );
  @override
  Iterable<TableInfo<Table, Object?>> get allTables =>
      allSchemaEntities.whereType<TableInfo<Table, Object?>>();
  @override
  List<DatabaseSchemaEntity> get allSchemaEntities => [
    localLots,
    syncOutbox,
    gpsCheckpoints,
    cachedPassports,
    offlineMessages,
  ];
}

typedef $$LocalLotsTableCreateCompanionBuilder =
    LocalLotsCompanion Function({
      required String id,
      required String lotCode,
      required String mvLicense,
      required String netWeightT,
      Value<String?> sealUid,
      required String currHash,
      Value<int> latestRevision,
      Value<int> effectiveRevision,
      Value<String> syncState,
      Value<DateTime> updatedAtUtc,
      Value<int> rowid,
    });
typedef $$LocalLotsTableUpdateCompanionBuilder =
    LocalLotsCompanion Function({
      Value<String> id,
      Value<String> lotCode,
      Value<String> mvLicense,
      Value<String> netWeightT,
      Value<String?> sealUid,
      Value<String> currHash,
      Value<int> latestRevision,
      Value<int> effectiveRevision,
      Value<String> syncState,
      Value<DateTime> updatedAtUtc,
      Value<int> rowid,
    });

class $$LocalLotsTableFilterComposer
    extends Composer<_$AppDatabase, $LocalLotsTable> {
  $$LocalLotsTableFilterComposer({
    required super.$db,
    required super.$table,
    super.joinBuilder,
    super.$addJoinBuilderToRootComposer,
    super.$removeJoinBuilderFromRootComposer,
  });
  ColumnFilters<String> get id => $composableBuilder(
    column: $table.id,
    builder: (column) => ColumnFilters(column),
  );

  ColumnFilters<String> get lotCode => $composableBuilder(
    column: $table.lotCode,
    builder: (column) => ColumnFilters(column),
  );

  ColumnFilters<String> get mvLicense => $composableBuilder(
    column: $table.mvLicense,
    builder: (column) => ColumnFilters(column),
  );

  ColumnFilters<String> get netWeightT => $composableBuilder(
    column: $table.netWeightT,
    builder: (column) => ColumnFilters(column),
  );

  ColumnFilters<String> get sealUid => $composableBuilder(
    column: $table.sealUid,
    builder: (column) => ColumnFilters(column),
  );

  ColumnFilters<String> get currHash => $composableBuilder(
    column: $table.currHash,
    builder: (column) => ColumnFilters(column),
  );

  ColumnFilters<int> get latestRevision => $composableBuilder(
    column: $table.latestRevision,
    builder: (column) => ColumnFilters(column),
  );

  ColumnFilters<int> get effectiveRevision => $composableBuilder(
    column: $table.effectiveRevision,
    builder: (column) => ColumnFilters(column),
  );

  ColumnFilters<String> get syncState => $composableBuilder(
    column: $table.syncState,
    builder: (column) => ColumnFilters(column),
  );

  ColumnFilters<DateTime> get updatedAtUtc => $composableBuilder(
    column: $table.updatedAtUtc,
    builder: (column) => ColumnFilters(column),
  );
}

class $$LocalLotsTableOrderingComposer
    extends Composer<_$AppDatabase, $LocalLotsTable> {
  $$LocalLotsTableOrderingComposer({
    required super.$db,
    required super.$table,
    super.joinBuilder,
    super.$addJoinBuilderToRootComposer,
    super.$removeJoinBuilderFromRootComposer,
  });
  ColumnOrderings<String> get id => $composableBuilder(
    column: $table.id,
    builder: (column) => ColumnOrderings(column),
  );

  ColumnOrderings<String> get lotCode => $composableBuilder(
    column: $table.lotCode,
    builder: (column) => ColumnOrderings(column),
  );

  ColumnOrderings<String> get mvLicense => $composableBuilder(
    column: $table.mvLicense,
    builder: (column) => ColumnOrderings(column),
  );

  ColumnOrderings<String> get netWeightT => $composableBuilder(
    column: $table.netWeightT,
    builder: (column) => ColumnOrderings(column),
  );

  ColumnOrderings<String> get sealUid => $composableBuilder(
    column: $table.sealUid,
    builder: (column) => ColumnOrderings(column),
  );

  ColumnOrderings<String> get currHash => $composableBuilder(
    column: $table.currHash,
    builder: (column) => ColumnOrderings(column),
  );

  ColumnOrderings<int> get latestRevision => $composableBuilder(
    column: $table.latestRevision,
    builder: (column) => ColumnOrderings(column),
  );

  ColumnOrderings<int> get effectiveRevision => $composableBuilder(
    column: $table.effectiveRevision,
    builder: (column) => ColumnOrderings(column),
  );

  ColumnOrderings<String> get syncState => $composableBuilder(
    column: $table.syncState,
    builder: (column) => ColumnOrderings(column),
  );

  ColumnOrderings<DateTime> get updatedAtUtc => $composableBuilder(
    column: $table.updatedAtUtc,
    builder: (column) => ColumnOrderings(column),
  );
}

class $$LocalLotsTableAnnotationComposer
    extends Composer<_$AppDatabase, $LocalLotsTable> {
  $$LocalLotsTableAnnotationComposer({
    required super.$db,
    required super.$table,
    super.joinBuilder,
    super.$addJoinBuilderToRootComposer,
    super.$removeJoinBuilderFromRootComposer,
  });
  GeneratedColumn<String> get id =>
      $composableBuilder(column: $table.id, builder: (column) => column);

  GeneratedColumn<String> get lotCode =>
      $composableBuilder(column: $table.lotCode, builder: (column) => column);

  GeneratedColumn<String> get mvLicense =>
      $composableBuilder(column: $table.mvLicense, builder: (column) => column);

  GeneratedColumn<String> get netWeightT => $composableBuilder(
    column: $table.netWeightT,
    builder: (column) => column,
  );

  GeneratedColumn<String> get sealUid =>
      $composableBuilder(column: $table.sealUid, builder: (column) => column);

  GeneratedColumn<String> get currHash =>
      $composableBuilder(column: $table.currHash, builder: (column) => column);

  GeneratedColumn<int> get latestRevision => $composableBuilder(
    column: $table.latestRevision,
    builder: (column) => column,
  );

  GeneratedColumn<int> get effectiveRevision => $composableBuilder(
    column: $table.effectiveRevision,
    builder: (column) => column,
  );

  GeneratedColumn<String> get syncState =>
      $composableBuilder(column: $table.syncState, builder: (column) => column);

  GeneratedColumn<DateTime> get updatedAtUtc => $composableBuilder(
    column: $table.updatedAtUtc,
    builder: (column) => column,
  );
}

class $$LocalLotsTableTableManager
    extends
        RootTableManager<
          _$AppDatabase,
          $LocalLotsTable,
          LocalLot,
          $$LocalLotsTableFilterComposer,
          $$LocalLotsTableOrderingComposer,
          $$LocalLotsTableAnnotationComposer,
          $$LocalLotsTableCreateCompanionBuilder,
          $$LocalLotsTableUpdateCompanionBuilder,
          (LocalLot, BaseReferences<_$AppDatabase, $LocalLotsTable, LocalLot>),
          LocalLot,
          PrefetchHooks Function()
        > {
  $$LocalLotsTableTableManager(_$AppDatabase db, $LocalLotsTable table)
    : super(
        TableManagerState(
          db: db,
          table: table,
          createFilteringComposer: () =>
              $$LocalLotsTableFilterComposer($db: db, $table: table),
          createOrderingComposer: () =>
              $$LocalLotsTableOrderingComposer($db: db, $table: table),
          createComputedFieldComposer: () =>
              $$LocalLotsTableAnnotationComposer($db: db, $table: table),
          updateCompanionCallback:
              ({
                Value<String> id = const Value.absent(),
                Value<String> lotCode = const Value.absent(),
                Value<String> mvLicense = const Value.absent(),
                Value<String> netWeightT = const Value.absent(),
                Value<String?> sealUid = const Value.absent(),
                Value<String> currHash = const Value.absent(),
                Value<int> latestRevision = const Value.absent(),
                Value<int> effectiveRevision = const Value.absent(),
                Value<String> syncState = const Value.absent(),
                Value<DateTime> updatedAtUtc = const Value.absent(),
                Value<int> rowid = const Value.absent(),
              }) => LocalLotsCompanion(
                id: id,
                lotCode: lotCode,
                mvLicense: mvLicense,
                netWeightT: netWeightT,
                sealUid: sealUid,
                currHash: currHash,
                latestRevision: latestRevision,
                effectiveRevision: effectiveRevision,
                syncState: syncState,
                updatedAtUtc: updatedAtUtc,
                rowid: rowid,
              ),
          createCompanionCallback:
              ({
                required String id,
                required String lotCode,
                required String mvLicense,
                required String netWeightT,
                Value<String?> sealUid = const Value.absent(),
                required String currHash,
                Value<int> latestRevision = const Value.absent(),
                Value<int> effectiveRevision = const Value.absent(),
                Value<String> syncState = const Value.absent(),
                Value<DateTime> updatedAtUtc = const Value.absent(),
                Value<int> rowid = const Value.absent(),
              }) => LocalLotsCompanion.insert(
                id: id,
                lotCode: lotCode,
                mvLicense: mvLicense,
                netWeightT: netWeightT,
                sealUid: sealUid,
                currHash: currHash,
                latestRevision: latestRevision,
                effectiveRevision: effectiveRevision,
                syncState: syncState,
                updatedAtUtc: updatedAtUtc,
                rowid: rowid,
              ),
          withReferenceMapper: (p0) => p0
              .map(
                (e) => (
                  e.readTable<$LocalLotsTable, LocalLot>(table),
                  BaseReferences<_$AppDatabase, $LocalLotsTable, LocalLot>(
                    db,
                    table,
                    e,
                  ),
                ),
              )
              .toList(),
          prefetchHooksCallback: null,
        ),
      );
}

typedef $$LocalLotsTableProcessedTableManager =
    ProcessedTableManager<
      _$AppDatabase,
      $LocalLotsTable,
      LocalLot,
      $$LocalLotsTableFilterComposer,
      $$LocalLotsTableOrderingComposer,
      $$LocalLotsTableAnnotationComposer,
      $$LocalLotsTableCreateCompanionBuilder,
      $$LocalLotsTableUpdateCompanionBuilder,
      (LocalLot, BaseReferences<_$AppDatabase, $LocalLotsTable, LocalLot>),
      LocalLot,
      PrefetchHooks Function()
    >;
typedef $$SyncOutboxTableCreateCompanionBuilder =
    SyncOutboxCompanion Function({
      required String idempotencyKey,
      required String lotId,
      required String parentHash,
      required String canonicalJson,
      required String ed25519Sig,
      Value<int> retryCount,
      Value<String?> lastError,
      Value<DateTime> createdAtUtc,
      Value<int> rowid,
    });
typedef $$SyncOutboxTableUpdateCompanionBuilder =
    SyncOutboxCompanion Function({
      Value<String> idempotencyKey,
      Value<String> lotId,
      Value<String> parentHash,
      Value<String> canonicalJson,
      Value<String> ed25519Sig,
      Value<int> retryCount,
      Value<String?> lastError,
      Value<DateTime> createdAtUtc,
      Value<int> rowid,
    });

class $$SyncOutboxTableFilterComposer
    extends Composer<_$AppDatabase, $SyncOutboxTable> {
  $$SyncOutboxTableFilterComposer({
    required super.$db,
    required super.$table,
    super.joinBuilder,
    super.$addJoinBuilderToRootComposer,
    super.$removeJoinBuilderFromRootComposer,
  });
  ColumnFilters<String> get idempotencyKey => $composableBuilder(
    column: $table.idempotencyKey,
    builder: (column) => ColumnFilters(column),
  );

  ColumnFilters<String> get lotId => $composableBuilder(
    column: $table.lotId,
    builder: (column) => ColumnFilters(column),
  );

  ColumnFilters<String> get parentHash => $composableBuilder(
    column: $table.parentHash,
    builder: (column) => ColumnFilters(column),
  );

  ColumnFilters<String> get canonicalJson => $composableBuilder(
    column: $table.canonicalJson,
    builder: (column) => ColumnFilters(column),
  );

  ColumnFilters<String> get ed25519Sig => $composableBuilder(
    column: $table.ed25519Sig,
    builder: (column) => ColumnFilters(column),
  );

  ColumnFilters<int> get retryCount => $composableBuilder(
    column: $table.retryCount,
    builder: (column) => ColumnFilters(column),
  );

  ColumnFilters<String> get lastError => $composableBuilder(
    column: $table.lastError,
    builder: (column) => ColumnFilters(column),
  );

  ColumnFilters<DateTime> get createdAtUtc => $composableBuilder(
    column: $table.createdAtUtc,
    builder: (column) => ColumnFilters(column),
  );
}

class $$SyncOutboxTableOrderingComposer
    extends Composer<_$AppDatabase, $SyncOutboxTable> {
  $$SyncOutboxTableOrderingComposer({
    required super.$db,
    required super.$table,
    super.joinBuilder,
    super.$addJoinBuilderToRootComposer,
    super.$removeJoinBuilderFromRootComposer,
  });
  ColumnOrderings<String> get idempotencyKey => $composableBuilder(
    column: $table.idempotencyKey,
    builder: (column) => ColumnOrderings(column),
  );

  ColumnOrderings<String> get lotId => $composableBuilder(
    column: $table.lotId,
    builder: (column) => ColumnOrderings(column),
  );

  ColumnOrderings<String> get parentHash => $composableBuilder(
    column: $table.parentHash,
    builder: (column) => ColumnOrderings(column),
  );

  ColumnOrderings<String> get canonicalJson => $composableBuilder(
    column: $table.canonicalJson,
    builder: (column) => ColumnOrderings(column),
  );

  ColumnOrderings<String> get ed25519Sig => $composableBuilder(
    column: $table.ed25519Sig,
    builder: (column) => ColumnOrderings(column),
  );

  ColumnOrderings<int> get retryCount => $composableBuilder(
    column: $table.retryCount,
    builder: (column) => ColumnOrderings(column),
  );

  ColumnOrderings<String> get lastError => $composableBuilder(
    column: $table.lastError,
    builder: (column) => ColumnOrderings(column),
  );

  ColumnOrderings<DateTime> get createdAtUtc => $composableBuilder(
    column: $table.createdAtUtc,
    builder: (column) => ColumnOrderings(column),
  );
}

class $$SyncOutboxTableAnnotationComposer
    extends Composer<_$AppDatabase, $SyncOutboxTable> {
  $$SyncOutboxTableAnnotationComposer({
    required super.$db,
    required super.$table,
    super.joinBuilder,
    super.$addJoinBuilderToRootComposer,
    super.$removeJoinBuilderFromRootComposer,
  });
  GeneratedColumn<String> get idempotencyKey => $composableBuilder(
    column: $table.idempotencyKey,
    builder: (column) => column,
  );

  GeneratedColumn<String> get lotId =>
      $composableBuilder(column: $table.lotId, builder: (column) => column);

  GeneratedColumn<String> get parentHash => $composableBuilder(
    column: $table.parentHash,
    builder: (column) => column,
  );

  GeneratedColumn<String> get canonicalJson => $composableBuilder(
    column: $table.canonicalJson,
    builder: (column) => column,
  );

  GeneratedColumn<String> get ed25519Sig => $composableBuilder(
    column: $table.ed25519Sig,
    builder: (column) => column,
  );

  GeneratedColumn<int> get retryCount => $composableBuilder(
    column: $table.retryCount,
    builder: (column) => column,
  );

  GeneratedColumn<String> get lastError =>
      $composableBuilder(column: $table.lastError, builder: (column) => column);

  GeneratedColumn<DateTime> get createdAtUtc => $composableBuilder(
    column: $table.createdAtUtc,
    builder: (column) => column,
  );
}

class $$SyncOutboxTableTableManager
    extends
        RootTableManager<
          _$AppDatabase,
          $SyncOutboxTable,
          SyncOutboxData,
          $$SyncOutboxTableFilterComposer,
          $$SyncOutboxTableOrderingComposer,
          $$SyncOutboxTableAnnotationComposer,
          $$SyncOutboxTableCreateCompanionBuilder,
          $$SyncOutboxTableUpdateCompanionBuilder,
          (
            SyncOutboxData,
            BaseReferences<_$AppDatabase, $SyncOutboxTable, SyncOutboxData>,
          ),
          SyncOutboxData,
          PrefetchHooks Function()
        > {
  $$SyncOutboxTableTableManager(_$AppDatabase db, $SyncOutboxTable table)
    : super(
        TableManagerState(
          db: db,
          table: table,
          createFilteringComposer: () =>
              $$SyncOutboxTableFilterComposer($db: db, $table: table),
          createOrderingComposer: () =>
              $$SyncOutboxTableOrderingComposer($db: db, $table: table),
          createComputedFieldComposer: () =>
              $$SyncOutboxTableAnnotationComposer($db: db, $table: table),
          updateCompanionCallback:
              ({
                Value<String> idempotencyKey = const Value.absent(),
                Value<String> lotId = const Value.absent(),
                Value<String> parentHash = const Value.absent(),
                Value<String> canonicalJson = const Value.absent(),
                Value<String> ed25519Sig = const Value.absent(),
                Value<int> retryCount = const Value.absent(),
                Value<String?> lastError = const Value.absent(),
                Value<DateTime> createdAtUtc = const Value.absent(),
                Value<int> rowid = const Value.absent(),
              }) => SyncOutboxCompanion(
                idempotencyKey: idempotencyKey,
                lotId: lotId,
                parentHash: parentHash,
                canonicalJson: canonicalJson,
                ed25519Sig: ed25519Sig,
                retryCount: retryCount,
                lastError: lastError,
                createdAtUtc: createdAtUtc,
                rowid: rowid,
              ),
          createCompanionCallback:
              ({
                required String idempotencyKey,
                required String lotId,
                required String parentHash,
                required String canonicalJson,
                required String ed25519Sig,
                Value<int> retryCount = const Value.absent(),
                Value<String?> lastError = const Value.absent(),
                Value<DateTime> createdAtUtc = const Value.absent(),
                Value<int> rowid = const Value.absent(),
              }) => SyncOutboxCompanion.insert(
                idempotencyKey: idempotencyKey,
                lotId: lotId,
                parentHash: parentHash,
                canonicalJson: canonicalJson,
                ed25519Sig: ed25519Sig,
                retryCount: retryCount,
                lastError: lastError,
                createdAtUtc: createdAtUtc,
                rowid: rowid,
              ),
          withReferenceMapper: (p0) => p0
              .map(
                (e) => (
                  e.readTable<$SyncOutboxTable, SyncOutboxData>(table),
                  BaseReferences<
                    _$AppDatabase,
                    $SyncOutboxTable,
                    SyncOutboxData
                  >(db, table, e),
                ),
              )
              .toList(),
          prefetchHooksCallback: null,
        ),
      );
}

typedef $$SyncOutboxTableProcessedTableManager =
    ProcessedTableManager<
      _$AppDatabase,
      $SyncOutboxTable,
      SyncOutboxData,
      $$SyncOutboxTableFilterComposer,
      $$SyncOutboxTableOrderingComposer,
      $$SyncOutboxTableAnnotationComposer,
      $$SyncOutboxTableCreateCompanionBuilder,
      $$SyncOutboxTableUpdateCompanionBuilder,
      (
        SyncOutboxData,
        BaseReferences<_$AppDatabase, $SyncOutboxTable, SyncOutboxData>,
      ),
      SyncOutboxData,
      PrefetchHooks Function()
    >;
typedef $$GpsCheckpointsTableCreateCompanionBuilder =
    GpsCheckpointsCompanion Function({
      required String id,
      Value<String?> userId,
      Value<String?> deviceId,
      required String lotId,
      required double lat,
      required double lon,
      required double accuracyM,
      required DateTime recordedAtUtc,
      required String deviceSig,
      Value<String> syncState,
      Value<int> rowid,
    });
typedef $$GpsCheckpointsTableUpdateCompanionBuilder =
    GpsCheckpointsCompanion Function({
      Value<String> id,
      Value<String?> userId,
      Value<String?> deviceId,
      Value<String> lotId,
      Value<double> lat,
      Value<double> lon,
      Value<double> accuracyM,
      Value<DateTime> recordedAtUtc,
      Value<String> deviceSig,
      Value<String> syncState,
      Value<int> rowid,
    });

class $$GpsCheckpointsTableFilterComposer
    extends Composer<_$AppDatabase, $GpsCheckpointsTable> {
  $$GpsCheckpointsTableFilterComposer({
    required super.$db,
    required super.$table,
    super.joinBuilder,
    super.$addJoinBuilderToRootComposer,
    super.$removeJoinBuilderFromRootComposer,
  });
  ColumnFilters<String> get id => $composableBuilder(
    column: $table.id,
    builder: (column) => ColumnFilters(column),
  );

  ColumnFilters<String> get userId => $composableBuilder(
    column: $table.userId,
    builder: (column) => ColumnFilters(column),
  );

  ColumnFilters<String> get deviceId => $composableBuilder(
    column: $table.deviceId,
    builder: (column) => ColumnFilters(column),
  );

  ColumnFilters<String> get lotId => $composableBuilder(
    column: $table.lotId,
    builder: (column) => ColumnFilters(column),
  );

  ColumnFilters<double> get lat => $composableBuilder(
    column: $table.lat,
    builder: (column) => ColumnFilters(column),
  );

  ColumnFilters<double> get lon => $composableBuilder(
    column: $table.lon,
    builder: (column) => ColumnFilters(column),
  );

  ColumnFilters<double> get accuracyM => $composableBuilder(
    column: $table.accuracyM,
    builder: (column) => ColumnFilters(column),
  );

  ColumnFilters<DateTime> get recordedAtUtc => $composableBuilder(
    column: $table.recordedAtUtc,
    builder: (column) => ColumnFilters(column),
  );

  ColumnFilters<String> get deviceSig => $composableBuilder(
    column: $table.deviceSig,
    builder: (column) => ColumnFilters(column),
  );

  ColumnFilters<String> get syncState => $composableBuilder(
    column: $table.syncState,
    builder: (column) => ColumnFilters(column),
  );
}

class $$GpsCheckpointsTableOrderingComposer
    extends Composer<_$AppDatabase, $GpsCheckpointsTable> {
  $$GpsCheckpointsTableOrderingComposer({
    required super.$db,
    required super.$table,
    super.joinBuilder,
    super.$addJoinBuilderToRootComposer,
    super.$removeJoinBuilderFromRootComposer,
  });
  ColumnOrderings<String> get id => $composableBuilder(
    column: $table.id,
    builder: (column) => ColumnOrderings(column),
  );

  ColumnOrderings<String> get userId => $composableBuilder(
    column: $table.userId,
    builder: (column) => ColumnOrderings(column),
  );

  ColumnOrderings<String> get deviceId => $composableBuilder(
    column: $table.deviceId,
    builder: (column) => ColumnOrderings(column),
  );

  ColumnOrderings<String> get lotId => $composableBuilder(
    column: $table.lotId,
    builder: (column) => ColumnOrderings(column),
  );

  ColumnOrderings<double> get lat => $composableBuilder(
    column: $table.lat,
    builder: (column) => ColumnOrderings(column),
  );

  ColumnOrderings<double> get lon => $composableBuilder(
    column: $table.lon,
    builder: (column) => ColumnOrderings(column),
  );

  ColumnOrderings<double> get accuracyM => $composableBuilder(
    column: $table.accuracyM,
    builder: (column) => ColumnOrderings(column),
  );

  ColumnOrderings<DateTime> get recordedAtUtc => $composableBuilder(
    column: $table.recordedAtUtc,
    builder: (column) => ColumnOrderings(column),
  );

  ColumnOrderings<String> get deviceSig => $composableBuilder(
    column: $table.deviceSig,
    builder: (column) => ColumnOrderings(column),
  );

  ColumnOrderings<String> get syncState => $composableBuilder(
    column: $table.syncState,
    builder: (column) => ColumnOrderings(column),
  );
}

class $$GpsCheckpointsTableAnnotationComposer
    extends Composer<_$AppDatabase, $GpsCheckpointsTable> {
  $$GpsCheckpointsTableAnnotationComposer({
    required super.$db,
    required super.$table,
    super.joinBuilder,
    super.$addJoinBuilderToRootComposer,
    super.$removeJoinBuilderFromRootComposer,
  });
  GeneratedColumn<String> get id =>
      $composableBuilder(column: $table.id, builder: (column) => column);

  GeneratedColumn<String> get userId =>
      $composableBuilder(column: $table.userId, builder: (column) => column);

  GeneratedColumn<String> get deviceId =>
      $composableBuilder(column: $table.deviceId, builder: (column) => column);

  GeneratedColumn<String> get lotId =>
      $composableBuilder(column: $table.lotId, builder: (column) => column);

  GeneratedColumn<double> get lat =>
      $composableBuilder(column: $table.lat, builder: (column) => column);

  GeneratedColumn<double> get lon =>
      $composableBuilder(column: $table.lon, builder: (column) => column);

  GeneratedColumn<double> get accuracyM =>
      $composableBuilder(column: $table.accuracyM, builder: (column) => column);

  GeneratedColumn<DateTime> get recordedAtUtc => $composableBuilder(
    column: $table.recordedAtUtc,
    builder: (column) => column,
  );

  GeneratedColumn<String> get deviceSig =>
      $composableBuilder(column: $table.deviceSig, builder: (column) => column);

  GeneratedColumn<String> get syncState =>
      $composableBuilder(column: $table.syncState, builder: (column) => column);
}

class $$GpsCheckpointsTableTableManager
    extends
        RootTableManager<
          _$AppDatabase,
          $GpsCheckpointsTable,
          GpsCheckpoint,
          $$GpsCheckpointsTableFilterComposer,
          $$GpsCheckpointsTableOrderingComposer,
          $$GpsCheckpointsTableAnnotationComposer,
          $$GpsCheckpointsTableCreateCompanionBuilder,
          $$GpsCheckpointsTableUpdateCompanionBuilder,
          (
            GpsCheckpoint,
            BaseReferences<_$AppDatabase, $GpsCheckpointsTable, GpsCheckpoint>,
          ),
          GpsCheckpoint,
          PrefetchHooks Function()
        > {
  $$GpsCheckpointsTableTableManager(
    _$AppDatabase db,
    $GpsCheckpointsTable table,
  ) : super(
        TableManagerState(
          db: db,
          table: table,
          createFilteringComposer: () =>
              $$GpsCheckpointsTableFilterComposer($db: db, $table: table),
          createOrderingComposer: () =>
              $$GpsCheckpointsTableOrderingComposer($db: db, $table: table),
          createComputedFieldComposer: () =>
              $$GpsCheckpointsTableAnnotationComposer($db: db, $table: table),
          updateCompanionCallback:
              ({
                Value<String> id = const Value.absent(),
                Value<String?> userId = const Value.absent(),
                Value<String?> deviceId = const Value.absent(),
                Value<String> lotId = const Value.absent(),
                Value<double> lat = const Value.absent(),
                Value<double> lon = const Value.absent(),
                Value<double> accuracyM = const Value.absent(),
                Value<DateTime> recordedAtUtc = const Value.absent(),
                Value<String> deviceSig = const Value.absent(),
                Value<String> syncState = const Value.absent(),
                Value<int> rowid = const Value.absent(),
              }) => GpsCheckpointsCompanion(
                id: id,
                userId: userId,
                deviceId: deviceId,
                lotId: lotId,
                lat: lat,
                lon: lon,
                accuracyM: accuracyM,
                recordedAtUtc: recordedAtUtc,
                deviceSig: deviceSig,
                syncState: syncState,
                rowid: rowid,
              ),
          createCompanionCallback:
              ({
                required String id,
                Value<String?> userId = const Value.absent(),
                Value<String?> deviceId = const Value.absent(),
                required String lotId,
                required double lat,
                required double lon,
                required double accuracyM,
                required DateTime recordedAtUtc,
                required String deviceSig,
                Value<String> syncState = const Value.absent(),
                Value<int> rowid = const Value.absent(),
              }) => GpsCheckpointsCompanion.insert(
                id: id,
                userId: userId,
                deviceId: deviceId,
                lotId: lotId,
                lat: lat,
                lon: lon,
                accuracyM: accuracyM,
                recordedAtUtc: recordedAtUtc,
                deviceSig: deviceSig,
                syncState: syncState,
                rowid: rowid,
              ),
          withReferenceMapper: (p0) => p0
              .map(
                (e) => (
                  e.readTable<$GpsCheckpointsTable, GpsCheckpoint>(table),
                  BaseReferences<
                    _$AppDatabase,
                    $GpsCheckpointsTable,
                    GpsCheckpoint
                  >(db, table, e),
                ),
              )
              .toList(),
          prefetchHooksCallback: null,
        ),
      );
}

typedef $$GpsCheckpointsTableProcessedTableManager =
    ProcessedTableManager<
      _$AppDatabase,
      $GpsCheckpointsTable,
      GpsCheckpoint,
      $$GpsCheckpointsTableFilterComposer,
      $$GpsCheckpointsTableOrderingComposer,
      $$GpsCheckpointsTableAnnotationComposer,
      $$GpsCheckpointsTableCreateCompanionBuilder,
      $$GpsCheckpointsTableUpdateCompanionBuilder,
      (
        GpsCheckpoint,
        BaseReferences<_$AppDatabase, $GpsCheckpointsTable, GpsCheckpoint>,
      ),
      GpsCheckpoint,
      PrefetchHooks Function()
    >;
typedef $$CachedPassportsTableCreateCompanionBuilder =
    CachedPassportsCompanion Function({
      required String lotCode,
      required String mvLicense,
      required int effectiveRevision,
      required String status,
      required String revisionSha256,
      required String signerPublicKey,
      Value<DateTime?> keyRegisteredAtUtc,
      Value<DateTime?> keyRevokedAtUtc,
      Value<String?> expectedPdfSha256,
      Value<DateTime> cachedAtUtc,
      Value<int> rowid,
    });
typedef $$CachedPassportsTableUpdateCompanionBuilder =
    CachedPassportsCompanion Function({
      Value<String> lotCode,
      Value<String> mvLicense,
      Value<int> effectiveRevision,
      Value<String> status,
      Value<String> revisionSha256,
      Value<String> signerPublicKey,
      Value<DateTime?> keyRegisteredAtUtc,
      Value<DateTime?> keyRevokedAtUtc,
      Value<String?> expectedPdfSha256,
      Value<DateTime> cachedAtUtc,
      Value<int> rowid,
    });

class $$CachedPassportsTableFilterComposer
    extends Composer<_$AppDatabase, $CachedPassportsTable> {
  $$CachedPassportsTableFilterComposer({
    required super.$db,
    required super.$table,
    super.joinBuilder,
    super.$addJoinBuilderToRootComposer,
    super.$removeJoinBuilderFromRootComposer,
  });
  ColumnFilters<String> get lotCode => $composableBuilder(
    column: $table.lotCode,
    builder: (column) => ColumnFilters(column),
  );

  ColumnFilters<String> get mvLicense => $composableBuilder(
    column: $table.mvLicense,
    builder: (column) => ColumnFilters(column),
  );

  ColumnFilters<int> get effectiveRevision => $composableBuilder(
    column: $table.effectiveRevision,
    builder: (column) => ColumnFilters(column),
  );

  ColumnFilters<String> get status => $composableBuilder(
    column: $table.status,
    builder: (column) => ColumnFilters(column),
  );

  ColumnFilters<String> get revisionSha256 => $composableBuilder(
    column: $table.revisionSha256,
    builder: (column) => ColumnFilters(column),
  );

  ColumnFilters<String> get signerPublicKey => $composableBuilder(
    column: $table.signerPublicKey,
    builder: (column) => ColumnFilters(column),
  );

  ColumnFilters<DateTime> get keyRegisteredAtUtc => $composableBuilder(
    column: $table.keyRegisteredAtUtc,
    builder: (column) => ColumnFilters(column),
  );

  ColumnFilters<DateTime> get keyRevokedAtUtc => $composableBuilder(
    column: $table.keyRevokedAtUtc,
    builder: (column) => ColumnFilters(column),
  );

  ColumnFilters<String> get expectedPdfSha256 => $composableBuilder(
    column: $table.expectedPdfSha256,
    builder: (column) => ColumnFilters(column),
  );

  ColumnFilters<DateTime> get cachedAtUtc => $composableBuilder(
    column: $table.cachedAtUtc,
    builder: (column) => ColumnFilters(column),
  );
}

class $$CachedPassportsTableOrderingComposer
    extends Composer<_$AppDatabase, $CachedPassportsTable> {
  $$CachedPassportsTableOrderingComposer({
    required super.$db,
    required super.$table,
    super.joinBuilder,
    super.$addJoinBuilderToRootComposer,
    super.$removeJoinBuilderFromRootComposer,
  });
  ColumnOrderings<String> get lotCode => $composableBuilder(
    column: $table.lotCode,
    builder: (column) => ColumnOrderings(column),
  );

  ColumnOrderings<String> get mvLicense => $composableBuilder(
    column: $table.mvLicense,
    builder: (column) => ColumnOrderings(column),
  );

  ColumnOrderings<int> get effectiveRevision => $composableBuilder(
    column: $table.effectiveRevision,
    builder: (column) => ColumnOrderings(column),
  );

  ColumnOrderings<String> get status => $composableBuilder(
    column: $table.status,
    builder: (column) => ColumnOrderings(column),
  );

  ColumnOrderings<String> get revisionSha256 => $composableBuilder(
    column: $table.revisionSha256,
    builder: (column) => ColumnOrderings(column),
  );

  ColumnOrderings<String> get signerPublicKey => $composableBuilder(
    column: $table.signerPublicKey,
    builder: (column) => ColumnOrderings(column),
  );

  ColumnOrderings<DateTime> get keyRegisteredAtUtc => $composableBuilder(
    column: $table.keyRegisteredAtUtc,
    builder: (column) => ColumnOrderings(column),
  );

  ColumnOrderings<DateTime> get keyRevokedAtUtc => $composableBuilder(
    column: $table.keyRevokedAtUtc,
    builder: (column) => ColumnOrderings(column),
  );

  ColumnOrderings<String> get expectedPdfSha256 => $composableBuilder(
    column: $table.expectedPdfSha256,
    builder: (column) => ColumnOrderings(column),
  );

  ColumnOrderings<DateTime> get cachedAtUtc => $composableBuilder(
    column: $table.cachedAtUtc,
    builder: (column) => ColumnOrderings(column),
  );
}

class $$CachedPassportsTableAnnotationComposer
    extends Composer<_$AppDatabase, $CachedPassportsTable> {
  $$CachedPassportsTableAnnotationComposer({
    required super.$db,
    required super.$table,
    super.joinBuilder,
    super.$addJoinBuilderToRootComposer,
    super.$removeJoinBuilderFromRootComposer,
  });
  GeneratedColumn<String> get lotCode =>
      $composableBuilder(column: $table.lotCode, builder: (column) => column);

  GeneratedColumn<String> get mvLicense =>
      $composableBuilder(column: $table.mvLicense, builder: (column) => column);

  GeneratedColumn<int> get effectiveRevision => $composableBuilder(
    column: $table.effectiveRevision,
    builder: (column) => column,
  );

  GeneratedColumn<String> get status =>
      $composableBuilder(column: $table.status, builder: (column) => column);

  GeneratedColumn<String> get revisionSha256 => $composableBuilder(
    column: $table.revisionSha256,
    builder: (column) => column,
  );

  GeneratedColumn<String> get signerPublicKey => $composableBuilder(
    column: $table.signerPublicKey,
    builder: (column) => column,
  );

  GeneratedColumn<DateTime> get keyRegisteredAtUtc => $composableBuilder(
    column: $table.keyRegisteredAtUtc,
    builder: (column) => column,
  );

  GeneratedColumn<DateTime> get keyRevokedAtUtc => $composableBuilder(
    column: $table.keyRevokedAtUtc,
    builder: (column) => column,
  );

  GeneratedColumn<String> get expectedPdfSha256 => $composableBuilder(
    column: $table.expectedPdfSha256,
    builder: (column) => column,
  );

  GeneratedColumn<DateTime> get cachedAtUtc => $composableBuilder(
    column: $table.cachedAtUtc,
    builder: (column) => column,
  );
}

class $$CachedPassportsTableTableManager
    extends
        RootTableManager<
          _$AppDatabase,
          $CachedPassportsTable,
          CachedPassport,
          $$CachedPassportsTableFilterComposer,
          $$CachedPassportsTableOrderingComposer,
          $$CachedPassportsTableAnnotationComposer,
          $$CachedPassportsTableCreateCompanionBuilder,
          $$CachedPassportsTableUpdateCompanionBuilder,
          (
            CachedPassport,
            BaseReferences<
              _$AppDatabase,
              $CachedPassportsTable,
              CachedPassport
            >,
          ),
          CachedPassport,
          PrefetchHooks Function()
        > {
  $$CachedPassportsTableTableManager(
    _$AppDatabase db,
    $CachedPassportsTable table,
  ) : super(
        TableManagerState(
          db: db,
          table: table,
          createFilteringComposer: () =>
              $$CachedPassportsTableFilterComposer($db: db, $table: table),
          createOrderingComposer: () =>
              $$CachedPassportsTableOrderingComposer($db: db, $table: table),
          createComputedFieldComposer: () =>
              $$CachedPassportsTableAnnotationComposer($db: db, $table: table),
          updateCompanionCallback:
              ({
                Value<String> lotCode = const Value.absent(),
                Value<String> mvLicense = const Value.absent(),
                Value<int> effectiveRevision = const Value.absent(),
                Value<String> status = const Value.absent(),
                Value<String> revisionSha256 = const Value.absent(),
                Value<String> signerPublicKey = const Value.absent(),
                Value<DateTime?> keyRegisteredAtUtc = const Value.absent(),
                Value<DateTime?> keyRevokedAtUtc = const Value.absent(),
                Value<String?> expectedPdfSha256 = const Value.absent(),
                Value<DateTime> cachedAtUtc = const Value.absent(),
                Value<int> rowid = const Value.absent(),
              }) => CachedPassportsCompanion(
                lotCode: lotCode,
                mvLicense: mvLicense,
                effectiveRevision: effectiveRevision,
                status: status,
                revisionSha256: revisionSha256,
                signerPublicKey: signerPublicKey,
                keyRegisteredAtUtc: keyRegisteredAtUtc,
                keyRevokedAtUtc: keyRevokedAtUtc,
                expectedPdfSha256: expectedPdfSha256,
                cachedAtUtc: cachedAtUtc,
                rowid: rowid,
              ),
          createCompanionCallback:
              ({
                required String lotCode,
                required String mvLicense,
                required int effectiveRevision,
                required String status,
                required String revisionSha256,
                required String signerPublicKey,
                Value<DateTime?> keyRegisteredAtUtc = const Value.absent(),
                Value<DateTime?> keyRevokedAtUtc = const Value.absent(),
                Value<String?> expectedPdfSha256 = const Value.absent(),
                Value<DateTime> cachedAtUtc = const Value.absent(),
                Value<int> rowid = const Value.absent(),
              }) => CachedPassportsCompanion.insert(
                lotCode: lotCode,
                mvLicense: mvLicense,
                effectiveRevision: effectiveRevision,
                status: status,
                revisionSha256: revisionSha256,
                signerPublicKey: signerPublicKey,
                keyRegisteredAtUtc: keyRegisteredAtUtc,
                keyRevokedAtUtc: keyRevokedAtUtc,
                expectedPdfSha256: expectedPdfSha256,
                cachedAtUtc: cachedAtUtc,
                rowid: rowid,
              ),
          withReferenceMapper: (p0) => p0
              .map(
                (e) => (
                  e.readTable<$CachedPassportsTable, CachedPassport>(table),
                  BaseReferences<
                    _$AppDatabase,
                    $CachedPassportsTable,
                    CachedPassport
                  >(db, table, e),
                ),
              )
              .toList(),
          prefetchHooksCallback: null,
        ),
      );
}

typedef $$CachedPassportsTableProcessedTableManager =
    ProcessedTableManager<
      _$AppDatabase,
      $CachedPassportsTable,
      CachedPassport,
      $$CachedPassportsTableFilterComposer,
      $$CachedPassportsTableOrderingComposer,
      $$CachedPassportsTableAnnotationComposer,
      $$CachedPassportsTableCreateCompanionBuilder,
      $$CachedPassportsTableUpdateCompanionBuilder,
      (
        CachedPassport,
        BaseReferences<_$AppDatabase, $CachedPassportsTable, CachedPassport>,
      ),
      CachedPassport,
      PrefetchHooks Function()
    >;
typedef $$OfflineMessagesTableCreateCompanionBuilder =
    OfflineMessagesCompanion Function({
      required String clientIdempotencyKey,
      required String lotId,
      required int revNum,
      required String bodyNfc,
      Value<String> syncState,
      Value<DateTime> createdAtUtc,
      Value<int> rowid,
    });
typedef $$OfflineMessagesTableUpdateCompanionBuilder =
    OfflineMessagesCompanion Function({
      Value<String> clientIdempotencyKey,
      Value<String> lotId,
      Value<int> revNum,
      Value<String> bodyNfc,
      Value<String> syncState,
      Value<DateTime> createdAtUtc,
      Value<int> rowid,
    });

class $$OfflineMessagesTableFilterComposer
    extends Composer<_$AppDatabase, $OfflineMessagesTable> {
  $$OfflineMessagesTableFilterComposer({
    required super.$db,
    required super.$table,
    super.joinBuilder,
    super.$addJoinBuilderToRootComposer,
    super.$removeJoinBuilderFromRootComposer,
  });
  ColumnFilters<String> get clientIdempotencyKey => $composableBuilder(
    column: $table.clientIdempotencyKey,
    builder: (column) => ColumnFilters(column),
  );

  ColumnFilters<String> get lotId => $composableBuilder(
    column: $table.lotId,
    builder: (column) => ColumnFilters(column),
  );

  ColumnFilters<int> get revNum => $composableBuilder(
    column: $table.revNum,
    builder: (column) => ColumnFilters(column),
  );

  ColumnFilters<String> get bodyNfc => $composableBuilder(
    column: $table.bodyNfc,
    builder: (column) => ColumnFilters(column),
  );

  ColumnFilters<String> get syncState => $composableBuilder(
    column: $table.syncState,
    builder: (column) => ColumnFilters(column),
  );

  ColumnFilters<DateTime> get createdAtUtc => $composableBuilder(
    column: $table.createdAtUtc,
    builder: (column) => ColumnFilters(column),
  );
}

class $$OfflineMessagesTableOrderingComposer
    extends Composer<_$AppDatabase, $OfflineMessagesTable> {
  $$OfflineMessagesTableOrderingComposer({
    required super.$db,
    required super.$table,
    super.joinBuilder,
    super.$addJoinBuilderToRootComposer,
    super.$removeJoinBuilderFromRootComposer,
  });
  ColumnOrderings<String> get clientIdempotencyKey => $composableBuilder(
    column: $table.clientIdempotencyKey,
    builder: (column) => ColumnOrderings(column),
  );

  ColumnOrderings<String> get lotId => $composableBuilder(
    column: $table.lotId,
    builder: (column) => ColumnOrderings(column),
  );

  ColumnOrderings<int> get revNum => $composableBuilder(
    column: $table.revNum,
    builder: (column) => ColumnOrderings(column),
  );

  ColumnOrderings<String> get bodyNfc => $composableBuilder(
    column: $table.bodyNfc,
    builder: (column) => ColumnOrderings(column),
  );

  ColumnOrderings<String> get syncState => $composableBuilder(
    column: $table.syncState,
    builder: (column) => ColumnOrderings(column),
  );

  ColumnOrderings<DateTime> get createdAtUtc => $composableBuilder(
    column: $table.createdAtUtc,
    builder: (column) => ColumnOrderings(column),
  );
}

class $$OfflineMessagesTableAnnotationComposer
    extends Composer<_$AppDatabase, $OfflineMessagesTable> {
  $$OfflineMessagesTableAnnotationComposer({
    required super.$db,
    required super.$table,
    super.joinBuilder,
    super.$addJoinBuilderToRootComposer,
    super.$removeJoinBuilderFromRootComposer,
  });
  GeneratedColumn<String> get clientIdempotencyKey => $composableBuilder(
    column: $table.clientIdempotencyKey,
    builder: (column) => column,
  );

  GeneratedColumn<String> get lotId =>
      $composableBuilder(column: $table.lotId, builder: (column) => column);

  GeneratedColumn<int> get revNum =>
      $composableBuilder(column: $table.revNum, builder: (column) => column);

  GeneratedColumn<String> get bodyNfc =>
      $composableBuilder(column: $table.bodyNfc, builder: (column) => column);

  GeneratedColumn<String> get syncState =>
      $composableBuilder(column: $table.syncState, builder: (column) => column);

  GeneratedColumn<DateTime> get createdAtUtc => $composableBuilder(
    column: $table.createdAtUtc,
    builder: (column) => column,
  );
}

class $$OfflineMessagesTableTableManager
    extends
        RootTableManager<
          _$AppDatabase,
          $OfflineMessagesTable,
          OfflineMessage,
          $$OfflineMessagesTableFilterComposer,
          $$OfflineMessagesTableOrderingComposer,
          $$OfflineMessagesTableAnnotationComposer,
          $$OfflineMessagesTableCreateCompanionBuilder,
          $$OfflineMessagesTableUpdateCompanionBuilder,
          (
            OfflineMessage,
            BaseReferences<
              _$AppDatabase,
              $OfflineMessagesTable,
              OfflineMessage
            >,
          ),
          OfflineMessage,
          PrefetchHooks Function()
        > {
  $$OfflineMessagesTableTableManager(
    _$AppDatabase db,
    $OfflineMessagesTable table,
  ) : super(
        TableManagerState(
          db: db,
          table: table,
          createFilteringComposer: () =>
              $$OfflineMessagesTableFilterComposer($db: db, $table: table),
          createOrderingComposer: () =>
              $$OfflineMessagesTableOrderingComposer($db: db, $table: table),
          createComputedFieldComposer: () =>
              $$OfflineMessagesTableAnnotationComposer($db: db, $table: table),
          updateCompanionCallback:
              ({
                Value<String> clientIdempotencyKey = const Value.absent(),
                Value<String> lotId = const Value.absent(),
                Value<int> revNum = const Value.absent(),
                Value<String> bodyNfc = const Value.absent(),
                Value<String> syncState = const Value.absent(),
                Value<DateTime> createdAtUtc = const Value.absent(),
                Value<int> rowid = const Value.absent(),
              }) => OfflineMessagesCompanion(
                clientIdempotencyKey: clientIdempotencyKey,
                lotId: lotId,
                revNum: revNum,
                bodyNfc: bodyNfc,
                syncState: syncState,
                createdAtUtc: createdAtUtc,
                rowid: rowid,
              ),
          createCompanionCallback:
              ({
                required String clientIdempotencyKey,
                required String lotId,
                required int revNum,
                required String bodyNfc,
                Value<String> syncState = const Value.absent(),
                Value<DateTime> createdAtUtc = const Value.absent(),
                Value<int> rowid = const Value.absent(),
              }) => OfflineMessagesCompanion.insert(
                clientIdempotencyKey: clientIdempotencyKey,
                lotId: lotId,
                revNum: revNum,
                bodyNfc: bodyNfc,
                syncState: syncState,
                createdAtUtc: createdAtUtc,
                rowid: rowid,
              ),
          withReferenceMapper: (p0) => p0
              .map(
                (e) => (
                  e.readTable<$OfflineMessagesTable, OfflineMessage>(table),
                  BaseReferences<
                    _$AppDatabase,
                    $OfflineMessagesTable,
                    OfflineMessage
                  >(db, table, e),
                ),
              )
              .toList(),
          prefetchHooksCallback: null,
        ),
      );
}

typedef $$OfflineMessagesTableProcessedTableManager =
    ProcessedTableManager<
      _$AppDatabase,
      $OfflineMessagesTable,
      OfflineMessage,
      $$OfflineMessagesTableFilterComposer,
      $$OfflineMessagesTableOrderingComposer,
      $$OfflineMessagesTableAnnotationComposer,
      $$OfflineMessagesTableCreateCompanionBuilder,
      $$OfflineMessagesTableUpdateCompanionBuilder,
      (
        OfflineMessage,
        BaseReferences<_$AppDatabase, $OfflineMessagesTable, OfflineMessage>,
      ),
      OfflineMessage,
      PrefetchHooks Function()
    >;

class $AppDatabaseManager {
  final _$AppDatabase _db;
  $AppDatabaseManager(this._db);
  $$LocalLotsTableTableManager get localLots =>
      $$LocalLotsTableTableManager(_db, _db.localLots);
  $$SyncOutboxTableTableManager get syncOutbox =>
      $$SyncOutboxTableTableManager(_db, _db.syncOutbox);
  $$GpsCheckpointsTableTableManager get gpsCheckpoints =>
      $$GpsCheckpointsTableTableManager(_db, _db.gpsCheckpoints);
  $$CachedPassportsTableTableManager get cachedPassports =>
      $$CachedPassportsTableTableManager(_db, _db.cachedPassports);
  $$OfflineMessagesTableTableManager get offlineMessages =>
      $$OfflineMessagesTableTableManager(_db, _db.offlineMessages);
}
