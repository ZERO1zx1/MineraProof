/// A checked signature does not prove that the scanned revision is current.
String scannedPassportRevisionState({
  required bool online,
  required int scannedRevision,
  required String scannedState,
  int? currentRevision,
  String? currentStatus,
}) {
  if (!online) return 'OFFLINE_NOT_CURRENT';
  if (scannedState == 'REVOKED') return 'REVOKED';
  if (scannedState == 'SUPERSEDED') return 'SUPERSEDED';
  if (currentRevision == null) return 'SIGNATURE_ONLY';
  if (scannedRevision < currentRevision) return 'SUPERSEDED';
  if (scannedRevision == currentRevision && currentStatus == 'VOIDED') {
    return 'REVOKED';
  }
  if (scannedRevision == currentRevision &&
      currentStatus == 'ANCHORED_EFFECTIVE' &&
      scannedState == 'ANCHORED_EFFECTIVE') {
    return 'ANCHORED_EFFECTIVE';
  }
  return 'SIGNATURE_ONLY';
}
