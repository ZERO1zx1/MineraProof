use crate::error::AppError;
use sha2::{Digest, Sha256};

/// Result of inspecting the raw PDF byte stream.
///
/// `has_clean_eof` means the *last* `%%EOF` marker is followed only by PDF
/// whitespace. This is the 1-byte shadow-attack guard: appending even one
/// hidden byte after the final marker fails the check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdfGuardReport {
    pub sha256: String,
    pub has_pdf_header: bool,
    pub has_clean_eof: bool,
    pub byte_range_present: bool,
    pub byte_range_sane: bool,
    pub additional_pdf_header: bool,
}

impl PdfGuardReport {
    pub fn is_clean(&self) -> bool {
        self.has_pdf_header
            && self.has_clean_eof
            && !self.additional_pdf_header
            && (!self.byte_range_present || self.byte_range_sane)
    }
}

pub fn inspect_pdf(bytes: &[u8]) -> PdfGuardReport {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let sha256 = hex::encode(hasher.finalize());

    let has_pdf_header = bytes.starts_with(b"%PDF-");
    let additional_pdf_header = bytes
        .get(5..)
        .map(|rest| rest.windows(5).any(|window| window == b"%PDF-"))
        .unwrap_or(false);
    let has_clean_eof = check_clean_eof(bytes);
    let (byte_range_present, byte_range_sane) = check_byte_ranges(bytes);

    PdfGuardReport {
        sha256,
        has_pdf_header,
        has_clean_eof,
        byte_range_present,
        byte_range_sane,
        additional_pdf_header,
    }
}

/// Inspect and reject dangerous PDFs with stable 422 error codes.
pub fn guard_pdf(bytes: &[u8]) -> Result<PdfGuardReport, AppError> {
    let report = inspect_pdf(bytes);

    if !report.has_pdf_header {
        return Err(AppError::unprocessable(
            "PDF_HEADER_MISSING",
            "PDF does not begin with the %PDF- header",
        ));
    }
    if report.additional_pdf_header {
        return Err(AppError::unprocessable(
            "PDF_SHADOW_ATTACK",
            "PDF contains a second %PDF- header; refusing shadow-composited bytes",
        ));
    }
    if !report.has_clean_eof {
        return Err(AppError::unprocessable(
            "PDF_SHADOW_ATTACK",
            "PDF does not end cleanly at %%EOF; extra hidden bytes are not allowed",
        ));
    }
    if report.byte_range_present && !report.byte_range_sane {
        return Err(AppError::unprocessable(
            "PDF_BYTERANGE_INVALID",
            "PDF /ByteRange is malformed or points outside the file",
        ));
    }

    Ok(report)
}

fn check_clean_eof(bytes: &[u8]) -> bool {
    let needle = b"%%EOF";
    let Some(position) = bytes.windows(needle.len()).rposition(|w| w == needle) else {
        return false;
    };
    bytes[position + needle.len()..]
        .iter()
        .all(|b| matches!(b, b' ' | b'\n' | b'\r' | b'\t' | 0x0C))
}

/// Parse every `/ByteRange` array. Signed PDFs use two pairs:
/// `[0, gap_start, gap_end, tail_len]`. The gap is the signature placeholder
/// and is allowed, but ranges may not be negative, overlapping, or out of
/// bounds.
fn check_byte_ranges(bytes: &[u8]) -> (bool, bool) {
    let haystack = String::from_utf8_lossy(bytes);
    let marker = "/ByteRange";
    let mut found = false;
    let mut search_from = 0usize;

    while let Some(index) = haystack[search_from..].find(marker) {
        found = true;
        let after_marker = search_from + index + marker.len();
        let Some((values, consumed)) = parse_int_array(&haystack[after_marker..]) else {
            return (true, false);
        };
        if values.len() != 4 {
            return (true, false);
        }

        let mut ranges = Vec::new();
        for pair in values.chunks(2) {
            if pair[0] < 0 || pair[1] < 0 {
                return (true, false);
            }
            let offset = pair[0] as usize;
            let length = pair[1] as usize;
            if offset.saturating_add(length) > bytes.len() {
                return (true, false);
            }
            ranges.push((offset, length));
        }
        // Ranges must be ascending and may not overlap. A gap (signature
        // placeholder) is valid; an inverted or overlapping range is not.
        for pair in ranges.windows(2) {
            let (first_start, first_len) = pair[0];
            let (second_start, _) = pair[1];
            if first_start.saturating_add(first_len) > second_start {
                return (true, false);
            }
        }

        search_from = after_marker + consumed;
        if search_from >= haystack.len() {
            break;
        }
    }

    (found, true)
}

