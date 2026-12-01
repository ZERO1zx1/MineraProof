import 'package:flutter_test/flutter_test.dart';
import 'package:mineraproof_mobile/models/passport_revision_state.dart';

void main() {
  test('prior anchor state never makes an older signed QR current', () {
    expect(
      scannedPassportRevisionState(
        online: true,
        scannedRevision: 1,
        scannedState: 'ANCHORED_EFFECTIVE',
        currentRevision: 2,
        currentStatus: 'ANCHORED_EFFECTIVE',
      ),
      'SUPERSEDED',
    );
  });

  test('offline, missing current state and void do not report validity', () {
    expect(
      scannedPassportRevisionState(
        online: false,
        scannedRevision: 1,
        scannedState: 'ANCHORED_EFFECTIVE',
        currentRevision: 1,
        currentStatus: 'ANCHORED_EFFECTIVE',
      ),
      'OFFLINE_NOT_CURRENT',
    );
    expect(
      scannedPassportRevisionState(
        online: true,
        scannedRevision: 1,
        scannedState: 'ANCHORED_EFFECTIVE',
      ),
      'SIGNATURE_ONLY',
    );
    expect(
      scannedPassportRevisionState(
        online: true,
        scannedRevision: 1,
        scannedState: 'ANCHORED_EFFECTIVE',
        currentRevision: 1,
        currentStatus: 'VOIDED',
      ),
      'REVOKED',
    );
  });
}
