export default function UsbNfcTapBanner({ visible }: { visible: boolean }) {
  if (!visible) return null;
  return (
    <div className="nfc-banner">
      <span style={{ fontSize: 18 }}>▣</span>
      <span>USB NFC уншигч илэрлээ — Картаа уншигчид хүргэнэ үү</span>
    </div>
  );
}