fn parse_int_array(input: &str) -> Option<(Vec<i64>, usize)> {
    let bytes = input.as_bytes();
    let mut index = 0usize;
    while index < bytes.len() && bytes[index].is_ascii_whitespace() {
        index += 1;
    }
    if index >= bytes.len() || bytes[index] != b'[' {
        return None;
    }
    index += 1;

    let mut values = Vec::new();
    while index < bytes.len() {
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        if index >= bytes.len() {
            return None;
        }
        if bytes[index] == b']' {
            return Some((values, index + 1));
        }
        let negative = if bytes[index] == b'-' {
            index += 1;
            true
        } else {
            false
        };
        if index >= bytes.len() || !bytes[index].is_ascii_digit() {
            return None;
        }
        let mut number: i64 = 0;
        while index < bytes.len() && bytes[index].is_ascii_digit() {
            number = number
                .saturating_mul(10)
                .saturating_add((bytes[index] - b'0') as i64);
            index += 1;
        }
        values.push(if negative { -number } else { number });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLEAN: &[u8] = b"%PDF-1.7\n1 0 obj <<>> endobj\ntrailer <<>>\n%%EOF\n";

    #[test]
    fn clean_pdf_passes() {
        let report = guard_pdf(CLEAN).unwrap();
        assert!(report.has_pdf_header);
        assert!(report.has_clean_eof);
        assert!(!report.additional_pdf_header);
        assert!(report.is_clean());
    }

    #[test]
    fn one_byte_tamper_changes_hash() {
        let before = inspect_pdf(CLEAN);
        let mut tampered = CLEAN.to_vec();
        tampered[10] ^= 0x01;
        let after = inspect_pdf(&tampered);
        assert_ne!(before.sha256, after.sha256);
        assert!(before.has_clean_eof && after.has_clean_eof);
    }

    #[test]
    fn bytes_after_eof_are_rejected() {
        let mut shadow = CLEAN.to_vec();
        shadow.extend_from_slice(b"%hidden");
        assert!(!inspect_pdf(&shadow).has_clean_eof);
        let err = guard_pdf(&shadow).unwrap_err();
        assert_eq!(err.code(), "PDF_SHADOW_ATTACK");

        let mut one_byte = CLEAN.to_vec();
        one_byte.push(0x00);
        assert!(guard_pdf(&one_byte).is_err());
    }

    #[test]
    fn second_header_is_rejected() {
        let mut shadow = CLEAN.to_vec();
        shadow.extend_from_slice(b"%PDF-1.7\n");
        assert!(inspect_pdf(&shadow).additional_pdf_header);
        assert_eq!(guard_pdf(&shadow).unwrap_err().code(), "PDF_SHADOW_ATTACK");
    }

    #[test]
    fn signed_byte_range_with_gap_is_valid() {
        // 4-byte gap for the signature placeholder.
        let signed = b"%PDF-1.7\n/ByteRange [0 20 24 10]\nTAIL\n%%EOF\n";
        let report = inspect_pdf(signed);
        assert!(report.byte_range_present);
        assert!(report.byte_range_sane, "{report:?}");
    }

    #[test]
    fn overlapping_or_out_of_bounds_byte_range_is_rejected() {
        let overlapping = b"%PDF-1.7\n/ByteRange [0 40 20 10]\n%%EOF\n";
        assert!(!inspect_pdf(overlapping).byte_range_sane);

        let out_of_bounds = b"%PDF-1.7\n/ByteRange [0 10 900 10]\n%%EOF\n";
        assert!(!inspect_pdf(out_of_bounds).byte_range_sane);
    }
}
