/// The alphabet of base-64, with `+` and `/`.
const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Encodes the `bytes` as base-64 text, with its `=` padding.
#[must_use]
pub fn encode_base64(bytes: &[u8]) -> String {
    let mut text: String = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b: [u8; 3] = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n: u32 = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for index in 0..4 {
            if index <= chunk.len() {
                text.push(char::from(
                    ALPHABET[(n >> (18 - 6 * index)) as usize & 0x3F],
                ));
            } else {
                text.push('=');
            }
        }
    }
    text
}

/// Decodes the base-64 `text`, which has its `=` padding.
///
/// Returns `None` when the `text` is invalid.
///
/// # Note
/// - The bits after the last byte must be 0, so every byte string has one text.
#[must_use]
pub fn decode_base64(text: &str) -> Option<Vec<u8>> {
    let text: &[u8] = text.as_bytes();
    if !text.len().is_multiple_of(4) {
        return None;
    }
    let mut bytes: Vec<u8> = Vec::with_capacity(text.len() / 4 * 3);
    for (index, chunk) in text.chunks(4).enumerate() {
        let is_last: bool = (index + 1) * 4 == text.len();
        let padding: usize = chunk.iter().rev().take_while(|c: &&u8| **c == b'=').count();
        if padding > 2 || (padding > 0 && !is_last) {
            return None;
        }
        let mut n: u32 = 0;
        for c in &chunk[..4 - padding] {
            n = (n << 6) | u32::from(sextet(*c)?);
        }
        n <<= 6 * padding as u32;
        let decoded: [u8; 3] = [(n >> 16) as u8, (n >> 8) as u8, n as u8];
        let len: usize = 3 - padding;
        if decoded[len..].iter().any(|byte: &u8| *byte != 0) {
            return None;
        }
        bytes.extend_from_slice(&decoded[..len]);
    }
    Some(bytes)
}

/// Gets the 6 bits of the base-64 character `c`.
const fn sextet(c: u8) -> Option<u8> {
    match c {
        b'A'..=b'Z' => Some(c - b'A'),
        b'a'..=b'z' => Some(c - b'a' + 26),
        b'0'..=b'9' => Some(c - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}
