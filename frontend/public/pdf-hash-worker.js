self.onmessage = async (event) => {
  try {
    const file = event.data;
    if (!(file instanceof File)) throw new Error("INVALID_FILE");
    if (file.size > 250 * 1024 * 1024) throw new Error("FILE_TOO_LARGE");
    const bytes = new Uint8Array(await file.arrayBuffer());
    const magic = new TextDecoder("ascii").decode(bytes.slice(0, 5));
    if (magic !== "%PDF-") throw new Error("INVALID_PDF");
    const tail = new TextDecoder("latin1").decode(bytes.slice(Math.max(0, bytes.length - 4096)));
    const eofIndex = tail.lastIndexOf("%%EOF");
    if (eofIndex < 0 || tail.slice(eofIndex + 5).trim().length > 0) throw new Error("PDF_SHADOW_ATTACK_DETECTED");
    const digest = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));
    const hash = Array.from(digest, (byte) => byte.toString(16).padStart(2, "0")).join("");
    self.postMessage({ ok: true, hash, size: file.size, name: file.name });
  } catch (error) {
    self.postMessage({ ok: false, code: error instanceof Error ? error.message : "VERIFY_FAILED" });
  }
};

