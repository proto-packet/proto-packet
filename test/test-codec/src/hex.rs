/// Gets the lowercase hex of the `bytes`.
pub fn to_hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|byte: &u8| format!("{byte:02x}"))
        .collect()
}

/// Gets the bytes of the `hex`, which can have spaces.
pub fn from_hex(hex: &str) -> Vec<u8> {
    let digits: Vec<u8> = hex
        .chars()
        .filter(|digit: &char| *digit != ' ')
        .map(|digit: char| digit.to_digit(16).expect("a hex digit") as u8)
        .collect();
    assert!(digits.len().is_multiple_of(2), "{hex}");
    digits
        .chunks_exact(2)
        .map(|pair: &[u8]| pair[0] << 4 | pair[1])
        .collect()
}
