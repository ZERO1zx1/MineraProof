import 'package:drift/drift.dart';
import 'package:drift_flutter/drift_flutter.dart';

part 'app_database.g.dart';

class LocalLots extends Table {
  TextColumn get id => text()();
  TextColumn get lotCode => text().unique()();
  TextColumn get mvLicense => text()();
  TextColumn get netWeightT => text()();
  TextColumn get sealUid => text().nullable()();
  TextColumn get currHash => text().withLength(min: 64, max: 64)();
  IntColumn get latestRevision => integer().withDefault(const Constant(0))();
  IntColumn get effectiveRevision => integer().withDefault(const Constant(0))();
  TextColumn get syncState =>
      text().withDefault(const Constant('QUEUED_LOCAL'))();
  DateTimeColumn get updatedAtUtc =>
      dateTime().withDefault(currentDateAndTime)();
  @override
  Set<Column<Object>> get primaryKey => {id};
}

class SyncOutbox extends Table {
  TextColumn get idempotencyKey => text()();
  TextColumn get lotId => text()();
  TextColumn get parentHash => text().withLength(min: 64, max: 64)();
  TextColumn get canonicalJson => text()();
  TextColumn get ed25519Sig => text()();
  IntColumn get retryCount => integer().withDefault(const Constant(0))();
  TextColumn get lastError => text().nullable()();
  DateTimeColumn get createdAtUtc =>
      dateTime().withDefault(currentDateAndTime)();
  @override
  Set<Column<Object>> get primaryKey => {idempotencyKey};
}

class GpsCheckpoints extends Table {
  TextColumn get id => text()();
  TextColumn get lotId => text()();
  RealColumn get lat => real()();
  RealColumn get lon => real()();
  RealColumn get accuracyM => real()();
  DateTimeColumn get recordedAtUtc => dateTime()();
  TextColumn get deviceSig => text()();
  TextColumn get syncState =>
      text().withDefault(const Constant('QUEUED_LOCAL'))();
  @override
  Set<Column<Object>> get primaryKey => {id};
}

class CachedPassports extends Table {
  TextColumn get lotCode => text()();
  TextColumn get mvLicense => text()();
  IntColumn get effectiveRevision => integer()();
  TextColumn get status => text()();
  TextColumn get revisionSha256 => text().withLength(min: 64, max: 64)();
  TextColumn get signerPublicKey => text()();
  DateTimeColumn get keyRegisteredAtUtc => dateTime().nullable()();
  DateTimeColumn get keyRevokedAtUtc => dateTime().nullable()();
  TextColumn get expectedPdfSha256 => text().nullable()();
  DateTimeColumn get cachedAtUtc =>
      dateTime().withDefault(currentDateAndTime)();
  @override
  Set<Column<Object>> get primaryKey => {lotCode};
}

class OfflineMessages extends Table {
  TextColumn get clientIdempotencyKey => text()();
  TextColumn get lotId => text()();
  IntColumn get revNum => integer()();
  TextColumn get bodyNfc => text()();
  TextColumn get syncState =>
      text().withDefault(const Constant('QUEUED_LOCAL'))();
  DateTimeColumn get createdAtUtc =>
      dateTime().withDefault(currentDateAndTime)();
  @override
  Set<Column<Object>> get primaryKey => {clientIdempotencyKey};
}

@DriftDatabase(
  tables: [
    LocalLots,
    SyncOutbox,
    GpsCheckpoints,
    CachedPassports,
    OfflineMessages,
  ],
)
class AppDatabase extends _$AppDatabase {
  AppDatabase()
    : super(
        driftDatabase(
          name: 'mineraproof_local',
          native: const DriftNativeOptions(shareAcrossIsolates: true),
        ),
      );
  @override
  int get schemaVersion => 3;

  @override
  MigrationStrategy get migration => MigrationStrategy(
    onCreate: (migrator) => migrator.createAll(),
    onUpgrade: (migrator, from, to) async {
      // Pre-v3 builds were never distributed. Recreate to prevent stale local
      // development rows from masquerading as trusted signed records.
      if (from < 3) {
        for (final table in allTables) {
          await migrator.deleteTable(table.actualTableName);
        }
        await migrator.createAll();
      }
    },
  );

  Future<void> queueLotAndMutation(
    LocalLot lot,
    SyncOutboxCompanion mutation,
  ) => transaction(() async {
    await into(localLots).insertOnConflictUpdate(lot);
    await into(syncOutbox).insert(mutation, mode: InsertMode.insertOrIgnore);
  });
}
