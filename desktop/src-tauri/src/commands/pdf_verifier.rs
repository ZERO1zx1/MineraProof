use serde::Serialize;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PdfLocalStatus {
    IntegrityOk,
    InvalidHeader,
    InvalidEof,
    SuspiciousByteRange,
    Tampered,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfVerificationReport {
    pub sha256: String,
    pub byte_len: usize,
    pub has_pdf_header: bool,
    pub has_clean_eof: bool,
    pub byte_range_sane: bool,
    pub byte_range_present: bool,
    pub local_status: PdfLocalStatus,
    pub expected_sha256: Option<String>,
    pub matches_expected: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfVerifyResponse {
    pub file_name: String,
    pub report: PdfVerificationReport,
}

/// Verify a local PDF file: compute SHA-256 and run structural integrity checks.
/// This command never uses browser fetch; it is pure Rust native IO + hashing.
#[tauri::command]
pub async fn hash_local_pdf(
    path: String,
    expected_sha256: Option<String>,
) -> Result<PdfVerifyResponse, String> {
    let bytes = fs::read(&path).map_err(|e| format!("Failed to read file: {e}"))?;
    let file_name = Path::new(&path)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "unknown.pdf".to_string());
    let report = analyze_pdf_bytes(&bytes, expected_sha256.as_deref());
    Ok(PdfVerifyResponse { file_name, report })
}

pub fn analyze_pdf_bytes(bytes: &[u8], expected_sha256: Option<&str>) -> PdfVerificationReport {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let sha256 = hex::encode(hasher.finalize());

    let has_pdf_header = bytes.starts_with(b"%PDF-");
    let has_clean_eof = check_clean_eof(bytes);
    let (byte_range_present, byte_range_sane) = check_byte_ranges(bytes);

    let matches_expected = expected_sha256.map(|expected| {
        normalize_hash(expected) == sha256
    });

    let local_status = if !has_pdf_header {
        PdfLocalStatus::InvalidHeader
    } else if !has_clean_eof {
        PdfLocalStatus::InvalidEof
    } else if !byte_range_sane {
        PdfLocalStatus::SuspiciousByteRange
    } else if matches_expected == Some(false) {
        PdfLocalStatus::Tampered
    } else {
        PdfLocalStatus::IntegrityOk
    };

    PdfVerificationReport {
        sha256,
        byte_len: bytes.len(),
        has_pdf_header,
        has_clean_eof,
        byte_range_present,
        byte_range_sane,
        local_status,
        expected_sha256: expected_sha256.map(normalize_hash),
        matches_expected,
    }
}

fn normalize_hash(hash: &str) -> String {
    hash.trim().to_lowercase()
}

/// %%EOF must be present and any bytes after the final %%EOF must be only whitespace.
/// This detects appended-byte shadow attacks.
fn check_clean_eof(bytes: &[u8]) -> bool {
    let needle = b"%%EOF";
    let Some(pos) = bytes.windows(needle.len()).rposition(|w| w == needle) else {
        return false;
    };
    let tail = &bytes[pos + needle.len()..];
    tail.iter().all(|b| matches!(b, b' ' | b'\n' | b'\r' | b'\t' | 0x0C))
}

/// Basic ByteRange sanity check. If /ByteRange is present, parse integer arrays and ensure
/// offsets/lengths are within the file and non-overlapping in a simple way.
fn check_byte_ranges(bytes: &[u8]) -> (bool, bool) {
    let haystack = match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => {
            // Binary PDFs may not be full UTF-8; scan lossy for marker.
            String::from_utf8_lossy(bytes).into_owned()
        }
    };

    let marker = "/ByteRange";
    let mut search_from = 0usize;
    let mut found = false;

    while let Some(idx) = haystack[search_from..].find(marker) {
        found = true;
        let abs = search_from + idx + marker.len();
        let Some((arr, next)) = parse_int_array(&haystack[abs..]) else {
            return (true, false);
        };
        if arr.len() % 4 != 0 {
            return (true, false);
        }
        for chunk in arr.chunks(4) {
            let a = chunk[0];
            let b = chunk[1];
            let c = chunk[2];
            let d = chunk[3];
            if a < 0 || b < 0 || c < 0 || d < 0 {
                return (true, false);
            }
            let (a, b, c, d) = (a as usize, b as usize, c as usize, d as usize);
            if a.saturating_add(b) > bytes.len() {
                return (true, false);
            }
            if c.saturating_add(d) > bytes.len() {
                return (true, false);
            }
            // Basic ordering sanity: second segment should start after first segment.
            if c < a.saturating_add(b) {
                // Could be unusual but not necessarily invalid; do not hard-fail.
            }
            // The hole between b and c is the signature contents; it must exist.
            if c > 0 && b > 0 && c < a + b {
                return (true, false);
            }
        }
        search_from = abs + next;
        if search_from >= haystack.len() {
            break;
        }
    }

    (found, true)
}

