//! Text resources: Windows-1252 with CRLF line endings.

/// Characters for bytes 0x80–0x9F; the rest of Windows-1252 matches Unicode code points.
/// Undefined bytes map to U+FFFD.
const HIGH: [char; 32] = [
    '€', '\u{FFFD}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{FFFD}', 'Ž',
    '\u{FFFD}', '\u{FFFD}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{FFFD}',
    'ž', 'Ÿ',
];

/// Decodes Windows-1252 bytes and normalises line endings to `\n`.
pub fn decode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    for &b in bytes {
        match b {
            b'\r' => {}
            0x80..=0x9F => out.push(HIGH.get(usize::from(b - 0x80)).copied().unwrap_or('\u{FFFD}')),
            _ => out.push(char::from(b)),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_windows_1252_and_crlf() {
        assert_eq!(decode(b"SimPark\r\n\xa91996 \x93Maxis\x94\r\n"), "SimPark\n©1996 “Maxis”\n");
        assert_eq!(decode(b"\x81"), "\u{FFFD}");
    }
}
