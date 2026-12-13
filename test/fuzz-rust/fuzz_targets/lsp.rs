//! Checks language server analysis helpers on arbitrary UTF-8 schema text and cursor positions.

#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|bytes: &[u8]| {
    if let [line_lo, line_hi, col_lo, col_hi, text @ ..] = bytes
        && let Ok(source) = std::str::from_utf8(text)
    {
        let line: u32 = u32::from(u16::from_le_bytes([*line_lo, *line_hi]));
        let character: u32 = u32::from(u16::from_le_bytes([*col_lo, *col_hi]));
        proto_packet_lsp::fuzz_source(source, line, character);
    }
});