fn parse_int_array(s: &str) -> Option<(Vec<i64>, usize)> {
    let bytes = s.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    if i >= bytes.len() || bytes[i] != b'[' {
        return None;
    }
    i += 1;
    let mut nums = Vec::new();
    while i < bytes.len() {
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() {
            return None;
        }
        if bytes[i] == b']' {
            i += 1;
            return Some((nums, i));
        }
        let sign = if bytes[i] == b'-' {
            i += 1;
            -1i64
        } else {
            1i64
        };
        if i >= bytes.len() || !bytes[i].is_ascii_digit() {
            return None;
        }
        let mut n: i64 = 0;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            n = n.saturating_mul(10).saturating_add((bytes[i] - b'0') as i64);
            i += 1;
        }
        nums.push(sign * n);
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn minimal_pdf(body: &str) -> Vec<u8> {
        format!("%PDF-1.4\n{body}\n%%EOF\n").into_bytes()
    }

    #[test]
    fn detects_one_byte_tamper() {
        let mut pdf = minimal_pdf("1 0 obj << /Type /Catalog >> endobj");
        let report_ok = analyze_pdf_bytes(&pdf, None);
        assert_eq!(report_ok.local_status, PdfLocalStatus::IntegrityOk);
        let expected = report_ok.sha256.clone();

        // Tamper exactly one byte in the content (not the header/EOF markers).
        let idx = pdf.iter().position(|b| *b == b'C').expect("C present");
        pdf[idx] ^= 0x01;

        let report_tampered = analyze_pdf_bytes(&pdf, Some(&expected));
        assert_eq!(report_tampered.local_status, PdfLocalStatus::Tampered);
        assert_eq!(report_tampered.matches_expected, Some(false));
        assert_ne!(report_tampered.sha256, expected);
    }

    #[test]
    fn detects_appended_bytes_after_eof_shadow_attack() {
        let mut pdf = minimal_pdf("1 0 obj << /Type /Catalog >> endobj");
        assert!(check_clean_eof(&pdf));

        // Shadow-attack style appended bytes after %%EOF
        pdf.extend_from_slice(b"\n% hidden malicious payload");
        let report = analyze_pdf_bytes(&pdf, None);
        assert!(!report.has_clean_eof);
        assert_eq!(report.local_status, PdfLocalStatus::InvalidEof);
    }

    #[test]
    fn rejects_missing_pdf_header() {
        let bytes = b"NOTPDF\n%%EOF\n".to_vec();
        let report = analyze_pdf_bytes(&bytes, None);
        assert_eq!(report.local_status, PdfLocalStatus::InvalidHeader);
        assert!(!report.has_pdf_header);
    }

    #[test]
    fn accepts_clean_pdf_with_matching_hash() {
        let pdf = minimal_pdf("1 0 obj << /Type /Catalog >> endobj");
        let report = analyze_pdf_bytes(&pdf, None);
        let report2 = analyze_pdf_bytes(&pdf, Some(&report.sha256));
        assert_eq!(report2.local_status, PdfLocalStatus::IntegrityOk);
        assert_eq!(report2.matches_expected, Some(true));
    }
}
